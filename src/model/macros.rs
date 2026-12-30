use super::Table;
use crate::error::{Error, Result};

pub type Macro = Vec<MacroEvent>;

pub const MACROS: usize = 100;
const INDEX: usize = MACROS * 4;
const HEADER: usize = 4;
const EVENT: usize = 4;
/// Lo que cabe entre todas. Detrás está el código del firmware.
pub const MACRO_BYTES: usize = Table::Macros.size() - INDEX;

const PRESS: u8 = 0x80;
const KEY: u8 = 0x30;
const MOUSE: u8 = 0x10;
const WHEEL: u8 = 0x20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacroEvent {
    /// Pausa en milisegundos antes de este paso.
    pub wait: u16,
    pub input: Input,
    pub down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Key(u8),
    /// Máscara de botones.
    Mouse(u8),
    Wheel(i8),
    /// Un paso que Ultra HE no reconoce: tipo y código.
    Other(u8, u8),
}

impl MacroEvent {
    const fn decode(raw: [u8; EVENT]) -> Self {
        let code = raw[2];
        Self {
            wait: u16::from_le_bytes([raw[0], raw[1]]),
            input: match raw[3] & !PRESS {
                KEY => Input::Key(code),
                MOUSE => Input::Mouse(code),
                WHEEL => Input::Wheel(code.cast_signed()),
                kind => Input::Other(kind, code),
            },
            down: raw[3] & PRESS != 0,
        }
    }

    const fn encode(self) -> [u8; EVENT] {
        let [low, high] = self.wait.to_le_bytes();
        let (kind, code) = match self.input {
            Input::Key(hid) => (KEY, hid),
            Input::Mouse(mask) => (MOUSE, mask),
            Input::Wheel(steps) => (WHEEL, steps.cast_unsigned()),
            Input::Other(kind, code) => (kind, code),
        };
        [low, high, code, if self.down { kind | PRESS } else { kind }]
    }
}

/// Lo que ocupan en el teclado, sin contar el índice.
pub fn macro_bytes(macros: &[Macro]) -> usize {
    macros
        .iter()
        .filter(|events| !events.is_empty())
        .map(|events| HEADER + events.len() * EVENT)
        .sum()
}

/// Dónde empieza la macro de una ranura, si tiene.
fn start(image: &[u8], slot: usize) -> Option<usize> {
    let offset = u32::from_le_bytes(*image.get(slot * 4..)?.first_chunk()?);
    usize::try_from(offset).ok().filter(|at| *at >= INDEX)
}

/// Lo que ocupan los pasos de la macro que empieza en `start`.
fn length(image: &[u8], start: usize) -> Option<usize> {
    let half = u16::from_le_bytes(*image.get(start..)?.first_chunk()?);
    Some(usize::from(half) * 2)
}

/// Hasta dónde hay que leer la tabla para tener todas las macros, según lo leído hasta
/// ahora: primero el índice, luego hasta el largo de la última y por fin sus pasos.
pub fn macros_end(image: &[u8]) -> usize {
    (0..MACROS)
        .filter_map(|slot| start(image, slot))
        .map(|start| start + HEADER + length(image, start).unwrap_or_default())
        .fold(INDEX, usize::max)
        .min(Table::Macros.size())
}

fn body(image: &[u8], slot: usize) -> Option<Macro> {
    let start = start(image, slot)? + HEADER;
    let events = image.get(start..start + length(image, start - HEADER)?)?;
    Some(
        events
            .as_chunks()
            .0
            .iter()
            .map(|event| MacroEvent::decode(*event))
            .collect(),
    )
}

pub(super) fn decode(image: &[u8]) -> Vec<Macro> {
    (0..MACROS)
        .map(|slot| body(image, slot).unwrap_or_default())
        .collect()
}

pub(super) fn encode(macros: &[Macro]) -> Result<Vec<u8>> {
    let used = macro_bytes(macros);
    if macros.len() > MACROS || used > MACRO_BYTES {
        return Err(Error::Invalid(format!(
            "Las macros ocupan {used} bytes y en el teclado caben {MACRO_BYTES}."
        )));
    }
    let mut image = vec![0; INDEX];
    for (slot, events) in macros.iter().enumerate() {
        if events.is_empty() {
            continue;
        }
        // Todo cabe en la tabla, así que ni el offset ni el largo se cortan.
        let offset = image.len() as u32;
        image[slot * 4..][..4].copy_from_slice(&offset.to_le_bytes());
        let half = (events.len() * 2) as u16;
        image.extend(half.to_le_bytes());
        image.extend([0; 2]);
        image.extend(events.iter().flat_map(|event| event.encode()));
    }
    image.resize(Table::Macros.size(), 0);
    Ok(image)
}
