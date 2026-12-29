mod mock_io;

use hekit::actuation::{self, Record};
use hekit::board::{Board, Origin};
use hekit::dks;
use hekit::endpoint::Endpoint;
use hekit::error::Error;
use hekit::frame::{
    self, DONGLE_FRAME, GET_MACRO, SET_ACTUATION, SET_COLOR, SET_DKS, SET_FN, SET_GLOBALS,
    SET_KEYS, SET_LIGHT, SET_MACRO, WIRED_FRAME,
};
use hekit::globals::Globals;
use hekit::keys::{self, KeyRecord};
use hekit::layout;
use hekit::lighting::{self, Lighting};
use hekit::link::{self, Kind};
use hekit::macro_store::{self, Event};
use hekit::profile;
use hekit::switches::SwitchChoice;
use hekit::sync;
use mock_io::MockIo;

fn wired_board() -> Board {
    let mut board = Board::default();
    board.origin = hekit::board::Origin::Device;
    board
}

fn board_with(choice: SwitchChoice) -> Board {
    let mut board = wired_board();
    board.choice[0] = choice;
    board
}

/// Escribe el recorrido de la tecla 0 por el mismo camino que la ventana.
fn trip_on(choice: SwitchChoice, trip: u16) -> hekit::Result<Record> {
    let mut board = board_with(choice);
    board.set_trip(0, trip)?;
    Ok(board.actuation[0])
}

#[test]
fn request_starts_with_aa() {
    let frame = frame::build_request(WIRED_FRAME, SET_LIGHT, 0, &[0u8; 16], true).unwrap();
    assert_eq!(frame[0], 0xAA);
}

#[test]
fn reply_without_55_is_discarded() {
    let buf = vec![0xAA, SET_LIGHT, 0, 0, 0, 0, 1, 0];
    assert!(frame::parse_reply(&buf, SET_LIGHT, 0).is_err());
}

#[test]
fn only_the_last_chunk_is_flagged() {
    let frames = frame::paginate(WIRED_FRAME, SET_ACTUATION, &[0u8; 1008]).unwrap();
    assert!(frames[..frames.len() - 1].iter().all(|frame| frame[6] == 0));
    assert_eq!(frames.last().unwrap()[6], 1);
}

#[test]
fn offset_0x38_is_little_endian() {
    let frames = frame::paginate(WIRED_FRAME, SET_GLOBALS, &[0u8; 64]).unwrap();
    assert_eq!(&frames[1][3..5], &[0x38, 0x00]);
}

#[test]
fn wired_full_chunk_is_56_and_tail_can_be_shorter() {
    let frames = frame::paginate(WIRED_FRAME, SET_GLOBALS, &[0u8; 64]).unwrap();
    assert_eq!(frames[0][2], 56);
    assert_eq!(frames[1][2], 8);
}

#[test]
fn dongle_full_chunk_is_24() {
    let frames = frame::paginate(DONGLE_FRAME, SET_ACTUATION, &[0u8; 24]).unwrap();
    assert_eq!(frames[0][2], 24);
}

#[test]
fn reply_with_another_command_does_not_match() {
    let mut buf = vec![0u8; 64];
    buf[0] = 0x55;
    buf[1] = 0x10;
    assert!(frame::parse_reply(&buf, 0x17, 0).is_err());
}

#[test]
fn reply_with_another_offset_does_not_match() {
    let mut buf = vec![0u8; 64];
    buf[0] = 0x55;
    buf[1] = 0x17;
    buf[3] = 0x38;
    assert!(frame::parse_reply(&buf, 0x17, 0).is_err());
}

#[test]
fn timeout_is_not_a_payload() {
    let mut mock = MockIo::wired();
    mock.timeouts = 1;
    mock.tables.push((0x17, vec![0u8; 8]));
    let mut endpoint = Endpoint::new(mock);
    let data = endpoint.read_table(0x17, 8).unwrap();
    assert_eq!(data.len(), 8);
    assert!(endpoint.io.frames.len() >= 2);
}

#[test]
fn fatal_read_stops_the_transaction() {
    let mut mock = MockIo::wired();
    mock.fatal = true;
    let mut endpoint = Endpoint::new(mock);
    assert!(endpoint.read_table(0x17, 8).is_err());
}

