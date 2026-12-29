//! Lo que se dibuja en una tecla: iconos, texto corto o los dos.

use std::sync::Arc;

use eframe::egui::{Align2, Color32, FontId, Galley, Painter, Pos2, Rect, TextStyle};

use super::icons::{self, Icon};
use crate::model::{Action, MouseButton, hid_name, modifiers_name};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Icon(Icon),
    Text(String),
}

pub type Legend = Vec<Part>;

fn text(text: impl Into<String>) -> Part {
    Part::Text(text.into())
}

/// La leyenda de una tecla suelta por su código HID.
pub fn key(hid: u8) -> Legend {
    let icon = match hid {
        0x28 | 0x58 => Icon::KeyReturn,
        0x2A => Icon::Backspace,
        0x2B => Icon::ArrowLineRight,
        0x39 => Icon::ArrowFatLineUp,
        0x4F => Icon::ArrowRight,
        0x50 => Icon::ArrowLeft,
        0x51 => Icon::ArrowDown,
        0x52 => Icon::ArrowUp,
        0x65 => Icon::List,
        0xE1 | 0xE5 => Icon::ArrowFatUp,
        0xE3 | 0xE7 => Icon::WindowsLogo,
        _ => {
            let short = match hid {
                0x46 => "Impr",
                0x47 => "Despl",
                0x49 => "Ins",
                0x53 => "Núm",
                0xE4 => "Ctrl",
                _ => match hid_name(hid) {
                    Some(name) => name,
                    None => return vec![text(format!("{hid:02X}"))],
                },
            };
            return vec![text(short)];
        }
    };
    vec![Part::Icon(icon)]
}

/// La leyenda de lo que hace una tecla. `Default` no tiene: depende de la tecla.
pub fn action(action: Action) -> Legend {
    let icon = |icon| vec![Part::Icon(icon)];
    let with = |icon, label: &str| vec![Part::Icon(icon), text(label)];
    match action {
        Action::Default => Vec::new(),
        Action::Click(button) => match button {
            MouseButton::Left => icon(Icon::MouseLeftClick),
            MouseButton::Right => icon(Icon::MouseRightClick),
            MouseButton::Middle => icon(Icon::MouseMiddleClick),
            MouseButton::Back => vec![Part::Icon(Icon::ArrowLeft), text("M4")],
            MouseButton::Forward => vec![Part::Icon(Icon::ArrowRight), text("M5")],
        },
        Action::Wheel(steps) => vec![
            Part::Icon(Icon::MouseScroll),
            Part::Icon(if steps > 0 {
                Icon::ArrowUp
            } else {
                Icon::ArrowDown
            }),
        ],
        Action::Key { mods, hid: 0 } => match mods {
            0 => vec![text("—")],
            _ if mods.is_power_of_two() => key(0xE0 + mods.trailing_zeros() as u8),
            _ => vec![text(modifiers_name(mods))],
        },
        Action::Key { mods, hid } => {
            let mut legend = Vec::new();
            for bit in (0..8).filter(|bit| mods & (1 << bit) != 0) {
                legend.extend(key(0xE0 + bit));
            }
            legend.extend(key(hid));
            legend
        }
        Action::Media(usage) => match usage {
            0x00CD => icon(Icon::PlayPause),
            0x00B7 => icon(Icon::Stop),
            0x00B6 => icon(Icon::SkipBack),
            0x00B5 => icon(Icon::SkipForward),
            0x00E9 => icon(Icon::SpeakerHigh),
            0x00EA => icon(Icon::SpeakerLow),
            0x00E2 => icon(Icon::SpeakerX),
            0x0183 => icon(Icon::MusicNotes),
            0x018A => icon(Icon::Envelope),
            0x0192 => icon(Icon::Calculator),
            0x0194 => icon(Icon::Folder),
            0x0223 => icon(Icon::Globe),
            0x0221 => icon(Icon::MagnifyingGlass),
            0x0224 => icon(Icon::ArrowUUpLeft),
            0x0225 => icon(Icon::ArrowUUpRight),
            0x0227 => icon(Icon::ArrowClockwise),
            0x022A => icon(Icon::Star),
            _ => vec![text(format!("{usage:03X}"))],
        },
        Action::Macro { slot, .. } => with(Icon::Record, &(u16::from(slot) + 1).to_string()),
        Action::Dks(_) => vec![text("DKS")],
        Action::ModTap { hold, tap, .. } => {
            let mut legend = key(tap);
            legend.push(text("/"));
            legend.extend(key(hold));
            legend
        }
        Action::Toggle(hid) => {
            let mut legend = icon(Icon::ToggleLeft);
            legend.extend(key(hid));
            legend
        }
        Action::Socd { .. } => icon(Icon::ArrowsLeftRight),
        Action::Snap { .. } => vec![text("Snap")],
        Action::Function(id) => match id {
            1 => vec![text("Borrar")],
            2 => with(Icon::Bluetooth, "1"),
            3 => with(Icon::Bluetooth, "2"),
            4 => with(Icon::Bluetooth, "3"),
            5 => with(Icon::Broadcast, "2.4"),
            6 => vec![text("Fila F")],
            7 => icon(Icon::BatteryFull),
            8 => with(Icon::Keyboard, "Win"),
            9 => icon(Icon::AppleLogo),
            10 => icon(Icon::AndroidLogo),
            11 => icon(Icon::LightbulbFilament),
            12 => icon(Icon::Palette),
            13 => with(Icon::Sun, "+"),
            14 => with(Icon::SunDim, "−"),
            15 => icon(Icon::FastForward),
            16 => icon(Icon::Rewind),
            17 => vec![Part::Icon(Icon::Lightbulb), Part::Icon(Icon::X)],
            18 => icon(Icon::Swap),
            19 => with(Icon::WindowsLogo, "E"),
            20 => vec![
                Part::Icon(Icon::WindowsLogo),
                Part::Icon(Icon::ArrowLineRight),
            ],
            21 => with(Icon::WindowsLogo, "H"),
            22 => vec![Part::Icon(Icon::Lock), Part::Icon(Icon::WindowsLogo)],
            _ => vec![text(format!("F{id}"))],
        },
        Action::Unknown(_) => vec![text("?")],
    }
}

