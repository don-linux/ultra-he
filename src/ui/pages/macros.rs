//! Grabar y retocar macros.

use eframe::egui::{
    Align, Button, DragValue, Label, Layout, ProgressBar, RichText, ScrollArea, Ui, Vec2,
};

use crate::model::{
    Action, Input, Layer, MACRO_BYTES, Macro, MacroEvent, MouseButton, keys, macro_bytes,
};
use crate::ui::editor::{Editor, key_name};
use crate::ui::icons::Icon;
use crate::ui::listener::Stroke;
use crate::ui::{theme, widgets};

/// Pausa de un paso que se añade a mano.
const PAUSE: u16 = 20;
/// Pausa más corta que se graba: menos, y algunos programas pierden pulsaciones.
const MIN_PAUSE: u16 = 1;
const ROW: f32 = 34.0;

pub struct MacrosPage {
    slot: usize,
    /// La última pulsación grabada; la siguiente cuenta su pausa desde aquí.
    last: Option<Stroke>,
    even: u16,
}

impl Default for MacrosPage {
    fn default() -> Self {
        Self {
            slot: 0,
            last: None,
            even: PAUSE,
        }
    }
}

enum Edit {
    Remove(usize),
    Swap(usize, usize),
}

impl MacrosPage {
    pub fn show(&mut self, ui: &mut Ui, editor: &mut Editor) {
        let mut macros = editor.session.config.macros();
        let before = macros.clone();
        self.record(editor, &mut macros[self.slot]);

        let height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                Vec2::new(190.0, height),
                Layout::top_down(Align::Min),
                |ui| self.list(ui, editor, &macros),
            );
            ui.vertical(|ui| self.editor(ui, editor, &mut macros));
        });

        if macros != before
            && let Err(error) = editor.session.config.set_macros(&macros)
        {
            editor.listener.stop();
            editor.fail(&error);
        }
    }

    /// Añade a la macro lo que se ha tecleado desde el último cuadro.
    fn record(&mut self, editor: &mut Editor, events: &mut Macro) {
        for stroke in editor.listener.take() {
            let wait = self.last.map_or(0, |last| {
                let pause = stroke.at.duration_since(last.at).as_millis();
                u16::try_from(pause).unwrap_or(u16::MAX).max(MIN_PAUSE)
            });
            events.push(MacroEvent {
                wait,
                input: Input::Key(stroke.hid),
                down: stroke.down,
            });
            self.last = Some(stroke);
        }
    }

    fn list(&mut self, ui: &mut Ui, editor: &mut Editor, macros: &[Macro]) {
        let free = macros.iter().position(Vec::is_empty);
        ui.add_enabled_ui(free.is_some(), |ui| {
            if widgets::button(ui, Icon::Plus, "Nueva macro").clicked()
                && let Some(slot) = free
            {
                editor.listener.stop();
                self.slot = slot;
            }
        });
        let used = macro_bytes(macros);
        ui.add(ProgressBar::new(used as f32 / MACRO_BYTES as f32).desired_height(6.0));
        widgets::hint(ui, format!("{used} de {MACRO_BYTES} bytes ocupados"));
        ScrollArea::vertical().id_salt("macros").show(ui, |ui| {
            for (slot, events) in macros.iter().enumerate() {
                if events.is_empty() && slot != self.slot {
                    continue;
                }
                let steps = match events.len() {
                    0 => "vacía".to_owned(),
                    1 => "1 paso".to_owned(),
                    count => format!("{count} pasos"),
                };
                let name = format!("Macro {} · {steps}", slot + 1);
                let selected = slot == self.slot;
                if ui
                    .add_sized(
                        [ui.available_width(), 30.0],
                        Button::selectable(selected, name),
                    )
                    .clicked()
                    && !selected
                {
                    editor.listener.stop();
                    self.slot = slot;
                }
            }
        });
    }

    fn editor(&mut self, ui: &mut Ui, editor: &mut Editor, macros: &mut [Macro]) {
        let recording = editor.listener.active();
        let events = &mut macros[self.slot];
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Macro {}", self.slot + 1)).size(15.0));
            if recording {
                if widgets::primary(ui, true, Icon::Stop, "Parar").clicked() {
                    editor.listener.stop();
                }
            } else if widgets::button(ui, Icon::Record, "Grabar").clicked() {
                self.last = None;
                editor.listener.start();
            }
            ui.add_enabled_ui(!recording, |ui| {
                if widgets::button(ui, Icon::Plus, "Paso").clicked() {
                    events.push(MacroEvent {
                        wait: PAUSE,
                        input: Input::Key(0x04),
                        // Lo que sigue a pulsar una tecla es soltarla.
                        down: !events
                            .last()
                            .is_some_and(|last| last.down && last.input == Input::Key(0x04)),
                    });
                }
                if !events.is_empty() && widgets::button(ui, Icon::Trash, "Vaciar").clicked() {
                    events.clear();
                }
            });
        });
        if recording {
            widgets::hint(
                ui,
                "Escribe: todo lo que pulses se añade al final. Para con el ratón.",
            );
        }
        summary(ui, editor, self.slot, events);
        if events.is_empty() {
            return;
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new("Todas las pausas a").color(theme::MUTED));
            ui.add(
                DragValue::new(&mut self.even)
                    .range(MIN_PAUSE..=u16::MAX)
                    .suffix(" ms"),
            );
            if ui.button("Aplicar").clicked() {
                for event in events.iter_mut() {
                    event.wait = self.even;
                }
            }
        });
        let mut edit = None;
        let count = events.len();
        ScrollArea::vertical()
            .id_salt("steps")
            .auto_shrink([false, false])
            .stick_to_bottom(recording)
            .show_rows(ui, ROW - ui.spacing().item_spacing.y, count, |ui, rows| {
                for row in rows {
                    ui.push_id(row, |ui| step(ui, row, count, &mut events[row], &mut edit));
                }
            });
        match edit {
            Some(Edit::Remove(at)) => {
                events.remove(at);
            }
            Some(Edit::Swap(a, b)) => events.swap(a, b),
            None => {}
        }
    }
}