#[test]
fn three_timeouts_fail_the_read_and_send_no_set() {
    let mut mock = MockIo::wired();
    mock.timeouts = 9;
    let mut endpoint = Endpoint::new(mock);
    assert!(matches!(endpoint.read_table(0x17, 8), Err(Error::Timeout)));
    assert_eq!(endpoint.io.frames.len(), 3);
    assert!(endpoint
        .io
        .frames
        .iter()
        .all(|frame| frame[1] != SET_ACTUATION));
}

#[test]
fn dongle_refuses_a_64_byte_frame_before_write() {
    let mut endpoint = Endpoint::new(MockIo {
        link: hekit::link::Link::dongle(),
        ..MockIo::wired()
    });
    let frame = vec![0xAA; 64];
    assert!(endpoint.write_frame(&frame).is_err());
    assert!(endpoint.io.frames.is_empty());
}

#[test]
fn wired_refuses_a_32_byte_frame_before_write() {
    let mut endpoint = Endpoint::new(MockIo::wired());
    let frame = vec![0xAA; 32];
    assert!(endpoint.write_frame(&frame).is_err());
    assert!(endpoint.io.frames.is_empty());
}

#[test]
fn wrong_usage_page_is_not_a_link() {
    assert!(link::classify(0x0C45, 0x80A2, 0xFF00, 0x61, "KEYBOARD MINI 60 HE PRO").is_err());
}

#[test]
fn both_links_prefer_the_cable() {
    let chosen = link::prefer(&[hekit::link::Link::dongle(), hekit::link::Link::wired()]).unwrap();
    assert_eq!(chosen.kind, Kind::Wired);
}

#[test]
fn alt_pid_is_refused() {
    assert!(matches!(
        link::classify(0x0C45, 0x80B2, 0xFF68, 0x61, "KEYBOARD MINI 60 HE PRO"),
        Err(Error::RefusedPid)
    ));
}

#[test]
fn trip_below_0_10_is_rejected() {
    assert!(trip_on(SwitchChoice::Axis(2), 9).is_err());
}

#[test]
fn trip_0_10_is_accepted() {
    assert_eq!(trip_on(SwitchChoice::Axis(2), 10).unwrap().trip, 10);
}

#[test]
fn jade_pro_accepts_3_30() {
    let record = trip_on(SwitchChoice::Axis(2), 330).unwrap();
    assert_eq!(record.trip, 330);
    assert_eq!(record.axis_type, 2);
}

#[test]
fn jade_pro_rejects_3_31() {
    let mut board = board_with(SwitchChoice::Axis(2));
    let before = board.actuation[0];
    assert!(board.set_trip(0, 331).is_err());
    assert_eq!(board.actuation[0], before);
}

#[test]
fn jade_ultra_accepts_3_20() {
    let record = trip_on(SwitchChoice::JadeUltra, 320).unwrap();
    assert_eq!(record.trip, 320);
    assert_eq!(record.axis_type, 2);
}

#[test]
fn jade_ultra_rejects_3_21() {
    assert!(trip_on(SwitchChoice::JadeUltra, 321).is_err());
}

#[test]
fn axis_1_caps_at_3_30() {
    assert_eq!(trip_on(SwitchChoice::Axis(1), 330).unwrap().trip, 330);
    assert!(trip_on(SwitchChoice::Axis(1), 331).is_err());
}

#[test]
fn axis_3_caps_at_3_30() {
    assert_eq!(trip_on(SwitchChoice::Axis(3), 330).unwrap().trip, 330);
    assert!(trip_on(SwitchChoice::Axis(3), 331).is_err());
}

#[test]
fn axis_4_caps_at_3_40() {
    assert_eq!(trip_on(SwitchChoice::Axis(4), 340).unwrap().trip, 340);
    assert!(trip_on(SwitchChoice::Axis(4), 341).is_err());
}

#[test]
fn axis_5_caps_at_3_40() {
    assert_eq!(trip_on(SwitchChoice::Axis(5), 340).unwrap().trip, 340);
    assert!(trip_on(SwitchChoice::Axis(5), 341).is_err());
}

#[test]
fn axis_6_caps_at_3_40() {
    assert_eq!(trip_on(SwitchChoice::Axis(6), 340).unwrap().trip, 340);
    assert!(trip_on(SwitchChoice::Axis(6), 341).is_err());
}

#[test]
fn axis_7_caps_at_3_40() {
    assert_eq!(trip_on(SwitchChoice::Axis(7), 340).unwrap().trip, 340);
    assert!(trip_on(SwitchChoice::Axis(7), 341).is_err());
}

