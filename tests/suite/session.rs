use ultra_he::device::{self, Link, Snapshot};
use ultra_he::model::{
    Action, FN_KEY, Input, Key, Layer, MacroEvent, Socd, Switch, Table, factory_action, keys,
};
use ultra_he::profile;
use ultra_he::session::Session;

use crate::fake::Fake;

fn snapshot(fake: &mut Fake) -> Snapshot {
    device::read(&mut fake.keyboard(), &mut |_| {}).unwrap()
}

#[test]
fn a_file_opened_first_is_written_whole_over_any_keyboard() {
    let mut fake = Fake::new(Link::Cable);
    let blank = snapshot(&mut fake);
    let mut session = Session::default();
    assert!(session.edits().is_empty());
    let text = profile::to_json(&blank.config, &[49].into(), "1.55").unwrap();
    session.open(profile::parse(&text).unwrap()).unwrap();

    // Este teclado tiene algo donde el archivo tiene ceros. También hay que devolverlo.
    let mut other = blank.clone();
    other.config.set_action(Layer::Base, 49, Action::press(9));
    session.loaded(other, true).unwrap();
    assert_eq!(session.edits().count(), [(Table::Keys, 1)]);
    assert_eq!(session.config.action(Layer::Base, 49), Action::Default);
    assert!(session.jade_ultra.contains(&49));
    session.discard();
    assert!(session.edits().is_empty());
}

#[test]
fn reading_again_keeps_or_drops_the_pending_changes() {
    let mut fake = Fake::new(Link::Cable);
    for keep in [true, false] {
        let mut session = Session::default();
        session.loaded(snapshot(&mut fake), false).unwrap();
        session.config.set_color(49, [1, 2, 3]);
        session.loaded(snapshot(&mut fake), keep).unwrap();
        assert_eq!(session.edits().is_empty(), !keep);
    }
}

#[test]
fn adding_a_macro_after_opening_a_backup_keeps_the_others() {
    let step = |hid| {
        vec![MacroEvent {
            wait: 0,
            input: Input::Key(hid),
            down: true,
        }]
    };
    let mut config = snapshot(&mut Fake::new(Link::Cable)).config;
    config.set_macros(&[step(4), step(5)]).unwrap();
    let backup = profile::to_json(&config, &[].into(), "1.55").unwrap();
    let mut session = Session::default();
    session.open(profile::parse(&backup).unwrap()).unwrap();
    let mut macros = session.config.macros();
    macros[2] = step(6);
    session.config.set_macros(&macros).unwrap();
    assert_eq!(session.config.macros()[..3], [step(4), step(5), step(6)]);
}

#[test]
fn a_shorter_switch_lowers_what_no_longer_fits() {
    let mut session = Session::default();
    let mut actuation = session.config.actuation(49);
    (actuation.trip, actuation.press) = (340, 335);
    session.config.set_actuation(49, actuation);
    session.set_switch(49, Switch::JadeUltra);
    assert_eq!(session.switch(49), Switch::JadeUltra);
    let lowered = session.config.actuation(49);
    assert_eq!((lowered.axis, lowered.trip, lowered.press), (2, 320, 320));
    session.set_switch(49, Switch::Axis(2));
    assert_eq!(session.switch(49), Switch::Axis(2));
}

#[test]
fn modifiers_saved_by_the_web_driver_are_repaired() {
    let mut session = Session::default();
    session
        .config
        .set_action(Layer::Base, 48, Action::Unknown([2, 0xE1, 0, 0]));
    session
        .config
        .set_action(Layer::Base, 49, Action::press(0xE1));
    assert_eq!(session.repair(), 1);
    assert_eq!(session.config.action(Layer::Base, 48), Action::press(0xE1));
    assert_eq!(session.repair(), 0);
}

#[test]
fn a_pair_is_always_whole() {
    let key = |index| keys().iter().find(|key| key.index == index).unwrap();
    let [a, s, d, function] = [49, 50, 51, FN_KEY].map(key);
    let pair = |first: &Key, second: &Key| Action::Socd {
        mode: Socd::Last,
        a: first.hid,
        b: second.hid,
    };
    let mut session = Session::default();
    session.pair([a, d], pair(a, d));
    assert_eq!(session.config.action(Layer::Base, a.index), pair(a, d));
    assert_eq!(session.config.action(Layer::Base, d.index), pair(a, d));

    // Al cambiar una de las dos, la otra vuelve a ser una tecla normal.
    session.pair([a, s], pair(a, s));
    assert_eq!(session.config.action(Layer::Base, d.index), Action::Default);
    session.assign(Layer::Base, s, Action::press(9));
    assert_eq!(session.config.action(Layer::Base, a.index), Action::Default);

    // La tecla Fn no se puede cambiar, así que tampoco puede formar pareja.
    session.pair([a, function], pair(a, function));
    for key in [a, function] {
        assert_eq!(
            session.config.action(Layer::Base, key.index),
            Action::Default
        );
    }
}

#[test]
fn what_a_key_already_does_is_not_a_change() {
    let mut session = Session::default();
    for layer in [Layer::Base, Layer::Fn] {
        for key in keys() {
            session.assign(layer, key, factory_action(layer, key));
        }
    }
    assert!(session.edits().is_empty());
}