/// Qué teclas la lanzan, cuánto dura y si deja algo pulsado.
fn summary(ui: &mut Ui, editor: &Editor, slot: usize, events: &[MacroEvent]) {
    let users: Vec<String> = keys()
        .iter()
        .filter(|key| {
            matches!(
                editor.session.config.action(Layer::Base, key.index),
                Action::Macro { slot: used, .. } if usize::from(used) == slot
            )
        })
        .map(key_name)
        .collect();
    let total: u32 = events.iter().map(|event| u32::from(event.wait)).sum();
    let mut text = format!("Dura {:.2} s. ", f64::from(total) / 1000.0);
    if users.is_empty() {
        text.push_str("Ninguna tecla la usa: asígnala en la página Teclas, grupo Macros.");
    } else {
        text.push_str("La lanza: ");
        text.push_str(&users.join(", "));
        text.push('.');
    }
    widgets::hint(ui, text);
    let mut held: Vec<Input> = Vec::new();
    for event in events {
        if matches!(event.input, Input::Wheel(_)) {
            continue;
        }
        held.retain(|input| *input != event.input);
        if event.down {
            held.push(event.input);
        }
    }
    if !held.is_empty() && !editor.listener.active() {
        let names: Vec<String> = held
            .iter()
            .map(|input| action_of(*input).map_or_else(|| "?".to_owned(), Action::name))
            .collect();
        widgets::warning(
            ui,
            format!("Al terminar deja pulsado: {}.", names.join(", ")),
        );
    }
}

fn step(ui: &mut Ui, row: usize, count: usize, event: &mut MacroEvent, edit: &mut Option<Edit>) {
    ui.horizontal(|ui| {
        ui.add_sized(
            [28.0, 24.0],
            Label::new(
                RichText::new((row + 1).to_string())
                    .size(12.5)
                    .color(theme::MUTED),
            ),
        );
        ui.add_sized(
            [84.0, 26.0],
            DragValue::new(&mut event.wait)
                .range(0..=u16::MAX)
                .suffix(" ms"),
        )
        .on_hover_text("Pausa antes de este paso");
        if !matches!(event.input, Input::Wheel(_)) {
            widgets::segmented(ui, &mut event.down, [(true, "Pulsar"), (false, "Soltar")]);
        }
        let current = action_of(event.input);
        if let Some(input) =
            widgets::action_picker(ui, current, &inputs(), false).and_then(input_of)
        {
            event.input = input;
            // La rueda no se suelta.
            event.down |= matches!(input, Input::Wheel(_));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, Icon::Trash, "Quitar el paso").clicked() {
                *edit = Some(Edit::Remove(row));
            }
            ui.add_enabled_ui(row + 1 < count, |ui| {
                if widgets::icon_button(ui, Icon::ArrowDown, "Bajar").clicked() {
                    *edit = Some(Edit::Swap(row, row + 1));
                }
            });
            ui.add_enabled_ui(row > 0, |ui| {
                if widgets::icon_button(ui, Icon::ArrowUp, "Subir").clicked() {
                    *edit = Some(Edit::Swap(row - 1, row));
                }
            });
        });
    });
}

/// Lo que puede pulsar un paso, como acciones para elegirlas de la misma lista.
fn inputs() -> Vec<(&'static str, Vec<Action>)> {
    let mut groups = crate::model::palette();
    groups.retain(|(_, actions)| actions.iter().all(|action| input_of(*action).is_some()));
    groups
}

fn action_of(input: Input) -> Option<Action> {
    match input {
        Input::Key(hid) => Some(Action::press(hid)),
        Input::Mouse(mask) => MouseButton::from_mask(mask).map(Action::Click),
        Input::Wheel(steps) => Some(Action::Wheel(steps.signum())),
        Input::Other(..) => None,
    }
}

fn input_of(action: Action) -> Option<Input> {
    match action {
        // Una macro pulsa un modificador como cualquier otra tecla, por su código.
        Action::Key { mods, hid: 0 } if mods.is_power_of_two() => {
            Some(Input::Key(0xE0 + mods.trailing_zeros() as u8))
        }
        Action::Key { mods: 0, hid } => Some(Input::Key(hid)),
        Action::Click(button) => Some(Input::Mouse(button as u8)),
        Action::Wheel(steps) => Some(Input::Wheel(steps)),
        _ => None,
    }
}