#[test]
fn axis_8_caps_at_3_40() {
    assert_eq!(trip_on(SwitchChoice::Axis(8), 340).unwrap().trip, 340);
    assert!(trip_on(SwitchChoice::Axis(8), 341).is_err());
}

#[test]
fn unknown_axis_9_is_rejected() {
    assert!(SwitchChoice::Axis(9).cap(false, 6).is_err());
    assert!(SwitchChoice::parse_profile("axis:9").is_err());
}

#[test]
fn three_millimetres_encode_as_2c_01() {
    let record = trip_on(SwitchChoice::Axis(6), 300).unwrap();
    assert_eq!(&record.encode()[2..4], &[0x2C, 0x01]);
}

#[test]
fn rt_press_zero_is_rejected() {
    assert!(board_with(SwitchChoice::Axis(2))
        .set_rt_press(0, 0)
        .is_err());
}

#[test]
fn rt_press_0_01_is_accepted() {
    let mut board = board_with(SwitchChoice::Axis(2));
    board.set_rt_press(0, 1).unwrap();
    let record = board.actuation[0];
    assert_eq!(record.rt_press, 1);
    assert_eq!(record.flags & actuation::FLAG_FULL_TRAVEL, 0);
}

#[test]
fn changing_release_keeps_press() {
    let mut board = wired_board();
    board.set_rt_press(0, 40).unwrap();
    board.set_rt_release(0, 25).unwrap();
    assert_eq!(board.actuation[0].rt_press, 40);
    assert_eq!(board.actuation[0].rt_release, 25);
}

#[test]
fn rapid_trigger_is_on_only_when_both_distances_are_set() {
    let mut board = wired_board();
    board.actuation[0].rt_press = 0;
    board.actuation[0].rt_release = 0;
    assert!(!board.actuation[0].rt_enabled());
    board.set_rt_press(0, 20).unwrap();
    assert!(!board.actuation[0].rt_enabled());
    board.set_rt_release(0, 15).unwrap();
    let record = board.actuation[0];
    assert!(record.rt_enabled());
    assert_eq!(record.flags & actuation::FLAG_FULL_TRAVEL, 0);
}

#[test]
fn disabling_rt_writes_zero_and_keeps_the_hidden_bits() {
    let mut record = Record {
        flags: actuation::FLAG_FULL_TRAVEL | actuation::FLAG_BOTTOM_OPT | actuation::FLAG_RAMPAGE,
        ..Record::default()
    };
    actuation::set_rt_enabled(&mut record, false);
    assert_eq!(record.rt_press, 0);
    assert_eq!(record.rt_release, 0);
    assert_eq!(record.flags & actuation::FLAG_FULL_TRAVEL, 0);
    assert_ne!(record.flags & actuation::FLAG_BOTTOM_OPT, 0);
    assert_ne!(record.flags & actuation::FLAG_RAMPAGE, 0);
}

#[test]
fn editing_trip_keeps_rampage_bit() {
    let mut board = wired_board();
    board.actuation[0].flags |= actuation::FLAG_RAMPAGE;
    board.set_trip(0, 150).unwrap();
    assert_ne!(board.actuation[0].flags & actuation::FLAG_RAMPAGE, 0);
}

#[test]
fn editing_trip_keeps_axis_zero() {
    let mut board = wired_board();
    board.choice[0] = SwitchChoice::Unlisted(0);
    board.actuation[0].axis_type = 0;
    board.set_trip(0, 150).unwrap();
    assert_eq!(board.actuation[0].axis_type, 0);
}

#[test]
fn actuation_table_is_1008_bytes() {
    let bytes = actuation::encode_table(&[Record::default(); actuation::RECORDS]);
    assert_eq!(bytes.len(), 1008);
}

#[test]
fn fn_write_does_not_touch_the_base_map() {
    let mut board = wired_board();
    board.base[0] = keys::keyboard(0, 0x29);
    let before = board.base;
    board.fn_layer[28] = keys::keyboard(0, 0x45);
    let frames =
        frame::paginate(WIRED_FRAME, SET_FN, &keys::fn_write_bytes(&board.fn_layer)).unwrap();
    assert!(frames.iter().all(|frame| frame[1] == SET_FN));
    assert_eq!(board.base, before);
}

