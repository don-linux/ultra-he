//! La luz: un efecto para todo el teclado o un color por tecla.

use eframe::egui::{
    Atoms, Color32, RichText, ScrollArea, Sense, Slider, Stroke, StrokeKind, Ui, Vec2,
};

use crate::model::{EFFECTS, Key, Light, PER_KEY, keys};
use crate::ui::board::{self, Cap};
use crate::ui::editor::{Editor, key_name};
use crate::ui::{legend, theme, widgets};

const SWATCHES: [[u8; 3]; 10] = [
    [255, 255, 255],
    [255, 0, 0],
    [255, 90, 0],
    [255, 200, 0],
    [0, 255, 0],
    [0, 255, 160],
    [0, 180, 255],
    [0, 0, 255],
    [140, 0, 255],
    [255, 0, 120],
];

const fn color32([red, green, blue]: [u8; 3]) -> Color32 {
    Color32::from_rgb(red, green, blue)
}

pub fn show(ui: &mut Ui, editor: &mut Editor) {
    let light = editor.session.config.light();
    ui.horizontal(|ui| {
        if light.effect == PER_KEY {
            if ui.button("Todas").clicked() {
                editor.selection = keys().iter().map(|key| key.index).collect();
            }
            widgets::hint(ui, "Elige teclas y dales un color.");
        } else {
            let name = EFFECTS[usize::from(PER_KEY)].name;
            widgets::hint(
                ui,
                format!("Con el efecto «{name}», cada una lleva el suyo."),
            );
        }
    });
    let mut selection = editor.selection.clone();
    board::show(ui, &mut selection, |key| cap(editor, key, light));
    editor.selection = selection;
    ui.add_space(4.0);
    ScrollArea::vertical().show(ui, |ui| {
        if light.effect == PER_KEY {
            paint(ui, editor);
        }
        ui.columns(2, |columns| {
            widgets::card(&mut columns[0], "Efecto", |ui| effects(ui, editor));
            let light = editor.session.config.light();
            if light.effect != 0 {
                widgets::card(&mut columns[1], "Ajustes", |ui| settings(ui, editor, light));
            }
        });
    });
}

fn cap(editor: &Editor, key: &Key, light: Light) -> Cap {
    let color = match light.effect {
        PER_KEY => editor.session.config.color(key.index),
        effect
            if EFFECTS
                .get(usize::from(effect))
                .is_some_and(|effect| effect.color)
                && !light.multicolor =>
        {
            light.color
        }
        _ => [0; 3],
    };
    let [red, green, blue] = color.map(u32::from);
    Cap {
        legend: legend::key(key.hid),
        // Sobre un color claro, la letra va oscura.
        color: if red * 3 + green * 6 + blue > 1300 {
            theme::ON_ACCENT
        } else {
            theme::TEXT
        },
        fill: if color == [0; 3] {
            theme::SURFACE
        } else {
            color32(color)
        },
        tip: key_name(key),
        ..Cap::default()
    }
}

fn swatches(ui: &mut Ui) -> Option<[u8; 3]> {
    let mut chosen = None;
    for color in SWATCHES {
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
        let border = if response.hovered() {
            theme::TEXT
        } else {
            theme::BORDER
        };
        ui.painter().rect(
            rect,
            4,
            color32(color),
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );
        if response.clicked() {
            chosen = Some(color);
        }
    }
    chosen
}

/// Un color: el selector y los de siempre. Dice si cambió.
fn picker(ui: &mut Ui, color: &mut [u8; 3]) -> bool {
    ui.horizontal(|ui| {
        let mut changed = ui.color_edit_button_srgb(color).changed();
        if let Some(chosen) = swatches(ui) {
            *color = chosen;
            changed = true;
        }
        changed
    })
    .inner
}

fn paint(ui: &mut Ui, editor: &mut Editor) {
    widgets::card(ui, "Color de las teclas elegidas", |ui| {
        let Some(first) = editor.selected().first().copied() else {
            widgets::hint(ui, "Ninguna tecla elegida.");
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(editor.selection_name()).color(theme::ACCENT));
            let mut color = editor.session.config.color(first.index);
            let mut changed = picker(ui, &mut color);
            if ui.button("Sin luz").clicked() {
                color = [0; 3];
                changed = true;
            }
            if changed {
                for key in editor.selected() {
                    editor.session.config.set_color(key.index, color);
                }
            }
        });
    });
}

fn effects(ui: &mut Ui, editor: &mut Editor) {
    let light = editor.session.config.light();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
        for (number, effect) in (0..).zip(&EFFECTS) {
            if widgets::choice(ui, light.effect == number, Atoms::new(effect.name)).clicked() {
                editor.session.config.set_light(Light {
                    effect: number,
                    ..light
                });
            }
        }
    });
}

fn settings(ui: &mut Ui, editor: &mut Editor, before: Light) {
    let mut light = before;
    let Some(effect) = EFFECTS.get(usize::from(light.effect)) else {
        return;
    };
    let level = |value| Slider::new(value, 0..=Light::MAX_LEVEL);
    widgets::row(ui, "Brillo", |ui| ui.add(level(&mut light.brightness)));
    if effect.speed {
        widgets::row(ui, "Velocidad", |ui| ui.add(level(&mut light.speed)));
    }
    if effect.direction {
        widgets::toggle(ui, &mut light.reversed, "Dirección contraria");
    }
    if effect.color {
        widgets::toggle(ui, &mut light.multicolor, "Multicolor");
        if !light.multicolor {
            ui.horizontal(|ui| {
                ui.label("Color");
                picker(ui, &mut light.color);
            });
        }
    }
    if light != before {
        editor.session.config.set_light(light);
    }
}
