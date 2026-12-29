use std::assert_matches;

use hekit::Error;
use hekit::model::{
    Action, Config, Dks, DksAction, Input, Layer, MACRO_BYTES, MacroEvent, MouseButton, Repeat,
    Socd, Stage, Switch, Table, factory_switch, key, keys, palette,
};

/// Los bytes que el firmware 1.55 espera. Ver «Teclas» en `docs/PROTOCOL.md`.
#[test]
fn every_action_has_the_bytes_the_firmware_expects() {
    for (action, bytes) in [
        (Action::Default, [0, 0, 0, 0]),
        (Action::Click(MouseButton::Middle), [1, 1, 4, 0]),
        (Action::Wheel(-1), [1, 3, 255, 0]),
        (Action::press(0x04), [2, 0, 4, 0]),
        (Action::press(0xE1), [2, 2, 0, 0]),
        (Action::Key { mods: 5, hid: 0x4C }, [2, 5, 0x4C, 0]),
        (Action::Media(0x0192), [3, 0x92, 0x01, 0]),
        (
            Action::Macro {
                slot: 3,
                repeat: Repeat::Times(7),
            },
            [6, 3, 1, 7],
        ),
        (
            Action::Macro {
                slot: 3,
                repeat: Repeat::UntilPressed,
            },
            [6, 3, 2, 0],
        ),
        (Action::Dks(2), [8, 2, 0, 0]),
        (
            Action::ModTap {
                hold: 0xE0,
                tap: 0x29,
                centis: 20,
            },
            [9, 0xE0, 0x29, 20],
        ),
        (Action::Toggle(4), [10, 4, 0, 0]),
        (
            Action::Socd {
                mode: Socd::Last,
                a: 4,
                b: 7,
            },
            [11, 3, 4, 7],
        ),
        (Action::Snap { a: 4, b: 7 }, [12, 0, 4, 7]),
        (Action::Function(22), [13, 0, 0, 22]),
    ] {
        assert_eq!(action.encode(), bytes, "{action:?}");
        assert_eq!(Action::decode(bytes), action);
    }
}

#[test]
fn bytes_hekit_does_not_know_are_kept() {
    for kind in 0..=255 {
        for rest in [[0, 0, 0], [1, 2, 3], [255, 255, 255], [3, 0, 9]] {
            let raw = [kind, rest[0], rest[1], rest[2]];
            assert_eq!(Action::decode(raw).encode(), raw);
        }
    }
    let mut config = Config::default();
    let raw = [0, 0x82, 0x2C, 0x01, 30, 0, 40, 0];
    config.put(Table::Actuation, 49 * 8, &raw).unwrap();
    let mut actuation = config.actuation(49);
    actuation.set_full_travel(true);
    config.set_actuation(49, actuation);
    assert_eq!(
        config.bytes(Table::Actuation)[49 * 8 + 1],
        0x83,
        "los otros bits siguen ahí"
    );
}

#[test]
fn the_palette_never_offers_a_reset_nor_what_fn_ignores() {
    let actions: Vec<Action> = palette()
        .into_iter()
        .flat_map(|(_, actions)| actions)
        .collect();
    assert!(!actions.contains(&Action::Function(1)));
    for action in actions {
        assert!(action.works_on_fn(), "{action:?}");
        assert_eq!(Action::decode(action.encode()), action);
    }
}

#[test]
fn a_key_sits_where_the_firmware_has_it() {
    assert_eq!(keys().len(), 61);
    for (index, hid) in [
        (0, 0x29),
        (49, 0x04),
        (76, 0x28),
        (83, 0x2C),
        (92, 0x2A),
        (85, 0xAF),
    ] {
        assert_eq!(key(index).unwrap().hid, hid);
    }
}

#[test]
fn a_macro_table_keeps_mouse_steps_and_never_outgrows_the_flash() {
    let event = |input, down| MacroEvent {
        wait: 300,
        input,
        down,
    };
    let macros = vec![
        vec![event(Input::Key(4), true), event(Input::Key(4), false)],
        vec![],
        vec![event(Input::Mouse(1), true), event(Input::Wheel(-1), true)],
        vec![event(Input::Other(0x40, 9), false)],
    ];
    let mut config = Config::default();
    config.set_macros(&macros).unwrap();
    let image = config.bytes(Table::Macros);
    assert_eq!(image[..12], [0x90, 1, 0, 0, 0, 0, 0, 0, 0x9C, 1, 0, 0]);
    assert_eq!(
        image[400..412],
        [4, 0, 0, 0, 0x2C, 1, 4, 0xB0, 0x2C, 1, 4, 0x30]
    );
    assert_eq!(config.macros()[..4], macros);

    let fits = (MACRO_BYTES - 4) / 4;
    config
        .set_macros(&[vec![event(Input::Key(4), true); fits]])
        .unwrap();
    assert_eq!(config.bytes(Table::Macros).len(), Table::Macros.size());
    let full = config.clone();
    assert_matches!(
        config.set_macros(&[vec![event(Input::Key(4), true); fits + 1]]),
        Err(Error::Invalid(_))
    );
    assert!(config == full, "lo que no cabe no cambia nada");
}

#[test]
fn a_damaged_macro_reads_as_empty() {
    let mut config = Config::default();
    for (slot, offset) in [(0, 3_u32), (1, 4606), (2, u32::MAX)] {
        config
            .put(Table::Macros, slot * 4, &offset.to_le_bytes())
            .unwrap();
    }
    assert!(config.macros().iter().all(Vec::is_empty));
}

#[test]
fn a_dks_slot_holds_or_taps_at_each_point() {
    let mut dks = Dks::blank();
    dks.actions[1] = DksAction { mods: 1, hid: 6 };
    dks.set_stage(1, 0, Stage::Hold);
    dks.set_stage(1, 3, Stage::Tap);
    let mut config = Config::default();
    config.set_dks(5, dks);
    let expected = [16, 30, 30, 16, 0, 0, 1, 6, 0, 0, 0, 0, 0x20, 0, 0, 0x02];
    assert_eq!(config.bytes(Table::Dks)[80..96], expected);
    assert_eq!(config.dks(5), dks);
    assert_eq!(config.free_dks_slot(), Some(0));
    config.set_action(Layer::Base, 49, Action::Dks(0));
    assert_eq!(config.free_dks_slot(), Some(1));
}

#[test]
fn a_switch_has_the_travel_and_the_name_of_its_axis() {
    for (switch, axis, travel) in [
        (Switch::Factory, 0, 340),
        (Switch::JadeUltra, 2, 320),
        (Switch::Axis(1), 1, 330),
        (Switch::Axis(3), 3, 330),
        (Switch::Axis(8), 8, 340),
    ] {
        assert_eq!((switch.axis(), switch.travel()), (axis, travel));
    }
    assert_eq!(factory_switch(15), Switch::Axis(6));
    // El modelo 18 no es «Madera gris», y el de fábrica es el 7 aunque hec diga 6.
    assert_eq!(factory_switch(18), Switch::Axis(7));
    assert_eq!(Config::default().actuation(0).effective_trip(), 150);
}