#[test]
fn base_write_does_not_touch_the_fn_layer() {
    let mut board = wired_board();
    board.fn_layer[28] = keys::keyboard(0, 0x45);
    let before = board.fn_layer;
    board.base[0] = keys::keyboard(0, 0x04);
    let bytes = keys::base_write_bytes(&board.base).unwrap();
    let frames = frame::paginate(WIRED_FRAME, SET_KEYS, &bytes).unwrap();
    assert!(frames.iter().all(|frame| frame[1] == SET_KEYS));
    assert_eq!(board.fn_layer, before);
}

#[test]
fn base_write_is_504_bytes() {
    let bytes = keys::base_write_bytes(&[KeyRecord::default(); keys::SLOTS]).unwrap();
    assert_eq!(bytes.len(), 504);
}

#[test]
fn fn_write_is_512_bytes() {
    let bytes = keys::fn_write_bytes(&[KeyRecord::default(); keys::SLOTS]);
    assert_eq!(bytes.len(), 512);
}

#[test]
fn page_type_2_keeps_the_hid_usage() {
    let record = keys::keyboard(0, 0x45);
    assert_eq!(record.encode(), [2, 0, 0x45, 0]);
}

#[test]
fn page_type_2_keeps_modifier_0x40() {
    let record = keys::keyboard(0x40, 0);
    assert_eq!(record.encode()[1], 0x40);
}

#[test]
fn page_type_3_keeps_a_little_endian_usage() {
    let record = keys::consumer(0x0223);
    assert_eq!(record.encode(), [3, 0x23, 0x02, 0]);
    assert_eq!(keys::consumer_usage(record), Some(0x0223));
}

#[test]
fn page_type_6_keeps_slot_mode_and_count() {
    assert_eq!(keys::macro_bind(1, 0, 7).encode(), [6, 1, 0, 7]);
}

#[test]
fn page_type_13_keeps_the_function_id() {
    let record = keys::device_function(0x12);
    assert_eq!(keys::function_id(record), Some(0x12));
}

#[test]
fn index_83_is_the_spacebar() {
    let space = layout::find(83).unwrap();
    assert_eq!(space.hid, 0x2C);
    assert_ne!(space.label, "60");
}

#[test]
fn socd_needs_both_keys() {
    let mut records = [KeyRecord::default(); keys::SLOTS];
    assert!(keys::apply_pair(&mut records, 49, 49, keys::socd(3, 0x04, 0x07)).is_err());
    keys::apply_pair(&mut records, 49, 51, keys::socd(3, 0x04, 0x07)).unwrap();
    assert_eq!(records[49], records[51]);
}

#[test]
fn clearing_socd_zeros_both_records() {
    let mut records = [KeyRecord::default(); keys::SLOTS];
    keys::apply_pair(&mut records, 49, 51, keys::socd(3, 0x04, 0x07)).unwrap();
    keys::clear_pair(&mut records, 49, 51).unwrap();
    assert!(records[49].is_empty() && records[51].is_empty());
}

#[test]
fn rapid_snap_needs_both_keys() {
    let mut records = [KeyRecord::default(); keys::SLOTS];
    assert!(keys::apply_pair(&mut records, 33, 33, keys::rapid_snap(0x14, 0x08)).is_err());
}

#[test]
fn dks_slot_63_is_rejected() {
    assert!(dks::check_slot(63).is_err());
    assert!(keys::dks_bind(63).is_err());
}

#[test]
fn firmware_dks_slot_63_does_not_block_a_read() {
    let mut board = wired_board();
    board.dks[63].press = 0;
    board.validate().unwrap();
    board.capture_snapshot().unwrap();
}

#[test]
fn macro_delay_65535_survives_a_round_trip() {
    let event = Event {
        delay_ms: 65535,
        hid: 0x04,
        down: true,
    };
    assert_eq!(event.encode(), [0xFF, 0xFF, 0x04, 0xB0]);
    assert_eq!(Event::decode(&event.encode()).unwrap(), event);
}

#[test]
fn macro_flag_must_be_down_or_up() {
    assert!(Event::decode(&[0, 0, 0x04, 0x90]).is_err());
    assert!(Event::decode(&[0x0A, 0x00, 0x04, 0xB0]).unwrap().down);
}

#[test]
fn report_rate_7_is_rejected() {
    assert!(Globals::default().set_report_rate(7).is_err());
}

#[test]
fn report_rate_6_lands_on_byte_5() {
    let mut globals = Globals::default();
    globals.set_report_rate(6).unwrap();
    assert_eq!(globals.raw[5], 6);
}

