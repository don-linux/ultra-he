//! Nombres de los códigos HID de teclado.

pub(super) const BASIC: &[(u8, &str)] = &[
    (0x29, "Esc"),
    (0x1E, "1"),
    (0x1F, "2"),
    (0x20, "3"),
    (0x21, "4"),
    (0x22, "5"),
    (0x23, "6"),
    (0x24, "7"),
    (0x25, "8"),
    (0x26, "9"),
    (0x27, "0"),
    (0x2D, "-"),
    (0x2E, "="),
    (0x2A, "Retroceso"),
    (0x2B, "Tab"),
    (0x14, "Q"),
    (0x1A, "W"),
    (0x08, "E"),
    (0x15, "R"),
    (0x17, "T"),
    (0x1C, "Y"),
    (0x18, "U"),
    (0x0C, "I"),
    (0x12, "O"),
    (0x13, "P"),
    (0x2F, "["),
    (0x30, "]"),
    (0x31, "\\"),
    (0x39, "Bloq Mayús"),
    (0x04, "A"),
    (0x16, "S"),
    (0x07, "D"),
    (0x09, "F"),
    (0x0A, "G"),
    (0x0B, "H"),
    (0x0D, "J"),
    (0x0E, "K"),
    (0x0F, "L"),
    (0x33, ";"),
    (0x34, "'"),
    (0x28, "Enter"),
    (0x1D, "Z"),
    (0x1B, "X"),
    (0x06, "C"),
    (0x19, "V"),
    (0x05, "B"),
    (0x11, "N"),
    (0x10, "M"),
    (0x36, ","),
    (0x37, "."),
    (0x38, "/"),
    (0x35, "`"),
    // La tecla que un teclado ANSI no tiene, junto a Mayús izquierda.
    (0x64, "< >"),
    (0x2C, "Espacio"),
    (0x65, "Menú"),
];

/// Sin esta tecla no hay capa Fn, así que no se ofrece para otras.
const FN: (u8, &str) = (0xAF, "Fn");

/// En el orden de los bits de la máscara de modificadores.
pub(super) const MODIFIERS: [(u8, &str); 8] = [
    (0xE0, "Ctrl"),
    (0xE1, "Mayús"),
    (0xE2, "Alt"),
    (0xE3, "Win"),
    (0xE4, "Ctrl derecho"),
    (0xE5, "Mayús derecho"),
    (0xE6, "Alt Gr"),
    (0xE7, "Win derecho"),
];

pub(super) const NAVIGATION: &[(u8, &str)] = &[
    (0x52, "Arriba"),
    (0x51, "Abajo"),
    (0x50, "Izquierda"),
    (0x4F, "Derecha"),
    (0x4A, "Inicio"),
    (0x4D, "Fin"),
    (0x4B, "Re Pág"),
    (0x4E, "Av Pág"),
    (0x49, "Insert"),
    (0x4C, "Supr"),
    (0x46, "Impr Pant"),
    (0x47, "Bloq Despl"),
    (0x48, "Pausa"),
    (0x3A, "F1"),
    (0x3B, "F2"),
    (0x3C, "F3"),
    (0x3D, "F4"),
    (0x3E, "F5"),
    (0x3F, "F6"),
    (0x40, "F7"),
    (0x41, "F8"),
    (0x42, "F9"),
    (0x43, "F10"),
    (0x44, "F11"),
    (0x45, "F12"),
];

pub(super) const NUMPAD: &[(u8, &str)] = &[
    (0x53, "Bloq Num"),
    (0x54, "Num /"),
    (0x55, "Num *"),
    (0x56, "Num -"),
    (0x57, "Num +"),
    (0x58, "Num Enter"),
    (0x59, "Num 1"),
    (0x5A, "Num 2"),
    (0x5B, "Num 3"),
    (0x5C, "Num 4"),
    (0x5D, "Num 5"),
    (0x5E, "Num 6"),
    (0x5F, "Num 7"),
    (0x60, "Num 8"),
    (0x61, "Num 9"),
    (0x62, "Num 0"),
    (0x63, "Num ."),
];

pub fn hid_name(hid: u8) -> Option<&'static str> {
    BASIC
        .iter()
        .chain(&MODIFIERS)
        .chain(NAVIGATION)
        .chain(NUMPAD)
        .chain([&FN])
        .find(|(code, _)| *code == hid)
        .map(|(_, name)| *name)
}

/// El bit de un modificador en la máscara, o `None` si `hid` es otra tecla.
pub fn modifier_bit(hid: u8) -> Option<u8> {
    matches!(hid, 0xE0..=0xE7).then(|| 1 << (hid - 0xE0))
}
