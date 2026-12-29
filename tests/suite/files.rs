use std::assert_matches;
use std::collections::BTreeSet;
use std::fs;

use serde_json::{Value, json};
use ultra_he::device::{self, Link};
use ultra_he::error::Error;
use ultra_he::model::{Action, Config, Input, Layer, MacroEvent, Table};
use ultra_he::profile::{self, Profile};
use ultra_he::storage;

use crate::fake::Fake;

fn opened(profile: &Profile) -> Config {
    let mut config = Config::default();
    profile.edits.apply(&mut config).unwrap();
    config
}

fn hec(extra: &Value) -> Value {
    let mut file = json!({
        "productId": 0x80A2,
        "deviceName": "MINI 60 HE PRO",
        "RTlist": vec![0; 1024],
    });
    file.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    file
}

fn import(extra: &Value) -> ultra_he::Result<Config> {
    profile::parse(&hec(extra).to_string()).map(|profile| opened(&profile))
}

#[test]
fn a_profile_brings_back_every_byte() {
    let mut fake = Fake::new(Link::Cable);
    let mut config = device::read(&mut fake.keyboard(), &mut |_| {})
        .unwrap()
        .config;
    config.set_action(Layer::Base, 49, Action::Unknown([7, 1, 2, 3]));
    config.set_action(Layer::Fn, 49, Action::press(4));
    config.set_color(92, [1, 2, 3]);
    let step = MacroEvent {
        wait: 9,
        input: Input::Mouse(1),
        down: true,
    };
    config.set_macros(&[vec![step]]).unwrap();
    let text = profile::to_json(&config, &[49, 50].into(), "1.55").unwrap();
    let profile = profile::parse(&text).unwrap();
    assert_eq!(opened(&profile), config);
    assert_eq!(profile.jade_ultra, Some(BTreeSet::from([49, 50])));
}

#[test]
fn a_file_that_would_harm_the_keyboard_is_refused() {
    let table = |name: &str, hex: &str| {
        json!({"format": "ultra-he", "version": 3, "tables": {name: hex}}).to_string()
    };
    for (case, text) in [
        ("no es JSON", "{".to_owned()),
        ("no es un perfil", "{}".to_owned()),
        (
            "hekit",
            json!({"format": "mini60-config", "version": 2}).to_string(),
        ),
        (
            "versión futura",
            json!({"format": "ultra-he", "version": 4, "tables": {}}).to_string(),
        ),
        ("medio byte", table("keys", "123")),
        ("no es hexadecimal", table("keys", "zz")),
        (
            "más larga que su tabla",
            table("actuation", &"01".repeat(1025)),
        ),
        (
            "tasa 1, que deja mudo el teclado",
            table("globals", "000000000001"),
        ),
        ("efecto que no existe", table("light", "63")),
        (
            "otro teclado",
            hec(&json!({"deviceName": "K87"})).to_string(),
        ),
        ("otro producto", hec(&json!({"productId": 1})).to_string()),
        ("RTlist corta", hec(&json!({"RTlist": [1, 2]})).to_string()),
        (
            "un valor que no es un byte",
            hec(&json!({"allFnPack": vec![300; 512]})).to_string(),
        ),
    ] {
        assert_matches!(profile::parse(&text), Err(Error::File(_)), "{case}");
    }
}

#[test]
fn a_web_driver_profile_changes_only_what_it_brings() {
    let profile = profile::parse(&hec(&json!({"zone": {"topValue": 30}})).to_string()).unwrap();
    assert_eq!(
        profile.edits.count(),
        [(Table::Actuation, 1), (Table::Globals, 1)]
    );
    let mut config = Config::default();
    config.put(Table::Globals, 0, &[9; 16]).unwrap();
    profile.edits.apply(&mut config).unwrap();
    assert_eq!(config.bytes(Table::Globals)[7..10], [9, 30, 9]);
}

#[test]
fn a_web_driver_profile_is_corrected_on_the_way_in() {
    let mut keys = vec![0; 512];
    keys[49 * 4..][..4].copy_from_slice(&[2, 0xE1, 0, 0]);
    let mut travel = vec![0; 1024];
    travel[49 * 8..][..4].copy_from_slice(&[1, 0, 0x54, 0x01]);
    // Una macro de hec: índice, y en su sitio un clic.
    let mut macros = vec![0; 1024];
    macros[..2].copy_from_slice(&[0x90, 0x01]);
    macros[400..408].copy_from_slice(&[2, 0, 0, 0, 10, 0, 1, 0x90]);
    // hec guarda las listas de bytes con tipo como objetos.
    let object: Value = (0..).map(|at: usize| at.to_string()).zip(keys).collect();
    let file = json!({"allKeyPack": object, "RTlist": travel, "allMarcoPack": macros});
    let config = import(&file).unwrap();
    assert_eq!(config.action(Layer::Base, 49), Action::press(0xE1));
    assert_eq!(config.actuation(49).trip, 330, "lo que recorre ese switch");
    let step = MacroEvent {
        wait: 10,
        input: Input::Mouse(1),
        down: true,
    };
    assert_eq!(config.macros()[0], [step]);

    let unread = json!({"allMarcoPack": vec![Value::Null; 1024], "productId": 0xFEFE});
    assert!(import(&unread).unwrap().macros().iter().all(Vec::is_empty));
}

#[test]
fn a_backup_is_not_repeated_until_something_changes() {
    let folder = std::env::temp_dir().join(format!("ultra-he-test-{}", std::process::id()));
    let mut now = device::read(&mut Fake::new(Link::Cable).keyboard(), &mut |_| {}).unwrap();
    let count = || fs::read_dir(&folder).unwrap().count();
    storage::save_backup(&folder, &now, &[].into()).unwrap();
    storage::save_backup(&folder, &now, &[].into()).unwrap();
    assert_eq!(count(), 1);
    now.config.set_color(1, [1, 2, 3]);
    storage::save_backup(&folder, &now, &[].into()).unwrap();
    let newest = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .max()
        .unwrap();
    let restored = profile::parse(&storage::read(&newest).unwrap()).unwrap();
    assert_eq!(opened(&restored), now.config);
    fs::remove_dir_all(&folder).unwrap();
}
