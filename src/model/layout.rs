//! Las 61 teclas: su índice en las tablas, su código HID y dónde están.

use std::sync::LazyLock;

use super::Action;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub index: u8,
    pub hid: u8,
    pub row: u8,
    /// Posición y ancho, en teclas.
    pub x: f32,
    pub width: f32,
}

pub const COLUMNS: f32 = 15.0;
pub const ROWS: u8 = 5;
/// La tecla Fn. Si se le asigna otra cosa, el teclado se queda sin capa Fn.
pub const FN_KEY: u8 = 85;

type Place = (u8, u8, f32);

const LAYOUT: [&[Place]; ROWS as usize] = [
    &[
        (0, 0x29, 1.0),
        (17, 0x1E, 1.0),
        (18, 0x1F, 1.0),
        (19, 0x20, 1.0),
        (20, 0x21, 1.0),
        (21, 0x22, 1.0),
        (22, 0x23, 1.0),
        (23, 0x24, 1.0),
        (24, 0x25, 1.0),
        (25, 0x26, 1.0),
        (26, 0x27, 1.0),
        (27, 0x2D, 1.0),
        (28, 0x2E, 1.0),
        (92, 0x2A, 2.0),
    ],
    &[
        (32, 0x2B, 1.5),
        (33, 0x14, 1.0),
        (34, 0x1A, 1.0),
        (35, 0x08, 1.0),
        (36, 0x15, 1.0),
        (37, 0x17, 1.0),
        (38, 0x1C, 1.0),
        (39, 0x18, 1.0),
        (40, 0x0C, 1.0),
        (41, 0x12, 1.0),
        (42, 0x13, 1.0),
        (43, 0x2F, 1.0),
        (44, 0x30, 1.0),
        (60, 0x31, 1.5),
    ],
    &[
        (48, 0x39, 1.75),
        (49, 0x04, 1.0),
        (50, 0x16, 1.0),
        (51, 0x07, 1.0),
        (52, 0x09, 1.0),
        (53, 0x0A, 1.0),
        (54, 0x0B, 1.0),
        (55, 0x0D, 1.0),
        (56, 0x0E, 1.0),
        (57, 0x0F, 1.0),
        (58, 0x33, 1.0),
        (59, 0x34, 1.0),
        (76, 0x28, 2.25),
    ],
    &[
        (64, 0xE1, 2.25),
        (65, 0x1D, 1.0),
        (66, 0x1B, 1.0),
        (67, 0x06, 1.0),
        (68, 0x19, 1.0),
        (69, 0x05, 1.0),
        (70, 0x11, 1.0),
        (71, 0x10, 1.0),
        (72, 0x36, 1.0),
        (73, 0x37, 1.0),
        (74, 0x38, 1.0),
        (75, 0xE5, 2.75),
    ],
    &[
        (80, 0xE0, 1.25),
        (81, 0xE3, 1.25),
        (82, 0xE2, 1.25),
        (83, 0x2C, 6.25),
        (84, 0xE6, 1.25),
        (86, 0x65, 1.25),
        (87, 0xE4, 1.25),
        (FN_KEY, 0xAF, 1.25),
    ],
];

static KEYS: LazyLock<Vec<Key>> = LazyLock::new(|| {
    let mut keys = Vec::with_capacity(61);
    for (row, places) in (0..).zip(LAYOUT) {
        let mut x = 0.0;
        for &(index, hid, width) in places {
            keys.push(Key {
                index,
                hid,
                row,
                x,
                width,
            });
            x += width;
        }
    }
    keys
});

pub fn keys() -> &'static [Key] {
    &KEYS
}

pub fn key(index: u8) -> Option<&'static Key> {
    KEYS.iter().find(|key| key.index == index)
}

