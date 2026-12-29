//! Cuánto hay que hundir cada tecla y qué switch lleva.

use eframe::egui::{ComboBox, RichText, ScrollArea, Ui};

use crate::model::{Actuation, FACTORY_TRIP, Key, MIN_TRIP, Switch, factory_switch, keys};
use crate::ui::board::{self, Cap};
use crate::ui::editor::{Editor, key_name};
use crate::ui::icons::Icon;
use crate::ui::{legend, theme, widgets};

/// La sensibilidad con la que se enciende Rapid Trigger.
const RAPID: u16 = 30;

fn millimeters(value: u16) -> String {
    format!("{:.2}", f32::from(value) / 100.0)
}

pub fn show(ui: &mut Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        if ui.button("Todas").clicked() {
            editor.selection = keys().iter().map(|key| key.index).collect();
        }
        if let Some(key) = editor.selected().first()
            && ui.button("Las del mismo switch").clicked()
        {
            let switch = editor.session.switch(key.index);
            editor.selection = keys()
                .iter()
                .map(|key| key.index)
                .filter(|key| editor.session.switch(*key) == switch)
                .collect();
        }
        widgets::hint(
            ui,
            "Ctrl + clic o arrastrar para varias. En verde, las que llevan Rapid Trigger.",
        );
    });
    let mut selection = editor.selection.clone();
    board::show(ui, &mut selection, |key| cap(editor, key));
    editor.selection = selection;
    ui.add_space(4.0);
    ScrollArea::vertical().show(ui, |ui| {
        if editor.selection.is_empty() {
            widgets::hint(ui, "Elige las teclas que quieres ajustar.");
        } else {
            panel(ui, editor);
        }
    });
}

fn cap(editor: &Editor, key: &Key) -> Cap {
    let actuation = editor.session.config.actuation(key.index);
    let switch = editor.session.switch(key.index);
    let trip = millimeters(actuation.effective_trip());
    Cap {
        legend: legend::key(key.hid),
        note: trip.clone(),
        note_color: if actuation.rapid() {
            theme::ACCENT
        } else {
            theme::MUTED
        },
        marked: actuation
            != Actuation {
                axis: 0,
                flags: 0,
                trip: 0,
                press: 0,
                release: 0,
            },
        tip: format!(
            "{}: {trip} mm{}, {}",
            key_name(key),
            if actuation.rapid() {
                " con Rapid Trigger"
            } else {
                ""
            },
            switch.name()
        ),
        ..Cap::default()
    }
}

/// Cambia un dato de todas las teclas elegidas y deja los demás como estaban.
fn change(editor: &mut Editor, set: impl Fn(&mut Actuation)) {
    for key in editor.selected() {
        let mut actuation = editor.session.config.actuation(key.index);
        set(&mut actuation);
        let travel = editor.session.switch(key.index).travel();
        editor
            .session
            .config
            .set_actuation(key.index, actuation.clamped(travel));
    }
}

fn panel(ui: &mut Ui, editor: &mut Editor) {
    let keys = editor.selected();
    let Some(first) = keys.first() else { return };
    let shown = editor.session.config.actuation(first.index);
    let mixed = keys
        .iter()
        .any(|key| editor.session.config.actuation(key.index) != shown);
    // Lo que admiten todas las elegidas.
    let travel = keys
        .iter()
        .map(|key| editor.session.switch(key.index).travel())
        .min()
        .unwrap_or(FACTORY_TRIP);

    ui.horizontal(|ui| {
        ui.label(RichText::new(editor.selection_name()).size(15.0));
        if mixed {
            widgets::hint(
                ui,
                format!(
                    "No son iguales: se ven los valores de {}. Lo que muevas se aplica a todas.",
                    key_name(first)
                ),
            );
        }
    });
    ui.columns(3, |columns| {
        widgets::card(&mut columns[0], "Actuación", |ui| {
            trip(ui, editor, shown, travel);
        });
        widgets::card(&mut columns[1], "Rapid Trigger", |ui| {
            rapid(ui, editor, shown, travel);
        });
        widgets::card(&mut columns[2], "Switch", |ui| switch(ui, editor, first));
    });
}

fn trip(ui: &mut Ui, editor: &mut Editor, shown: Actuation, travel: u16) {
    let mut trip = shown.effective_trip();
    // El firmware compara en décimas.
    if widgets::millimeters(ui, &mut trip, MIN_TRIP..=travel, 10) {
        change(editor, |actuation| actuation.trip = trip);
    }
    widgets::hint(ui, "Cuánto hay que hundir la tecla para que escriba.");
    if shown.trip != 0
        && widgets::button(ui, Icon::ArrowClockwise, "De fábrica (1.50 mm)").clicked()
    {
        change(editor, |actuation| actuation.trip = 0);
    }
}

fn rapid(ui: &mut Ui, editor: &mut Editor, shown: Actuation, travel: u16) {
    let mut on = shown.rapid();
    if widgets::toggle(ui, &mut on, "Activado") {
        change(editor, |actuation| {
            let level = if on { RAPID } else { 0 };
            (actuation.press, actuation.release) = (level, level);
            if !on {
                actuation.set_full_travel(false);
            }
        });
    }
    if !on {
        widgets::hint(
            ui,
            "La tecla se suelta y se vuelve a pulsar en cuanto cambia de dirección, sin pasar por el punto de actuación.",
        );
        return;
    }
    let (mut press, mut release) = (shown.press.max(1), shown.release.max(1));
    ui.label("Al pulsar");
    if widgets::millimeters(ui, &mut press, 1..=travel, 1) {
        change(editor, |actuation| actuation.press = press);
    }
    ui.label("Al soltar");
    if widgets::millimeters(ui, &mut release, 1..=travel, 1) {
        change(editor, |actuation| actuation.release = release);
    }
    if press < 10 || release < 10 {
        widgets::hint(
            ui,
            "En reposo, el teclado cuenta 0.10 mm como mínimo; con varias teclas hundidas, 0.06.",
        );
    }
    let mut full = shown.full_travel();
    if widgets::toggle(ui, &mut full, "En todo el recorrido") {
        change(editor, |actuation| actuation.set_full_travel(full));
    }
}

fn switch(ui: &mut Ui, editor: &mut Editor, first: &Key) {
    let current = editor.session.switch(first.index);
    let mut chosen = current;
    ComboBox::from_id_salt("switch")
        .width(ui.available_width() - 8.0)
        .selected_text(current.name())
        .show_ui(ui, |ui| {
            for switch in Switch::ALL {
                ui.selectable_value(&mut chosen, switch, switch.name());
            }
        });
    if chosen != current {
        for key in editor.selected() {
            editor.session.set_switch(key.index, chosen);
        }
    }
    let travel = format!("Recorrido: {} mm.", millimeters(chosen.travel()));
    let model = editor
        .session
        .saved()
        .filter(|_| chosen == Switch::Factory)
        .map(|saved| factory_switch(saved.identity.switch_model).name());
    widgets::hint(
        ui,
        match model {
            Some(model) => format!("Este teclado trae {model}. {travel}"),
            None => travel,
        },
    );
    let written = editor.session.saved().is_some_and(|saved| {
        editor.selected().iter().all(|key| {
            saved.config.actuation(key.index).axis
                == editor.session.config.actuation(key.index).axis
        })
    });
    if !written {
        widgets::warning(
            ui,
            "Al escribir un switch distinto, esas teclas pierden su calibración. Calíbralas después en Sistema.",
        );
    }
}