#[test]
fn deadzone_0_51_is_rejected() {
    assert!(Globals::default().set_top_dead(51).is_err());
}

#[test]
fn deadzone_0_50_is_accepted() {
    let mut globals = Globals::default();
    globals.set_top_dead(50).unwrap();
    assert_eq!(globals.raw[8], 50);
}

#[test]
fn sleep_31_minutes_is_rejected() {
    assert!(Globals::default().set_sleep_minutes(31).is_err());
}

#[test]
fn global_edit_preserves_unowned_bytes() {
    let mut globals = Globals::default();
    globals.raw[20] = 0x5A;
    globals.set_report_rate(3).unwrap();
    assert_eq!(globals.raw[20], 0x5A);
    assert_eq!(globals.raw[5], 3);
}

#[test]
fn brightness_6_is_rejected() {
    let light = Lighting {
        brightness: 6,
        ..Lighting::default()
    };
    assert!(light.encode().is_err());
}

#[test]
fn speed_6_is_rejected() {
    let light = Lighting {
        speed: 6,
        ..Lighting::default()
    };
    assert!(light.encode().is_err());
}

#[test]
fn mode_20_is_followed_by_the_color_table() {
    let mut board = wired_board();
    board.lighting.mode = 20;
    let order = board.command_order().unwrap();
    assert_eq!(order[order.len() - 2], SET_LIGHT);
    assert_eq!(*order.last().unwrap(), SET_COLOR);
    assert_eq!(lighting::encode_colors(&board.colors).len(), 504);
}

#[test]
fn color_record_starts_with_the_key_index() {
    let colors = [[9u8, 8, 7]; lighting::COLOR_RECORDS];
    let bytes = lighting::encode_colors(&colors);
    assert_eq!(bytes[0], 0);
    assert_eq!(bytes[4], 1);
    assert_eq!(bytes[4 * 17], 17);
}

#[test]
fn mode_21_reads_as_off() {
    let mut raw = Lighting::default().encode().unwrap();
    raw[0] = 21;
    assert_eq!(Lighting::decode(&raw).unwrap().mode, 0);
}

#[test]
fn color_mode_zero_is_preserved() {
    let light = Lighting {
        color_mode: 0,
        ..Lighting::default()
    };
    assert_eq!(light.encode().unwrap()[8], 0);
}

#[test]
fn short_fn_pack_is_rejected() {
    let json = r#"{"allFnPack":[1,2,3],"RTlist":[]}"#;
    assert!(profile::parse_document(json).is_err());
}

