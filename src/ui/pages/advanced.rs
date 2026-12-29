//! Teclas que dependen de otra, del recorrido o del tiempo.

use eframe::egui::{Atoms, Grid, RichText, ScrollArea, Slider, Ui, Vec2};

use crate::model::{
    Action, Dks, DksAction, FN_KEY, Key, Layer, Socd, Stage, hid_name, keys, modifier_bit,
};
use crate::ui::board::{self, Cap};
use crate::ui::editor::{Editor, Message, key_name};
use crate::ui::icons::Icon;
use crate::ui::{legend, theme, widgets};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Socd,
    Snap,
    Dks,
    ModTap,
    Toggle,
}

impl Kind {
    const ALL: [(Self, &'static str); 5] = [
        (Self::Socd, "SOCD"),
        (Self::Snap, "Rappy Snappy"),
        (Self::Dks, "DKS"),
        (Self::ModTap, "Mod-Tap"),
        (Self::Toggle, "Alternar"),
    ];

    const fn of(action: Action) -> Option<Self> {
        match action {
            Action::Socd { .. } => Some(Self::Socd),
            Action::Snap { .. } => Some(Self::Snap),
            Action::Dks(_) => Some(Self::Dks),
            Action::ModTap { .. } => Some(Self::ModTap),
            Action::Toggle(_) => Some(Self::Toggle),
            _ => None,
        }
    }

    const fn about(self) -> &'static str {
        match self {
            Self::Socd => "Dos teclas opuestas, como A y D: qué pasa si están pulsadas a la vez.",
            Self::Snap => {
                "De dos teclas pulsadas a la vez, vale la que está más hundida. A fondo, valen las dos."
            }
            Self::Dks => {
                "Hasta cuatro acciones en una tecla, según el punto del recorrido por el que pase."
            }
            Self::ModTap => "Un toque hace una cosa; mantenerla pulsada, otra.",
            Self::Toggle => "Un toque la deja pulsada y otro la suelta.",
        }
    }
}

#[derive(Default)]
pub struct AdvancedPage {
    kind: Kind,
}

fn own(editor: &Editor, key: &Key) -> Action {
    editor.session.config.action(Layer::Base, key.index)
}

impl AdvancedPage {
    pub fn show(&mut self, ui: &mut Ui, editor: &mut Editor) {
        widgets::hint(
            ui,
            "SOCD y Rappy Snappy necesitan dos teclas: clic en la primera y Ctrl + clic en la segunda.",
        );
        let mut selection = editor.selection.clone();
        board::show(ui, &mut selection, |key| cap(editor, key));
        if selection != editor.selection {
            editor.selection = selection;
            if let Some(kind) = editor
                .selected()
                .first()
                .and_then(|key| Kind::of(own(editor, key)))
            {
                self.kind = kind;
            }
        }
        ui.add_space(4.0);
        widgets::segmented(ui, &mut self.kind, Kind::ALL);
        widgets::hint(ui, self.kind.about());
        ScrollArea::vertical().show(ui, |ui| match self.kind {
            Kind::Socd | Kind::Snap => self.pair(ui, editor),
            Kind::Dks | Kind::ModTap | Kind::Toggle => self.one(ui, editor),
        });
    }

