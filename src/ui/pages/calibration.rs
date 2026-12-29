//! El asistente de calibración. Mientras está abierto, el teclado no escribe.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{RichText, Ui};

use crate::device::Travel;
use crate::model::keys;
use crate::ui::board::{self, Cap};
use crate::ui::editor::key_name;
use crate::ui::icons::Icon;
use crate::ui::{legend, theme, widgets};

#[derive(Default)]
pub struct CalibrationPage {
    /// Lo más hondo que ha llegado cada tecla, y si ya está hecha.
    seen: BTreeMap<u8, (u16, bool)>,
    ending: bool,
}

impl CalibrationPage {
    pub fn report(&mut self, travel: Travel) {
        let (depth, done) = self.seen.entry(travel.key).or_default();
        *depth = travel.depth.max(*depth);
        *done |= travel.done;
    }

    /// Devuelve si se pidió terminar.
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        ui.label(RichText::new("Calibración").heading());
        ui.label("Hunde cada tecla hasta el fondo y suéltala, una por una. Las que se completan se ponen verdes.");
        widgets::hint(
            ui,
            "Mientras tanto el teclado no escribe: usa el ratón. Las teclas que no pulses conservan su calibración.",
        );
        board::show(ui, &mut BTreeSet::new(), |key| {
            let (depth, done) = self.seen.get(&key.index).copied().unwrap_or_default();
            Cap {
                legend: legend::key(key.hid),
                color: if done { theme::GOOD } else { theme::TEXT },
                marked: done,
                level: if done { 1.0 } else { f32::from(depth) / 340.0 },
                note: if depth > 0 {
                    format!("{:.2}", f32::from(depth) / 100.0)
                } else {
                    String::new()
                },
                tip: key_name(key),
                ..Cap::default()
            }
        });
        let done = self.seen.values().filter(|(_, done)| *done).count();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let end = widgets::primary(ui, !self.ending, Icon::Check, "Guardar y terminar");
            ui.label(format!("{done} de {} teclas", keys().len()));
            self.ending |= end.clicked();
            end.clicked()
        })
        .inner
    }
}
