//! Lo mismo contra un teclado de verdad. Hay que pedirlo, porque escribe en él:
//!
//! `cargo test --test hardware -- --ignored --nocapture`

use std::time::Instant;

use ultra_he::device::{self, Hidraw, Keyboard};
use ultra_he::model::{Action, Config, Edits, Input, Layer, MacroEvent, Table};

fn read(keyboard: &mut Keyboard<Hidraw>) -> Config {
    device::read(keyboard, &mut |_| {}).unwrap().config
}

fn write(keyboard: &mut Keyboard<Hidraw>, wanted: &Config) -> ultra_he::Result<()> {
    let edits = Edits::between(&read(keyboard), wanted);
    let start = Instant::now();
    let result = device::write(keyboard, &edits, |_| Ok(()), &mut |_| {});
    println!(
        "{:?} en {:?}: {:?}",
        edits.count(),
        start.elapsed(),
        result.is_ok()
    );
    result.map(drop)
}

/// Cambia un poco cada tabla, en registros sin tecla, y deja todo como estaba.
#[test]
#[ignore = "escribe en el teclado conectado"]
fn every_table_can_be_changed_and_restored() {
    let mut keyboard = Keyboard::open().unwrap();
    let start = Instant::now();
    let original = read(&mut keyboard);
    println!("leído en {:?}", start.elapsed());
    assert!(
        read(&mut keyboard) == original,
        "dos lecturas seguidas son iguales"
    );

    let mut wanted = original.clone();
    wanted.set_action(Layer::Base, 1, Action::press(0xE1));
    wanted.set_action(Layer::Fn, 1, Action::press(4));
    wanted.set_color(1, [1, 2, 3]);
    let mut actuation = wanted.actuation(1);
    (actuation.axis, actuation.trip, actuation.press) = (2, 210, 15);
    wanted.set_actuation(1, actuation);
    let mut dks = wanted.dks(63);
    dks.points[0] = dks.points[0].wrapping_add(1);
    wanted.set_dks(63, dks);
    let mut macros = wanted.macros();
    macros[99] = vec![MacroEvent {
        wait: 10,
        input: Input::Key(4),
        down: true,
    }];
    wanted.set_macros(&macros).unwrap();
    let mut settings = wanted.settings();
    settings.bottom_dead ^= 1;
    wanted.set_settings(settings);
    let mut light = wanted.light();
    light.effect = 1;
    light.multicolor = false;
    light.color = [0, 80, 255];
    light.brightness = 3;
    wanted.set_light(light);

    // Nada puede impedir que se restaure, así que se comprueba después.
    let changed = write(&mut keyboard, &wanted);
    let after = device::read(&mut keyboard, &mut |_| {});
    let restored = write(&mut keyboard, &original);
    changed.unwrap();
    restored.unwrap();
    let after = after.unwrap().config;
    let last = read(&mut keyboard);
    for table in Table::ALL {
        assert_eq!(
            after.bytes(table),
            wanted.bytes(table),
            "escribir {}",
            table.name()
        );
        assert_eq!(
            last.bytes(table),
            original.bytes(table),
            "restaurar {}",
            table.name()
        );
    }
}