    fn pair(&self, ui: &mut Ui, editor: &mut Editor) {
        let Some([a, b]) = pair(editor) else {
            widgets::hint(ui, "Elige dos teclas en el dibujo.");
            return;
        };
        if [a, b].iter().any(|key| key.hid >= 0xA0) {
            widgets::hint(
                ui,
                "Los modificadores y la tecla Fn no pueden formar pareja.",
            );
            return;
        }
        let (first, second) = (key_name(a), key_name(b));
        let current = own(editor, a);
        let active = current != Action::Default && current == own(editor, b);
        let mut wanted = active.then_some(current);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{first} y {second}")).size(15.0));
            let options: Vec<(Option<Action>, String)> = if self.kind == Kind::Snap {
                let snap = Action::Snap { a: a.hid, b: b.hid };
                vec![(Some(snap), "Vale la más hundida".to_owned())]
            } else {
                Socd::ALL
                    .into_iter()
                    .map(|mode| {
                        let name = match mode {
                            Socd::Last => "Vale la última".to_owned(),
                            Socd::First => format!("Gana {first}"),
                            Socd::Second => format!("Gana {second}"),
                            Socd::Neutral => "Ninguna".to_owned(),
                        };
                        let action = Action::Socd {
                            mode,
                            a: a.hid,
                            b: b.hid,
                        };
                        (Some(action), name)
                    })
                    .collect()
            };
            if widgets::segmented(ui, &mut wanted, options)
                && let Some(action) = wanted
            {
                editor.session.pair([a, b], action);
            }
            if active && widgets::button(ui, Icon::Trash, "Quitar").clicked() {
                editor.session.assign(Layer::Base, a, Action::Default);
            }
        });
    }

    fn one(&self, ui: &mut Ui, editor: &mut Editor) {
        let Some(key) = editor.single() else {
            widgets::hint(ui, "Elige una tecla en el dibujo.");
            return;
        };
        if key.index == FN_KEY {
            widgets::hint(ui, "La tecla Fn no se puede cambiar.");
            return;
        }
        let current = own(editor, key);
        let active = Kind::of(current) == Some(self.kind);
        ui.horizontal(|ui| {
            ui.label(RichText::new(key_name(key)).size(15.0));
            if active {
                if widgets::button(ui, Icon::Trash, "Quitar").clicked() {
                    editor.session.assign(Layer::Base, key, Action::Default);
                }
            } else if widgets::button(ui, Icon::Plus, "Usar en esta tecla").clicked() {
                self.create(editor, key);
            }
        });
        match current {
            Action::Dks(slot) if active => dks(ui, editor, key, slot),
            Action::ModTap { hold, tap, centis } if active => {
                mod_tap(ui, editor, key, [hold, tap, centis]);
            }
            Action::Toggle(hid) if active => {
                widgets::card(ui, "Alternar", |ui| {
                    widgets::row(ui, "Tecla que se queda pulsada", |ui| {
                        if let Some(hid) = hid_picker(ui, hid) {
                            editor.session.assign(Layer::Base, key, Action::Toggle(hid));
                        }
                    });
                    widgets::hint(
                        ui,
                        "Si la mantienes más de un segundo, se comporta como una tecla normal.",
                    );
                });
            }
            _ => {}
        }
    }

    fn create(&self, editor: &mut Editor, key: &Key) {
        let action = match self.kind {
            Kind::Dks => {
                let Some(slot) = editor.session.config.free_dks_slot() else {
                    editor.message = Some(Message::Error(format!(
                        "Las {} ranuras DKS del teclado están ocupadas.",
                        Dks::SLOTS
                    )));
                    return;
                };
                let mut dks = Dks::blank();
                let Action::Key { mods, hid } = Action::press(key.hid) else {
                    return;
                };
                dks.actions[0] = DksAction { mods, hid };
                // Mantenida de principio a fin: hace lo de siempre hasta que se cambie algo.
                dks.set_stage(0, 0, Stage::Hold);
                dks.set_stage(0, 1, Stage::Hold);
                dks.set_stage(0, 2, Stage::Hold);
                editor.session.config.set_dks(slot, dks);
                Action::Dks(slot)
            }
            Kind::ModTap => Action::ModTap {
                hold: 0xE0,
                tap: key.hid,
                centis: 20,
            },
            Kind::Toggle => Action::Toggle(key.hid),
            Kind::Socd | Kind::Snap => return,
        };
        editor.session.assign(Layer::Base, key, action);
    }
}

fn cap(editor: &Editor, key: &Key) -> Cap {
    let action = own(editor, key);
    let kind = Kind::of(action);
    let note = match action {
        Action::Socd { .. } => "SOCD".to_owned(),
        Action::Snap { .. } => "Snappy".to_owned(),
        Action::Dks(_) => "DKS".to_owned(),
        Action::ModTap { hold, .. } => hid_name(hold).unwrap_or("Mod-Tap").to_owned(),
        Action::Toggle(_) => "Alternar".to_owned(),
        _ => String::new(),
    };
    Cap {
        legend: if kind.is_some() {
            legend::key(key.hid)
        } else {
            legend::action(editor.effective(Layer::Base, key))
        },
        color: if kind.is_some() {
            theme::TEXT
        } else {
            theme::MUTED
        },
        note,
        note_color: theme::ACCENT,
        marked: kind.is_some(),
        tip: match kind {
            Some(_) => format!("{}: {}", key_name(key), action.name()),
            None => key_name(key),
        },
        ..Cap::default()
    }
}

/// La pareja elegida: dos teclas, o una que ya la forma con otra.
fn pair(editor: &Editor) -> Option<[&'static Key; 2]> {
    if let [a, b] = *editor.selected().as_slice() {
        return Some([a, b]);
    }
    let key = editor.single()?;
    let action = own(editor, key);
    let (Action::Socd { a, b, .. } | Action::Snap { a, b }) = action else {
        return None;
    };
    let find = |hid| {
        keys()
            .iter()
            .find(|key| key.hid == hid && own(editor, key) == action)
    };
    Some([find(a)?, find(b)?])
}

/// Los grupos de teclas que se pueden pulsar desde una acción avanzada.
fn key_groups() -> Vec<(&'static str, Vec<Action>)> {
    let mut groups = crate::model::palette();
    groups.retain(|(_, actions)| {
        actions
            .iter()
            .all(|action| matches!(action, Action::Key { .. }))
    });
    groups
}

