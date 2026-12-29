//! Los ajustes generales, la calibración y los datos del teclado.

use std::path::Path;

use eframe::egui::{DragValue, Ui};

use crate::device::Link;
use crate::model::{MAX_DEAD_ZONE, RATES, factory_switch};
use crate::ui::editor::Editor;
use crate::ui::icons::Icon;
use crate::ui::widgets;

/// Devuelve si se pidió calibrar.
pub fn show(ui: &mut Ui, editor: &mut Editor, link: Option<Link>, backups: &Path) -> bool {
    let mut calibrate = false;
    eframe::egui::ScrollArea::vertical().show(ui, |ui| {
        ui.columns(2, |columns| {
            let ui = &mut columns[0];
            let before = editor.session.config.settings();
            let mut settings = before;
            widgets::card(ui, "Rendimiento", |ui| {
                ui.label("Veces por segundo que el teclado informa al equipo");
                // hec tampoco la cambia por el receptor, que tiene la suya.
                ui.add_enabled_ui(link != Some(Link::Receiver), |ui| {
                    widgets::segmented(ui, &mut settings.rate, RATES);
                });
                widgets::hint(
                    ui,
                    if link == Some(Link::Receiver) {
                        "Se cambia con el cable conectado."
                    } else {
                        "Más es menos retraso y más trabajo para el procesador."
                    },
                );
                widgets::toggle(ui, &mut settings.stability, "Ignorar temblores");
                widgets::hint(ui, "Una tecla quieta no reacciona a cambios de menos de 0.10 mm.");
            });
            widgets::card(ui, "Zonas muertas", |ui| {
                widgets::row(ui, "Arriba", |ui| {
                    dead_zone(ui, &mut settings.top_dead);
                });
                widgets::row(ui, "Abajo", |ui| {
                    dead_zone(ui, &mut settings.bottom_dead);
                });
                widgets::hint(ui, "La parte del recorrido, en cada extremo, que no cuenta.");
            });
            widgets::card(ui, "Sin cable", |ui| {
                widgets::row(ui, "Dormir tras", |ui| {
                    let sleep = DragValue::new(&mut settings.sleep_minutes)
                        .range(0..=60)
                        .custom_formatter(|minutes, _| {
                            if minutes == 0.0 {
                                "Nunca".to_owned()
                            } else {
                                format!("{minutes:.0} min")
                            }
                        });
                    ui.add(sleep);
                });
                widgets::toggle(ui, &mut settings.single_key_wake, "Despertar con una sola tecla");
                widgets::hint(
                    ui,
                    "Gasta menos batería que despertar con cualquiera. También se cambia con Fn + Esc.",
                );
            });
            if settings != before {
                editor.session.config.set_settings(settings);
            }

            let ui = &mut columns[1];
            widgets::card(ui, "Calibración", |ui| {
                widgets::hint(
                    ui,
                    "Enseña al teclado dónde empieza y dónde acaba cada tecla. Hazla al cambiar un switch o si una tecla falla.",
                );
                ui.add_enabled_ui(link == Some(Link::Cable), |ui| {
                    calibrate = widgets::button(ui, Icon::Ruler, "Calibrar…").clicked();
                });
                if link != Some(Link::Cable) {
                    widgets::hint(ui, "Conecta el teclado con el cable.");
                }
                let mut automatic = settings.auto_calibration;
                if widgets::toggle(ui, &mut automatic, "Seguir calibrando mientras se usa") {
                    settings.auto_calibration = automatic;
                    editor.session.config.set_settings(settings);
                }
            });
            widgets::card(ui, "Teclado", |ui| about(ui, editor, backups));
        });
    });
    calibrate
}

fn dead_zone(ui: &mut Ui, value: &mut u8) {
    let mut depth = u16::from(*value);
    if widgets::millimeters(ui, &mut depth, 0..=u16::from(MAX_DEAD_ZONE), 1) {
        *value = depth as u8;
    }
}

fn about(ui: &mut Ui, editor: &Editor, backups: &Path) {
    let mut line = |name: &str, value: &str| {
        widgets::row(ui, name, |ui| ui.weak(value));
    };
    if let Some(saved) = editor.session.saved() {
        line("Conexión", saved.link.name());
        line("Firmware", &saved.identity.firmware);
        if let Some(battery) = saved.identity.battery {
            line("Batería", &format!("{battery} %"));
        }
        line(
            "Switch de fábrica",
            factory_switch(saved.identity.switch_model).name(),
        );
    } else {
        widgets::hint(ui, "Sin leer todavía.");
    }
    widgets::hint(
        ui,
        format!(
            "Antes de cada escritura, lo que había se guarda en {}.",
            backups.display()
        ),
    );
}
