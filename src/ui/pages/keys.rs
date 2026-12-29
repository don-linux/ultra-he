//! Qué hace cada tecla, sola o con Fn.

use eframe::egui::{DragValue, RichText, ScrollArea, Ui};

use crate::model::{Action, FN_KEY, Key, Layer, Repeat, modifier_bit};
use crate::ui::board::{self, Cap};
use crate::ui::editor::{Editor, key_name};
use crate::ui::icons::Icon;
use crate::ui::{legend, theme, widgets};

const MACROS: &str = "Macros";

pub struct KeysPage {
    layer: Layer,
    group: &'static str,
    /// Los modificadores que se añaden a la próxima tecla que se elija.
    mods: u8,
}

impl Default for KeysPage {
    fn default() -> Self {
        Self {
            layer: Layer::Base,
            group: "Básicas",
            mods: 0,
        }
    }
}

impl KeysPage {
    pub fn show(&mut self, ui: &mut Ui, editor: &mut Editor) {
        self.capture(editor);
        ui.horizontal(|ui| {
            widgets::segmented(
                ui,
                &mut self.layer,
                [(Layer::Base, "Normal"), (Layer::Fn, "Con Fn")],
            );
            widgets::hint(
                ui,
                "Clic en una tecla. Ctrl + clic o arrastrar para varias.",
            );
        });
        let before = editor.selection.clone();
        let mut selection = before.clone();
        board::show(ui, &mut selection, |key| self.cap(editor, key));
        if selection != before {
            editor.selection = selection;
            editor.listener.stop();
            self.mods = match self.current(editor) {
                Some(Action::Key { mods, hid: 1.. }) => mods,
                _ => 0,
            };
        }
        ui.add_space(4.0);
        ScrollArea::vertical().show(ui, |ui| self.panel(ui, editor));
    }

    fn cap(&self, editor: &Editor, key: &Key) -> Cap {
        let own = editor.session.config.action(self.layer, key.index);
        let action = editor.effective(self.layer, key);
        let marked = own != Action::Default;
        let name = key_name(key);
        let does = if action == Action::Default {
            "nada".to_owned()
        } else {
            action.name()
        };
        Cap {
            legend: legend::action(action),
            color: if marked || self.layer == Layer::Base {
                theme::TEXT
            } else {
                theme::MUTED
            },
            corner: if marked || self.layer == Layer::Fn {
                corner(key)
            } else {
                String::new()
            },
            marked,
            tip: match self.layer {
                Layer::Base => format!("{name}: {does}"),
                Layer::Fn => format!("Fn + {name}: {does}"),
            },
            ..Cap::default()
        }
    }

    /// Lo que hacen las teclas elegidas, si todas hacen lo mismo.
    fn current(&self, editor: &Editor) -> Option<Action> {
        let mut actions = editor
            .selected()
            .into_iter()
            .map(|key| editor.effective(self.layer, key));
        let first = actions.next()?;
        actions.all(|action| action == first).then_some(first)
    }

    fn assign(&self, editor: &mut Editor, action: Action) {
        for key in editor.selected() {
            editor.session.assign(self.layer, key, action);
        }
    }

    /// Asigna la tecla que se pulse, con los modificadores que estén pulsados.
    fn capture(&self, editor: &mut Editor) {
        if !editor.listener.active() {
            return;
        }
        let mut held = 0;
        for stroke in editor.listener.pressed_so_far() {
            let action = match (modifier_bit(stroke.hid), stroke.down) {
                (Some(bit), true) => {
                    held |= bit;
                    continue;
                }
                // Un modificador que se suelta sin haber pulsado otra tecla va solo.
                (Some(_), false) => Action::press(stroke.hid),
                (None, true) => Action::Key {
                    mods: held,
                    hid: stroke.hid,
                },
                (None, false) => continue,
            };
            self.assign(editor, action);
            editor.listener.stop();
            return;
        }
    }