/// Los iconos de una acción, para ponerlos delante de su nombre.
pub fn icons(action: Action) -> impl Iterator<Item = Icon> {
    // El nombre de una combinación ya dice las teclas que la forman.
    let single = !matches!(action, Action::Key { mods, hid } if mods != 0 && hid != 0);
    self::action(action)
        .into_iter()
        .filter_map(move |part| match part {
            Part::Icon(icon) if single => Some(icon),
            _ => None,
        })
}

enum Laid {
    Icon(Icon),
    Text(Arc<Galley>),
}

/// Dibuja `legend` centrada en `rect`, y la reduce si no cabe.
pub fn paint(painter: &Painter, rect: Rect, legend: &[Part], color: Color32) {
    const GAP: f32 = 2.0;
    let style = painter.ctx().global_style();
    for (font, icon) in [(TextStyle::Body, icons::SIZE), (TextStyle::Small, 14.0)] {
        let font = font.resolve(&style);
        let (parts, width) = lay(painter, legend, &font, icon, color);
        let width = width + GAP * parts.len().saturating_sub(1) as f32;
        let small = font.size < TextStyle::Body.resolve(&style).size;
        if width > rect.width() && !small {
            continue;
        }
        // Ni reducida cabe: se corta por los lados y no invade la tecla vecina.
        let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        let mut x = rect.center().x - width / 2.0;
        for part in parts {
            match part {
                Laid::Icon(shape) => {
                    shape.paint(
                        &painter,
                        Pos2::new(x + icon / 2.0, rect.center().y),
                        icon,
                        color,
                    );
                    x += icon + GAP;
                }
                Laid::Text(galley) => {
                    let size = galley.size();
                    let place =
                        Align2::LEFT_CENTER.anchor_size(Pos2::new(x, rect.center().y), size);
                    painter.galley(place.min, galley, color);
                    x += size.x + GAP;
                }
            }
        }
        return;
    }
}

fn lay(
    painter: &Painter,
    legend: &[Part],
    font: &FontId,
    icon: f32,
    color: Color32,
) -> (Vec<Laid>, f32) {
    let mut width = 0.0;
    let parts = legend
        .iter()
        .map(|part| match part {
            Part::Icon(shape) => {
                width += icon;
                Laid::Icon(*shape)
            }
            Part::Text(text) => {
                let galley = painter.layout_no_wrap(text.clone(), font.clone(), color);
                width += galley.size().x;
                Laid::Text(galley)
            }
        })
        .collect();
    (parts, width)
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Context, FontId, RawInput};

    use super::{Part, action, key};
    use crate::model::{Action, Layer, factory_action, keys, palette};
    use crate::ui::theme;

    /// Lo que Ubuntu Sans no tiene saldría como un cuadro vacío.
    #[test]
    fn every_key_and_action_can_be_drawn() {
        let mut legends: Vec<_> = (0..=u8::MAX).map(key).collect();
        for key in keys() {
            for layer in [Layer::Base, Layer::Fn] {
                legends.push(action(factory_action(layer, key)));
            }
        }
        let offered: Vec<Action> = palette()
            .into_iter()
            .flat_map(|(_, actions)| actions)
            .collect();
        legends.extend(offered.iter().map(|offered| action(*offered)));
        assert!(legends.iter().all(|legend| !legend.is_empty()));

        let mut texts: Vec<String> = offered.iter().map(|offered| offered.name()).collect();
        texts.extend(legends.into_iter().flatten().filter_map(|part| match part {
            Part::Text(text) => Some(text),
            Part::Icon(_) => None,
        }));
        let ctx = Context::default();
        theme::apply(&ctx);
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            ui.fonts_mut(|fonts| {
                for text in &texts {
                    assert!(
                        fonts.has_glyphs(&FontId::default(), text),
                        "no se puede dibujar «{text}»"
                    );
                }
            });
        });
        // Aquí nadie las sube a la tarjeta gráfica.
        output.textures_delta.clear();
    }
}
