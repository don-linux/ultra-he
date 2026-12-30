use std::assert_matches;
use std::time::Duration;

use ultra_he::device::{self, Frame, Link, Snapshot, Travel};
use ultra_he::model::{Action, Config, Edits, Input, Layer, Light, MacroEvent, Repeat, Table, key};
use ultra_he::{Error, Result};

use crate::fake::{ACTUATION, FN, Fake, KEYS, LIGHT, MACROS, factory};

const LINKS: [Link; 2] = [Link::Cable, Link::Receiver];

fn read(fake: &mut Fake) -> Snapshot {
    device::read(&mut fake.keyboard(), &mut |_| {}).unwrap()
}

/// Cambia el teclado como lo haría la ventana: leer, editar y escribir la diferencia.
fn write(fake: &mut Fake, change: impl FnOnce(&mut Config)) -> Result<Snapshot> {
    let before = read(fake);
    let mut wanted = before.config.clone();
    change(&mut wanted);
    fake.seen.clear();
    let edits = Edits::between(&before.config, &wanted);
    device::write(&mut fake.keyboard(), &edits, |_| Ok(()), &mut |_| {})
}

#[test]
fn a_frame_never_leaves_its_table() {
    for size in [64, 32] {
        for table in Table::ALL {
            let end = table.size();
            Frame::write(size, table, end - 4, &[1; 4]).unwrap();
            assert_matches!(
                Frame::write(size, table, end - 3, &[1; 4]),
                Err(Error::OutOfTable { .. }),
                "{table:?}"
            );
            assert_matches!(
                Frame::read(size, table, end, 1),
                Err(Error::OutOfTable { .. }),
                "{table:?}"
            );
        }
        assert_matches!(
            Frame::write(size, Table::Keys, 0, &vec![1; size - 7]),
            Err(Error::OutOfTable { .. })
        );
    }
}

#[test]
fn a_frame_is_laid_out_as_the_firmware_reads_it() {
    let frame = Frame::write(64, Table::Keys, 0x144, &[2, 0, 4, 0]).unwrap();
    assert_eq!(
        frame.bytes()[..12],
        [0xAA, 0x22, 4, 0x44, 0x01, 0, 1, 0, 2, 0, 4, 0]
    );
    let frame = Frame::read(32, Table::Dks, 0, 24).unwrap();
    assert_eq!(frame.bytes()[..8], [0xAA, 0x18, 24, 0, 0, 0, 0, 0]);
}

#[test]
fn both_links_read_the_same_keyboard() {
    let configs = LINKS.map(|link| {
        let mut fake = Fake::new(link);
        fake.flash[ACTUATION + 49 * 8..][..4].copy_from_slice(&[1, 0, 0x54, 0x01]);
        fake.flash[FN + 33 * 4..][..4].copy_from_slice(&[2, 0, 4, 0]);
        let snapshot = read(&mut fake);
        assert_eq!(snapshot.identity.firmware, "1.55");
        assert_eq!(snapshot.identity.battery.is_some(), link == Link::Receiver);
        snapshot.config
    });
    // Fuera de tope por cable y dentro por el receptor: se lee igual, sin rechazarlo.
    assert_eq!(configs[0].actuation(49).trip, 340);
    assert_eq!(configs[0].action(Layer::Fn, 33), Action::press(4));
    assert_eq!(configs[0].action(Layer::Fn, 34), Action::Default);
    assert_eq!(configs[0], configs[1]);
}

#[test]
fn foreign_reports_and_lost_answers_do_not_mix_tables() {
    let mut clean = Fake::new(Link::Cable);
    let expected = read(&mut clean);
    let mut fake = Fake::new(Link::Cable);
    let mut travel = vec![0; 64];
    travel[..3].copy_from_slice(&[0x55, 0xFB, 49]);
    let mut sleeping = vec![0; 64];
    sleeping[..3].copy_from_slice(&[0x55, 0xFC, 4]);
    // Una respuesta atrasada, del mismo comando pero de otro sitio de la tabla.
    let mut late = vec![7; 64];
    late[..5].copy_from_slice(&[0x55, 0x12, 56, 0xFF, 0x01]);
    fake.noise = vec![travel, sleeping, late];
    fake.lose = 2;
    assert_eq!(read(&mut fake), expected);
    let saved = write(&mut fake, |config| {
        config.set_action(Layer::Base, 49, Action::press(5));
    });
    assert_eq!(
        saved.unwrap().config.action(Layer::Base, 49),
        Action::press(5)
    );
}

#[test]
fn a_silent_keyboard_is_an_error_and_not_a_hang() {
    let mut fake = Fake::new(Link::Cable);
    fake.lose = usize::MAX;
    let result = device::read(&mut fake.keyboard(), &mut |_| {});
    assert_matches!(result, Err(Error::Timeout));
}