    fn panel(&mut self, ui: &mut Ui, editor: &mut Editor) {
        if editor.selection.is_empty() {
            widgets::hint(ui, "Elige una tecla para cambiar lo que hace.");
            return;
        }
        let current = self.current(editor);
        let locked = editor.selection.iter().all(|key| *key == FN_KEY);
        let changed = editor
            .selection
            .iter()
            .any(|key| editor.session.config.action(self.layer, *key) != Action::Default);

        ui.horizontal(|ui| {
            ui.label(RichText::new(editor.selection_name()).size(15.0));
            ui.add(Icon::ArrowRight.image(ui.ctx(), theme::MUTED));
            match current {
                Some(Action::Default) => ui.label(RichText::new("Nada").color(theme::MUTED)),
                Some(action) => {
                    for icon in legend::icons(action) {
                        ui.add(icon.image(ui.ctx(), theme::ACCENT));
                    }
                    ui.label(RichText::new(action.name()).color(theme::ACCENT))
                }
                None => ui.label(RichText::new("Varias acciones").color(theme::MUTED)),
            };
            if changed && widgets::button(ui, Icon::ArrowClockwise, "De fábrica").clicked() {
                self.assign(editor, Action::Default);
            }
            if locked {
                return;
            }
            if editor.listener.active() {
                if widgets::button(ui, Icon::X, "Pulsa la tecla…").clicked() {
                    editor.listener.stop();
                }
            } else if widgets::button(ui, Icon::Keyboard, "Pulsar una tecla").clicked() {
                editor.listener.start();
            }
        });
        if locked {
            widgets::hint(
                ui,
                "La tecla Fn no se puede cambiar: el teclado se quedaría sin sus funciones.",
            );
            return;
        }

        let mut groups = crate::model::palette();
        if self.layer == Layer::Base {
            groups.push((MACROS, macros(editor)));
        } else if self.group == MACROS {
            self.group = groups[0].0;
        }
        let names: Vec<_> = groups.iter().map(|(name, _)| (*name, *name)).collect();
        widgets::segmented(ui, &mut self.group, names);

        if self.group == MACROS {
            self.macro_mode(ui, editor, current);
        } else if groups
            .iter()
            .any(|(name, actions)| *name == self.group && combinable(actions))
            && widgets::modifiers(ui, &mut self.mods)
            && let Some(Action::Key { hid: hid @ 1.., .. }) = current
        {
            let mods = self.mods;
            self.assign(editor, Action::Key { mods, hid });
        }
        // En la lista está la tecla sin sus modificadores.
        let marked = match current {
            Some(Action::Key { hid: hid @ 1.., .. }) => Some(Action::Key { mods: 0, hid }),
            Some(Action::Macro { slot, .. }) => Some(Action::Macro {
                slot,
                repeat: Repeat::Once,
            }),
            other => other,
        };
        for (name, actions) in &groups {
            if *name != self.group {
                continue;
            }
            if let Some(action) = widgets::chips(ui, actions, marked) {
                self.assign(
                    editor,
                    match action {
                        Action::Key { mods: 0, hid } => Action::Key {
                            mods: self.mods,
                            hid,
                        },
                        other => other,
                    },
                );
            }
        }
    }

    fn macro_mode(&self, ui: &mut Ui, editor: &mut Editor, current: Option<Action>) {
        let Some(Action::Macro { slot, mut repeat }) = current else {
            widgets::hint(
                ui,
                if macros(editor).is_empty() {
                    "Todavía no hay macros. Crea una en la página Macros."
                } else {
                    "Elige la macro que lanza esta tecla."
                },
            );
            return;
        };
        let times = match repeat {
            Repeat::Times(times) => times,
            Repeat::Once | Repeat::UntilPressed => 2,
        };
        ui.horizontal(|ui| {
            let mut changed = widgets::segmented(
                ui,
                &mut repeat,
                [
                    (Repeat::Once, "Una vez"),
                    (Repeat::Times(times), "Repetir"),
                    (Repeat::UntilPressed, "Hasta volver a pulsar"),
                ],
            );
            if let Repeat::Times(times) = &mut repeat {
                changed |= ui
                    .add(DragValue::new(times).range(1..=255).suffix(" veces"))
                    .changed();
            }
            if changed {
                self.assign(editor, Action::Macro { slot, repeat });
            }
        });
    }
}

/// Las teclas sueltas aceptan modificadores; el resto de las acciones, no.
fn combinable(actions: &[Action]) -> bool {
    actions
        .iter()
        .all(|action| matches!(action, Action::Key { hid: 1.., .. }))
}

/// Las macros que tienen algún paso.
fn macros(editor: &Editor) -> Vec<Action> {
    (0..)
        .zip(editor.session.config.macros())
        .filter(|(_, events)| !events.is_empty())
        .map(|(slot, _)| Action::Macro {
            slot,
            repeat: Repeat::Once,
        })
        .collect()
}

/// Lo que cabe en la esquina de una tecla para saber cuál es.
fn corner(key: &Key) -> String {
    match key.hid {
        0x2A => "Retr".to_owned(),
        0x2C => String::new(),
        0x39 => "Bloq".to_owned(),
        _ => {
            let name = key_name(key);
            name.split(' ').next().unwrap_or_default().to_owned()
        }
    }
}