/// Lo que hace la capa Fn donde nadie ha cambiado nada, sacado del firmware 1.55. Los
/// índices sin tecla son la fila de números cuando está activa la «Fila F».
#[rustfmt::skip]
const FACTORY_FN: &[(u8, [u8; 4])] = &[
    (0, [13, 0x00, 0x00, 1]),
    (1, [3, 0x23, 0x02, 0]),
    (2, [3, 0x8A, 0x01, 0]),
    (3, [13, 0x00, 0x00, 18]),
    (4, [13, 0x00, 0x00, 19]),
    (5, [13, 0x00, 0x00, 14]),
    (6, [13, 0x00, 0x00, 13]),
    (7, [3, 0xB6, 0x00, 0]),
    (8, [3, 0xCD, 0x00, 0]),
    (9, [3, 0xB5, 0x00, 0]),
    (10, [3, 0xE2, 0x00, 0]),
    (11, [3, 0xEA, 0x00, 0]),
    (12, [3, 0xE9, 0x00, 0]),
    (17, [2, 0x00, 0x3A, 0]),
    (18, [2, 0x00, 0x3B, 0]),
    (19, [2, 0x00, 0x3C, 0]),
    (20, [2, 0x00, 0x3D, 0]),
    (21, [2, 0x00, 0x3E, 0]),
    (22, [2, 0x00, 0x3F, 0]),
    (23, [2, 0x00, 0x40, 0]),
    (24, [2, 0x00, 0x41, 0]),
    (25, [2, 0x00, 0x42, 0]),
    (26, [2, 0x00, 0x43, 0]),
    (27, [2, 0x00, 0x44, 0]),
    (28, [2, 0x00, 0x45, 0]),
    (32, [2, 0x00, 0x35, 0]),
    (33, [13, 0x00, 0x00, 2]),
    (34, [13, 0x00, 0x00, 3]),
    (35, [13, 0x00, 0x00, 4]),
    (36, [13, 0x00, 0x00, 5]),
    (37, [2, 0x00, 0x17, 0]),
    (38, [2, 0x00, 0x1C, 0]),
    (39, [2, 0x00, 0x46, 0]),
    (40, [2, 0x00, 0x47, 0]),
    (41, [2, 0x00, 0x48, 0]),
    (42, [2, 0x00, 0x13, 0]),
    (43, [2, 0x00, 0x2F, 0]),
    (44, [2, 0x00, 0x30, 0]),
    (48, [2, 0x00, 0x39, 0]),
    (49, [13, 0x00, 0x00, 10]),
    (50, [13, 0x00, 0x00, 8]),
    (51, [13, 0x00, 0x00, 9]),
    (52, [2, 0x00, 0x09, 0]),
    (53, [2, 0x00, 0x0A, 0]),
    (54, [2, 0x00, 0x0B, 0]),
    (55, [2, 0x00, 0x0D, 0]),
    (56, [2, 0x00, 0x4A, 0]),
    (57, [2, 0x00, 0x4D, 0]),
    (58, [2, 0x00, 0x4B, 0]),
    (59, [2, 0x00, 0x4E, 0]),
    (60, [13, 0x00, 0x00, 11]),
    (64, [2, 0x02, 0x00, 0]),
    (65, [2, 0x00, 0x1D, 0]),
    (66, [2, 0x00, 0x1B, 0]),
    (67, [2, 0x00, 0x06, 0]),
    (68, [2, 0x00, 0x19, 0]),
    (69, [13, 0x00, 0x00, 7]),
    (70, [2, 0x00, 0x11, 0]),
    (71, [2, 0x00, 0x10, 0]),
    (72, [13, 0x00, 0x00, 16]),
    (73, [13, 0x00, 0x00, 15]),
    (74, [2, 0x00, 0x49, 0]),
    (75, [2, 0x00, 0x4C, 0]),
    (76, [13, 0x00, 0x00, 12]),
    (80, [13, 0x00, 0x00, 6]),
    (81, [13, 0x00, 0x00, 22]),
    (82, [2, 0x04, 0x00, 0]),
    (83, [2, 0x00, 0x2C, 0]),
    (84, [2, 0x40, 0x00, 0]),
    (85, [2, 0x00, 0xAF, 0]),
    (86, [2, 0x00, 0x65, 0]),
    (87, [2, 0x10, 0x00, 0]),
    (92, [13, 0x00, 0x00, 17]),
    (106, [2, 0x00, 0x49, 0]),
    (125, [2, 0x00, 0x00, 0]),
];

fn factory_fn(index: u8) -> Option<[u8; 4]> {
    FACTORY_FN
        .iter()
        .find(|(key, _)| *key == index)
        .map(|(_, record)| *record)
}

/// Lo que hace la tecla `key` mientras su registro está vacío.
pub fn factory_action(layer: super::Layer, key: &Key) -> Action {
    match layer {
        super::Layer::Base => Action::press(key.hid),
        super::Layer::Fn => factory_fn(key.index).map_or(Action::Default, Action::decode),
    }
}

/// Vacía los registros Fn que valen lo de fábrica. Por cable, el teclado los manda
/// rellenos; por el receptor, vacíos. Así se leen igual. `start` es el byte del primero.
pub fn without_factory_fn(start: usize, bytes: &mut [u8]) {
    for (index, record) in (start / 4..).zip(bytes.as_chunks_mut().0) {
        if u8::try_from(index).ok().and_then(factory_fn) == Some(*record) {
            *record = [0; 4];
        }
    }
}