#[test]
fn only_what_changed_is_written() {
    for link in LINKS {
        let mut fake = Fake::new(link);
        write(&mut fake, |config| {
            config.set_action(Layer::Base, 49, Action::press(5));
        })
        .unwrap();
        assert_eq!(
            fake.writes(),
            [(0x22, 49 * 4, 4)],
            "una tecla es un borrado de flash"
        );
        assert_eq!(fake.flash[KEYS + 49 * 4..][..4], [2, 0, 5, 0]);

        write(&mut fake, |_| {}).unwrap();
        assert_eq!(fake.writes(), [], "sin cambios no se escribe");
    }
}

#[test]
fn every_table_survives_a_full_rewrite_and_the_code_stays_intact() {
    for link in LINKS {
        let mut fake = Fake::new(link);
        let event = MacroEvent {
            wait: 10,
            input: Input::Key(4),
            down: true,
        };
        let written = write(&mut fake, |config| {
            for index in 0..128 {
                let mut actuation = config.actuation(index);
                actuation.trip = 200;
                config.set_actuation(index, actuation);
                config.set_action(Layer::Base, index, Action::press(4));
                config.set_action(Layer::Fn, index, Action::press(5));
                config.set_color(index, [1, 2, 3]);
            }
            for slot in 0..64 {
                let mut dks = config.dks(slot);
                dks.points = [9, 9, 9, 9];
                config.set_dks(slot, dks);
            }
            config.set_macros(&[vec![event; 1051]]).unwrap();
            let mut settings = config.settings();
            settings.rate = 5;
            config.set_settings(settings);
            let mut light = config.light();
            light.effect = 7;
            config.set_light(light);
        })
        .unwrap();
        assert!(fake.code_is_intact());
        for (command, offset, len) in fake.writes() {
            assert_eq!(
                offset / 512,
                (offset + len - 1) / 512,
                "{command:02X} cruza de página"
            );
        }
        assert_eq!(read(&mut fake).config, written.config);
    }
}

#[test]
fn changes_made_on_the_keyboard_meanwhile_are_kept() {
    let mut fake = Fake::new(Link::Cable);
    let before = read(&mut fake).config;
    let mut wanted = before.clone();
    let mut light = wanted.light();
    light.brightness = 2;
    wanted.set_light(light);
    let edits = Edits::between(&before, &wanted);
    // Mientras se edita, alguien cambia el efecto con Fn.
    fake.light = Some([7, 255, 255, 255, 0, 0, 0, 0, 1, 5, 3, 0]);
    let mut backup = None;
    let keep = |now: &Snapshot| {
        backup = Some(now.config.clone());
        Ok(())
    };
    device::write(&mut fake.keyboard(), &edits, keep, &mut |_| {}).unwrap();
    assert_eq!(fake.flash[LIGHT], 7);
    assert_eq!(fake.flash[LIGHT + 9], 2);
    // El respaldo es lo que había en el teclado, no lo que se va a escribir.
    let backup = backup.unwrap().light();
    assert_eq!((backup.effect, backup.brightness), (7, 5));
}

#[test]
fn nothing_is_written_without_a_backup() {
    let mut fake = Fake::new(Link::Cable);
    let before = read(&mut fake).config;
    let mut wanted = before.clone();
    wanted.set_action(Layer::Base, 49, Action::press(5));
    let edits = Edits::between(&before, &wanted);
    let full_disk = |_: &Snapshot| Err(Error::File("disco lleno".to_owned()));
    let result = device::write(&mut fake.keyboard(), &edits, full_disk, &mut |_| {});
    assert_matches!(result, Err(Error::File(_)));
    assert_eq!(fake.writes(), []);
}

#[test]
fn a_write_that_does_not_stick_is_reported() {
    let mut fake = Fake::new(Link::Cable);
    fake.broken_flash = true;
    let result = write(&mut fake, |config| {
        config.set_action(
            Layer::Base,
            49,
            Action::Macro {
                slot: 0,
                repeat: Repeat::Once,
            },
        );
    });
    assert_matches!(result, Err(Error::NotSaved("las teclas")));
}

/// El teclado informa de otra luz que la guardada. Escribir no debe creer que falló.
#[test]
fn the_light_is_read_back_as_it_was_written() {
    let mut fake = Fake::new(Link::Cable);
    for (effect, multicolor) in [(1, false), (8, true), (20, false), (0, true)] {
        let saved = write(&mut fake, |config| {
            let light = config.light();
            config.set_light(Light {
                effect,
                multicolor,
                color: [10, 20, 30],
                reversed: !light.reversed,
                ..light
            });
        })
        .unwrap()
        .config
        .light();
        assert_eq!(
            (saved.effect, saved.multicolor, saved.color),
            (effect, multicolor, [10, 20, 30])
        );
        assert_eq!(read(&mut fake).config.light(), saved);
    }
}