/// Elegir una tecla suelta por su código HID.
fn hid_picker(ui: &mut Ui, current: u8) -> Option<u8> {
    match widgets::action_picker(ui, Some(Action::press(current)), &key_groups(), false)? {
        Action::Key { mods, hid: 0 } => (0xE0..=0xE7).find(|hid| modifier_bit(*hid) == Some(mods)),
        Action::Key { hid, .. } => Some(hid),
        _ => None,
    }
}

fn mod_tap(ui: &mut Ui, editor: &mut Editor, key: &Key, [mut hold, mut tap, mut centis]: [u8; 3]) {
    let before = [hold, tap, centis];
    widgets::card(ui, "Mod-Tap", |ui| {
        widgets::row(ui, "Al tocarla", |ui| {
            if let Some(hid) = hid_picker(ui, tap) {
                tap = hid;
            }
        });
        widgets::row(ui, "Al mantenerla", |ui| {
            if let Some(hid) = hid_picker(ui, hold) {
                hold = hid;
            }
        });
        widgets::row(ui, "Cuenta como mantenida a partir de", |ui| {
            let mut time = u16::from(centis) * 10;
            let limit = u16::from(Action::MAX_HOLD_CENTIS) * 10;
            if ui
                .add(
                    Slider::new(&mut time, 50..=limit)
                        .step_by(10.0)
                        .suffix(" ms"),
                )
                .changed()
            {
                centis = (time / 10) as u8;
            }
        });
    });
    if [hold, tap, centis] != before {
        editor
            .session
            .assign(Layer::Base, key, Action::ModTap { hold, tap, centis });
    }
}

fn dks(ui: &mut Ui, editor: &mut Editor, key: &Key, slot: u8) {
    let before = editor.session.config.dks(slot);
    let mut dks = before;
    let travel = (editor.session.switch(key.index).travel() / 10) as u8;
    let groups = key_groups();
    widgets::card(ui, "Acciones por recorrido", |ui| {
        Grid::new("dks")
            .num_columns(6)
            .spacing(Vec2::new(12.0, 6.0))
            .show(ui, |ui| {
                ui.label("");
                let [down, bottom, up, release] = dks.points;
                // Primero se pasa por «al bajar» y luego por el fondo; de vuelta, al revés.
                let limits = [
                    2..=bottom.max(2),
                    down.min(travel)..=travel,
                    release.min(travel)..=travel,
                    2..=up.max(2),
                ];
                let points = dks.points.iter_mut().zip(limits);
                for ((point, limit), name) in points.zip(Dks::POINT_NAMES) {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.spacing_mut().slider_width = 76.0;
                        ui.label(RichText::new(name).color(theme::MUTED));
                        let mut depth = u16::from(*point) * 10;
                        let limit = u16::from(*limit.start()) * 10..=u16::from(*limit.end()) * 10;
                        if widgets::millimeters(ui, &mut depth, limit, 10) {
                            *point = (depth / 10) as u8;
                        }
                    });
                }
                ui.end_row();
                for action in 0..4 {
                    dks_action(ui, &mut dks, action, &groups);
                    ui.end_row();
                }
            });
        widgets::hint(
            ui,
            "«Toque» pulsa y suelta en ese punto. «Mantener» la deja pulsada hasta el punto siguiente.",
        );
    });
    if dks != before {
        editor.session.config.set_dks(slot, dks);
    }
}

/// Una fila: la tecla y lo que hace al pasar por cada punto.
fn dks_action(ui: &mut Ui, dks: &mut Dks, action: usize, groups: &[(&str, Vec<Action>)]) {
    let DksAction { mods, hid } = dks.actions[action];
    let set = mods != 0 || hid != 0;
    let current = set.then_some(Action::Key { mods, hid });
    ui.push_id(action, |ui| {
        if let Some(Action::Key { mods, hid }) = widgets::action_picker(ui, current, groups, true) {
            dks.actions[action] = DksAction { mods, hid };
        }
    });
    for point in 0..4 {
        let stage = dks.stage(action, point);
        let name = match stage {
            Stage::Nothing => "—",
            Stage::Tap => "Toque",
            Stage::Hold => "Mantener",
        };
        ui.add_enabled_ui(set, |ui| {
            if widgets::choice(ui, stage != Stage::Nothing, Atoms::new(name)).clicked() {
                dks.set_stage(action, point, stage.next());
            }
        });
    }
    if set && widgets::icon_button(ui, Icon::X, "Quitar la acción").clicked() {
        dks.actions[action] = DksAction::default();
        for point in 0..4 {
            dks.set_stage(action, point, Stage::Nothing);
        }
    }
}
