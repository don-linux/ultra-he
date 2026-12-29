//! Escucha las teclas para asignarlas o grabarlas, sin que la ventana reaccione a ellas.

use std::collections::BTreeSet;
use std::time::Instant;

use eframe::egui::{Event, Key, RawInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stroke {
    pub hid: u8,
    pub down: bool,
    pub at: Instant,
}

#[derive(Default)]
pub struct Listener {
    active: bool,
    down: BTreeSet<u8>,
    strokes: Vec<Stroke>,
}

impl Listener {
    pub const fn active(&self) -> bool {
        self.active
    }

    pub fn start(&mut self) {
        *self = Self {
            active: true,
            ..Self::default()
        };
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Todo lo que se ha pulsado y soltado desde que empezó a escuchar.
    pub fn pressed_so_far(&self) -> Vec<Stroke> {
        self.strokes.clone()
    }

    /// Lo que se ha pulsado y soltado desde la última vez.
    pub fn take(&mut self) -> Vec<Stroke> {
        std::mem::take(&mut self.strokes)
    }

    /// Se queda con las teclas de `input` antes de que lleguen a los botones.
    pub fn filter(&mut self, input: &mut RawInput) {
        if !self.active {
            return;
        }
        let at = Instant::now();
        for event in &input.events {
            match event {
                Event::Key {
                    physical_key: Some(key),
                    pressed,
                    ..
                } => {
                    let Some(hid) = hid(*key) else { continue };
                    self.stroke(hid, *pressed, at);
                }
                // Con otra ventana delante ya no llega cuándo se sueltan.
                Event::WindowFocused(false) => {
                    for hid in self.down.clone() {
                        self.stroke(hid, false, at);
                    }
                }
                _ => {}
            }
        }
        input
            .events
            .retain(|event| !matches!(event, Event::Key { .. } | Event::Text(_)));
    }

    fn stroke(&mut self, hid: u8, down: bool, at: Instant) {
        // Mantener una tecla repite su pulsación.
        let new = if down {
            self.down.insert(hid)
        } else {
            self.down.remove(&hid)
        };
        if new {
            self.strokes.push(Stroke { hid, down, at });
        }
    }
}

/// El código HID de la tecla que está en ese sitio, sea cual sea el idioma del teclado.
fn hid(key: Key) -> Option<u8> {
    let offset = |first: Key| key as u8 - first as u8;
    Some(match key {
        Key::Num0 => 0x27,
        _ if (Key::Num1..=Key::Num9).contains(&key) => 0x1E + offset(Key::Num1),
        _ if (Key::A..=Key::Z).contains(&key) => 0x04 + offset(Key::A),
        _ if (Key::F1..=Key::F12).contains(&key) => 0x3A + offset(Key::F1),
        Key::Enter => 0x28,
        Key::Escape => 0x29,
        Key::Backspace => 0x2A,
        Key::Tab => 0x2B,
        Key::Space => 0x2C,
        Key::Minus => 0x2D,
        Key::Equals => 0x2E,
        Key::OpenBracket => 0x2F,
        Key::CloseBracket => 0x30,
        Key::Backslash => 0x31,
        Key::Semicolon => 0x33,
        Key::Quote => 0x34,
        Key::Backtick => 0x35,
        Key::Comma => 0x36,
        Key::Period => 0x37,
        Key::Slash => 0x38,
        Key::CapsLock => 0x39,
        Key::PrintScreen => 0x46,
        Key::ScrollLock => 0x47,
        Key::Pause => 0x48,
        Key::Insert => 0x49,
        Key::Home => 0x4A,
        Key::PageUp => 0x4B,
        Key::Delete => 0x4C,
        Key::End => 0x4D,
        Key::PageDown => 0x4E,
        Key::ArrowRight => 0x4F,
        Key::ArrowLeft => 0x50,
        Key::ArrowDown => 0x51,
        Key::ArrowUp => 0x52,
        Key::NumLock => 0x53,
        Key::IntlBackslash => 0x64,
        Key::Menu => 0x65,
        Key::ControlLeft => 0xE0,
        Key::ShiftLeft => 0xE1,
        Key::AltLeft => 0xE2,
        Key::SuperLeft => 0xE3,
        Key::ControlRight => 0xE4,
        Key::ShiftRight => 0xE5,
        Key::AltRight => 0xE6,
        Key::SuperRight => 0xE7,
        _ => return None,
    })
}