#[test]
fn a_fn_key_goes_back_to_factory_on_both_links() {
    for link in LINKS {
        let mut fake = Fake::new(link);
        fake.flash[FN + 33 * 4..][..4].copy_from_slice(&[2, 0, 4, 0]);
        let saved = write(&mut fake, |config| {
            config.set_action(Layer::Fn, 33, Action::Default);
        })
        .unwrap();
        assert_eq!(fake.flash[FN + 33 * 4..][..4], [0; 4]);
        assert_eq!(saved.config.action(Layer::Fn, 33), Action::Default);
        assert_eq!(factory(key(33).unwrap()), [13, 0, 0, 2]);
    }
}

#[test]
fn calibration_always_gives_the_keyboard_back() {
    let mut fake = Fake::new(Link::Cable);
    let mut report = vec![0; 64];
    report[..13].copy_from_slice(&[0x55, 0xFB, 49, 1, 0, 0, 0, 0, 0, 0, 0x4A, 0x01, 0x22]);
    fake.noise = vec![report];

    let mut keyboard = fake.keyboard();
    let mut calibration = keyboard.calibrate().unwrap();
    calibration.finish().unwrap();
    assert!(!fake.calibrating, "terminada");

    fake.noise.clear();
    let mut keyboard = fake.keyboard();
    calibration = keyboard.calibrate().unwrap();
    assert_matches!(calibration.next(Duration::ZERO), Ok(None));
    drop(calibration);
    assert!(!fake.calibrating, "abandonada a medias");

    // Empezó, pero ninguna de sus respuestas llega.
    fake.lose = 3;
    assert_matches!(fake.keyboard().calibrate().err(), Some(Error::Timeout));
    assert!(!fake.calibrating, "sin respuesta al empezar");
}

#[test]
fn a_travel_report_is_read_and_others_are_ignored() {
    let mut report = vec![0; 64];
    report[..13].copy_from_slice(&[0x55, 0xFB, 49, 1, 0, 0, 0, 0, 0, 0, 0x4A, 0x01, 0x22]);
    let expected = Travel {
        key: 49,
        done: true,
        depth: 330,
    };
    assert_eq!(Travel::parse(&report), Some(expected));
    report[1] = 0xFC;
    assert_eq!(Travel::parse(&report), None);
    assert_eq!(Travel::parse(&[0x55, 0xFB]), None);
}

/// La ventana lee solo las macros que hay. Lo que quedó detrás de otras más largas no se ve,
/// pero tampoco puede colarse en las que se escriban después.
#[test]
fn only_the_macros_in_use_are_read_and_leftovers_do_no_harm() {
    let step = |code| MacroEvent {
        wait: 0,
        input: Input::Key(code),
        down: false,
    };
    let (index, table) = (400, Table::Macros.size());
    for (macros, used) in [
        (vec![], index),
        (vec![vec![step(4)]], index + 8),
        (
            vec![vec![step(4); 30], vec![], vec![step(5); 9]],
            index + 164,
        ),
    ] {
        let mut fake = Fake::new(Link::Cable);
        write(&mut fake, |config| config.set_macros(&macros).unwrap()).unwrap();
        fake.flash[MACROS + used..MACROS + table].fill(0xEE);
        fake.seen.clear();

        let shown = device::read_used(&mut fake.keyboard(), &mut |_| {}).unwrap();
        let asked = fake.seen.iter().filter(|(command, ..)| *command == 0x15);
        assert_eq!(asked.map(|(.., len)| len).sum::<usize>(), used);
        let mut whole = read(&mut fake).config;
        assert_eq!(shown.config.macros(), whole.macros());

        let longer = vec![vec![step(6); 200]];
        let mut wanted = shown.config.clone();
        wanted.set_macros(&longer).unwrap();
        let edits = Edits::between(&shown.config, &wanted);
        device::write(&mut fake.keyboard(), &edits, |_| Ok(()), &mut |_| {}).unwrap();
        whole.set_macros(&longer).unwrap();
        assert_eq!(read(&mut fake).config, whole);
    }

    // Un índice dañado no lleva a pedir nada fuera de la tabla.
    let mut fake = Fake::new(Link::Cable);
    fake.flash[MACROS..MACROS + 4].fill(0xFF);
    device::read_used(&mut fake.keyboard(), &mut |_| {}).unwrap();
}