#[test]
fn rt_list_of_1024_uses_only_the_first_1008() {
    let mut bytes = vec![0u8; 1024];
    bytes[1007] = 0xAB;
    bytes[1023] = 0xFF;
    let list = serde_json::to_string(&bytes).unwrap();
    let json = format!(r#"{{"RTlist":{list}}}"#);
    let board = profile::parse_document(&json).unwrap();
    let table = actuation::encode_table(&board.actuation);
    assert_eq!(table.len(), 1008);
    assert_eq!(table[1007], 0xAB);
}

#[test]
fn hec_profile_without_rt_list_is_rejected() {
    assert!(profile::parse_document(r#"{"allFnPack":[]}"#).is_err());
}

#[test]
fn version_3_is_rejected() {
    let json = r#"{"format":"mini60-config","version":3,"device":{"vid":"0x0C45","pid":"0x80A2","firmware":"1.53"}}"#;
    assert!(profile::parse_document(json).is_err());
}

#[test]
fn another_product_id_is_rejected() {
    let mut board = wired_board();
    board.info = Some(hekit::info::DeviceInfo {
        vid: 0x0C45,
        pid: 0x80A2,
        firmware: "1.53".into(),
        battery: 0,
        axial_model: 0,
    });
    let mut text = profile::to_pretty(&board).unwrap();
    text = text.replace("0x80A2", "0x1234");
    assert!(profile::parse_document(&text).is_err());
}

#[test]
fn jade_ultra_profile_writes_axis_byte_2() {
    let mut board = wired_board();
    board.assign_switch(17, SwitchChoice::JadeUltra).unwrap();
    board.set_trip(17, 200).unwrap();
    assert_eq!(board.actuation[17].axis_type, 2);
    assert_eq!(board.choice[17], SwitchChoice::JadeUltra);
    let text = profile::to_pretty(&board).unwrap();
    let loaded = profile::parse_document(&text).unwrap();
    assert_eq!(loaded.actuation[17].axis_type, 2);
    assert_eq!(loaded.choice[17], SwitchChoice::JadeUltra);
}

#[test]
fn round_trip_keeps_3_00_1_25_and_0_75() {
    let mut board = wired_board();
    board.info = Some(hekit::info::DeviceInfo {
        vid: 0x0C45,
        pid: 0x80A2,
        firmware: "1.53".into(),
        battery: 0,
        axial_model: 0,
    });
    board.set_trip(0, 300).unwrap();
    board.set_rt_press(0, 125).unwrap();
    board.set_rt_release(0, 75).unwrap();
    let loaded = profile::parse_document(&profile::to_pretty(&board).unwrap()).unwrap();
    let raw = loaded.actuation[0].encode();
    assert_eq!(&raw[2..4], &300u16.to_le_bytes());
    assert_eq!(&raw[4..6], &125u16.to_le_bytes());
    assert_eq!(&raw[6..8], &75u16.to_le_bytes());
}

#[test]
fn truncated_json_writes_nothing() {
    assert!(profile::parse_document("{").is_err());
}

#[test]
fn no_path_emits_factory_reset_or_flash() {
    for cmd in [0x0F_u8, 0x4F] {
        assert!(matches!(
            frame::build_request(WIRED_FRAME, cmd, 0, &[], true),
            Err(Error::ForbiddenCommand(_))
        ));
    }
}

#[test]
fn no_path_emits_calibration_wipe() {
    for cmd in [0x64_u8, 0x65] {
        assert!(matches!(
            frame::paginate(WIRED_FRAME, cmd, &[0]),
            Err(Error::ForbiddenCommand(_))
        ));
    }
}

#[test]
fn mouse_page_and_mod_tap_and_toggle_round_trip() {
    assert_eq!(keys::mouse(1, 1).page, 1);
    assert_eq!(keys::mod_tap(0x29, 0xE0, 0x19).encode()[0], 9);
    assert_eq!(keys::toggle(0x2C).encode(), [10, 0x2C, 0, 0]);
}

#[test]
fn write_order_without_a_snapshot_is_the_hec_order() {
    let board = wired_board();
    assert_eq!(
        board.command_order().unwrap(),
        vec![
            SET_KEYS,
            SET_FN,
            SET_ACTUATION,
            SET_DKS,
            frame::SET_MACRO,
            SET_GLOBALS,
            SET_LIGHT
        ]
    );
}

#[test]
fn device_info_v153() {
    let mut payload = vec![0u8; 56];
    payload[4] = 0x45;
    payload[5] = 0x0C;
    payload[6] = 0xA2;
    payload[7] = 0x80;
    payload[8] = 0x53;
    payload[9] = 0x01;
    let info = hekit::info::parse(&payload).unwrap();
    assert_eq!(info.vid, 0x0C45);
    assert_eq!(info.pid, 0x80A2);
    assert_eq!(info.firmware, "1.53");
    payload[20] = 15;
    payload[21] = 0;
    let info = hekit::info::parse(&payload).unwrap();
    assert_eq!(info.axial_model, 15);
    assert_eq!(hekit::switches::default_axis_for_model(15), 6);
    assert_eq!(hekit::switches::default_axis_for_model(18), 1);
    assert_eq!(hekit::switches::default_axis_for_model(99), 6);
}

#[test]
fn axis_byte_zero_is_the_factory_switch() {
    assert_eq!(SwitchChoice::from_device_byte(0), SwitchChoice::Default);
    let label = SwitchChoice::Default.label_with(6);
    assert!(label.starts_with("De fábrica"));
    assert!(!label.contains("0x"));
}

#[test]
fn read_rt_off_exports_and_reloads_unchanged() {
    let mut board = wired_board();
    board.info = Some(hekit::info::DeviceInfo {
        vid: 0x0C45,
        pid: 0x80A2,
        firmware: "1.53".into(),
        battery: 0,
        axial_model: 15,
    });
    board.choice[4] = SwitchChoice::Default;
    board.actuation[4] = Record {
        axis_type: 0,
        flags: 0,
        trip: 0,
        rt_press: 0,
        rt_release: 0,
    };
    let loaded = profile::parse_document(&profile::to_pretty(&board).unwrap()).unwrap();
    assert_eq!(loaded.actuation[4].encode(), board.actuation[4].encode());
    assert_eq!(loaded.choice[4], SwitchChoice::Default);
}

#[test]
fn binding_labels_never_use_hex() {
    let letter = hekit::binding::label_of(keys::keyboard(0, 0x04));
    assert_eq!(letter, "A");
    assert!(!letter.contains("0x"));
    let custom = KeyRecord {
        page: 99,
        b1: 0xAB,
        b2: 0xCD,
        b3: 1,
    };
    assert_eq!(hekit::binding::label_of(custom), "Personalizada");
    assert_eq!(hekit::binding::function_label(2), "BT 1");
}

#[test]
fn an_unchanged_board_sends_no_set() {
    let mut board = wired_board();
    board.capture_snapshot().unwrap();
    let mut endpoint = Endpoint::new(MockIo::wired());
    sync::upload(&mut endpoint, &mut board).unwrap();
    assert!(endpoint.io.frames.iter().all(|frame| frame[1] < 0x20));
}

#[test]
fn only_the_dirty_fn_table_is_written() {
    let mut board = wired_board();
    board.capture_snapshot().unwrap();
    board.fn_layer[28] = keys::keyboard(0, 0x45);
    let mut endpoint = Endpoint::new(MockIo::wired());
    sync::upload(&mut endpoint, &mut board).unwrap();
    let sets: Vec<u8> = endpoint
        .io
        .frames
        .iter()
        .map(|frame| frame[1])
        .filter(|cmd| *cmd >= 0x20)
        .collect();
    assert!(!sets.is_empty());
    assert!(sets.iter().all(|cmd| *cmd == SET_FN));
}

#[test]
fn hec_object_pack_is_accepted() {
    let mut object = serde_json::Map::new();
    for index in 0..actuation::TABLE {
        object.insert(index.to_string(), serde_json::json!(0));
    }
    object.insert("0".into(), serde_json::json!(2));
    let json = serde_json::json!({ "RTlist": object });
    let board = profile::parse_document(&json.to_string()).unwrap();
    assert_eq!(board.actuation[0].axis_type, 2);
}

#[test]
fn jade_ultra_map_survives_a_read_overlay() {
    let mut board = wired_board();
    board.actuation[17].axis_type = 2;
    board.choice[17] = SwitchChoice::from_device_byte(2);
    let mut map = hekit::switch_map::SwitchMap::default();
    map.mark([17]);
    map.overlay(&mut board);
    assert_eq!(board.choice[17], SwitchChoice::JadeUltra);
    board.choice[17] = SwitchChoice::Axis(2);
    map.overlay(&mut board);
    assert_eq!(board.choice[17], SwitchChoice::JadeUltra);
}

#[test]
fn axis_1_cap_is_higher_on_the_dongle() {
    assert_eq!(SwitchChoice::Axis(1).cap(false, 6).unwrap(), 330);
    assert_eq!(SwitchChoice::Axis(1).cap(true, 6).unwrap(), 340);
}

#[test]
fn bottom_row_follows_hec() {
    let bottom: Vec<u16> = layout::keys()
        .into_iter()
        .filter(|key| key.y == 4.0)
        .map(|key| key.index)
        .collect();
    assert_eq!(bottom, vec![80, 81, 82, 83, 84, 86, 87, 85]);
}

#[test]
fn fn_number_row_is_locked_to_f_keys() {
    for index in 17..=28 {
        assert!(hekit::binding::fn_locked(index), "{index}");
    }
    for index in [0, 16, 29, 33, 92] {
        assert!(!hekit::binding::fn_locked(index), "{index}");
    }
}

#[test]
fn version_1_profile_still_imports() {
    let mut board = wired_board();
    board.info = Some(hekit::info::DeviceInfo {
        vid: 0x0C45,
        pid: 0x80A2,
        firmware: "1.53".into(),
        battery: 0,
        axial_model: 0,
    });
    let text = profile::to_pretty(&board)
        .unwrap()
        .replace("\"version\": 2", "\"version\": 1");
    let loaded = profile::parse_document(&text).unwrap();
    assert_eq!(loaded.actuation[0].trip, board.actuation[0].trip);
}

fn rt_list_zeros() -> Vec<u8> {
    vec![0u8; actuation::TABLE]
}

#[test]
fn partial_hec_over_a_read_dirties_only_actuation() {
    let mut board = wired_board();
    board.base[0] = keys::keyboard(0, 0x04);
    board.lighting.mode = 4;
    board.capture_snapshot().unwrap();
    let loaded =
        profile::parse_document(&serde_json::json!({ "RTlist": rt_list_zeros() }).to_string())
            .unwrap();
    board.overlay_present(&loaded).unwrap();
    let order = board.command_order().unwrap();
    assert_eq!(order, vec![SET_ACTUATION]);
    assert_eq!(board.base[0], keys::keyboard(0, 0x04));
    assert_eq!(board.lighting.mode, 4);
}

#[test]
fn short_dks_pack_is_rejected() {
    let json = serde_json::json!({
        "RTlist": rt_list_zeros(),
        "allDksPack": [1, 2, 3],
    });
    assert!(profile::parse_document(&json.to_string()).is_err());
}

#[test]
fn hec_macro_pack_round_trip() {
    let events = vec![vec![Event {
        delay_ms: 12,
        hid: 0x05,
        down: true,
    }]];
    let image = macro_store::encode_image(&events).unwrap();
    let json = serde_json::json!({
        "RTlist": rt_list_zeros(),
        "allMacroPack": image,
    });
    let board = profile::parse_document(&json.to_string()).unwrap();
    assert!(board.present.macros);
    assert!(!board.present.base);
    assert_eq!(board.raw_macros, image);
    assert!(!board.macros_edited);
    assert_eq!(board.payload(SET_MACRO).unwrap(), image);
}

#[test]
fn file_raw_macros_are_not_replaced_by_an_empty_directory() {
    let events = vec![vec![Event {
        delay_ms: 8,
        hid: 0x04,
        down: false,
    }]];
    let image = macro_store::encode_image(&events).unwrap();
    let mut board = wired_board();
    board.origin = Origin::File;
    board.raw_macros = image.clone();
    board.macros.clear();
    board.macros_edited = false;
    assert_eq!(board.payload(SET_MACRO).unwrap(), image);
}

#[test]
fn mode_20_color_change_does_not_resend_the_light_block() {
    let mut board = wired_board();
    board.lighting.mode = 20;
    board.capture_snapshot().unwrap();
    board.colors[17] = [1, 2, 3];
    assert_eq!(board.command_order().unwrap(), vec![SET_COLOR]);
}

#[test]
fn mode_20_brightness_change_does_not_resend_colors() {
    let mut board = wired_board();
    board.lighting.mode = 20;
    board.capture_snapshot().unwrap();
    board.lighting.brightness = 2;
    assert_eq!(board.command_order().unwrap(), vec![SET_LIGHT]);
}

#[test]
fn light_byte_5_survives_a_brightness_change() {
    let mut raw = Lighting::default().encode().unwrap();
    raw[5] = 0x3C;
    let mut light = Lighting::decode(&raw).unwrap();
    light.brightness = 3;
    let out = light.encode().unwrap();
    assert_eq!(out[5], 0x3C);
    assert_eq!(out[9], 3);
}

#[test]
fn short_read_chunk_is_rejected() {
    let mut mock = MockIo::wired();
    mock.reply_len = Some(0);
    let mut endpoint = Endpoint::new(mock);
    assert!(matches!(
        endpoint.read_table(0x17, 8),
        Err(Error::BadLength { .. })
    ));
}

#[test]
fn macro_offset_past_u16_is_rejected() {
    let mut directory = vec![0u8; macro_store::DIRECTORY];
    directory[..4].copy_from_slice(&70_000u32.to_le_bytes());
    let mock = MockIo::wired().with_table(GET_MACRO, directory);
    let mut endpoint = Endpoint::new(mock);
    assert!(sync::download(&mut endpoint).is_err());
}

#[test]
fn decode_image_round_trips_encode_image() {
    let events = vec![
        vec![Event {
            delay_ms: 10,
            hid: 0x04,
            down: true,
        }],
        Vec::new(),
        vec![Event {
            delay_ms: 20,
            hid: 0x05,
            down: false,
        }],
    ];
    let bytes = macro_store::encode_image(&events).unwrap();
    assert_eq!(macro_store::decode_image(&bytes).unwrap(), events);
}

#[test]
fn dks_gap_bytes_survive_a_round_trip() {
    let mut raw = [0u8; dks::SLOT_BYTES];
    raw[4] = 9;
    raw[6] = 8;
    raw[8] = 7;
    raw[10] = 6;
    let slot = dks::Slot::decode(&raw).unwrap();
    assert_eq!(slot.encode()[4], 9);
    assert_eq!(slot.encode()[10], 6);
}
