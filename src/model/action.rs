use super::keycode::{self, hid_name};

/// Lo que hace una tecla: sus cuatro bytes, con nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// La de fábrica.
    Default,
    Click(MouseButton),
    /// Pasos de rueda; hacia arriba si es positivo.
    Wheel(i8),
    /// `mods` es una máscara: Ctrl, Mayús, Alt y Win, izquierdos y luego derechos.
    Key {
        mods: u8,
        hid: u8,
    },
    Media(u16),
    Macro {
        slot: u8,
        repeat: Repeat,
    },
    Dks(u8),
    /// Un toque es `tap`; mantenida `centis` centésimas de segundo, `hold`.
    ModTap {
        hold: u8,
        tap: u8,
        centis: u8,
    },
    Toggle(u8),
    Socd {
        mode: Socd,
        a: u8,
        b: u8,
    },
    Snap {
        a: u8,
        b: u8,
    },
    Function(u8),
    /// Bytes que Ultra HE no reconoce. Se escriben tal como vinieron.
    Unknown([u8; 4]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left = 1,
    Right = 2,
    Middle = 4,
    Back = 8,
    Forward = 16,
}

impl MouseButton {
    pub const ALL: [Self; 5] = [
        Self::Left,
        Self::Middle,
        Self::Right,
        Self::Back,
        Self::Forward,
    ];

    pub fn from_mask(mask: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|button| *button as u8 == mask)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "Clic izquierdo",
            Self::Right => "Clic derecho",
            Self::Middle => "Clic central",
            Self::Back => "Ratón atrás",
            Self::Forward => "Ratón adelante",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Times(u8),
    /// En bucle hasta volver a pulsar la tecla.
    UntilPressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Socd {
    First = 1,
    Second = 2,
    Last = 3,
    Neutral = 4,
}

impl Socd {
    pub const ALL: [Self; 4] = [Self::Last, Self::First, Self::Second, Self::Neutral];

    fn from_byte(byte: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| *mode as u8 == byte)
    }
}

impl Action {
    /// El firmware no espera más de esto para decidir entre tocar y mantener.
    pub const MAX_HOLD_CENTIS: u8 = 85;

    pub fn decode(raw: [u8; 4]) -> Self {
        let [kind, a, b, c] = raw;
        let action = match kind {
            0 => Some(Self::Default),
            1 if a == 1 => MouseButton::from_mask(b).map(Self::Click),
            1 => Some(Self::Wheel(b.cast_signed())),
            2 => Some(Self::Key { mods: a, hid: b }),
            3 => Some(Self::Media(u16::from_le_bytes([a, b]))),
            6 => match b {
                0 => Some(Repeat::Once),
                1 => Some(Repeat::Times(c)),
                2 => Some(Repeat::UntilPressed),
                _ => None,
            }
            .map(|repeat| Self::Macro { slot: a, repeat }),
            8 => Some(Self::Dks(a)),
            9 => Some(Self::ModTap {
                hold: a,
                tap: b,
                centis: c,
            }),
            10 => Some(Self::Toggle(a)),
            11 => Socd::from_byte(a).map(|mode| Self::Socd { mode, a: b, b: c }),
            12 => Some(Self::Snap { a: b, b: c }),
            13 => Some(Self::Function(c)),
            _ => None,
        };
        // Un byte que la acción no explica no se puede perder.
        action
            .filter(|action| action.encode() == raw)
            .unwrap_or(Self::Unknown(raw))
    }

    pub const fn encode(self) -> [u8; 4] {
        match self {
            Self::Default => [0; 4],
            Self::Click(button) => [1, 1, button as u8, 0],
            Self::Wheel(steps) => [1, 3, steps.cast_unsigned(), 0],
            Self::Key { mods, hid } => [2, mods, hid, 0],
            Self::Media(usage) => {
                let [low, high] = usage.to_le_bytes();
                [3, low, high, 0]
            }
            Self::Macro { slot, repeat } => match repeat {
                Repeat::Once => [6, slot, 0, 0],
                Repeat::Times(times) => [6, slot, 1, times],
                Repeat::UntilPressed => [6, slot, 2, 0],
            },
            Self::Dks(slot) => [8, slot, 0, 0],
            Self::ModTap { hold, tap, centis } => [9, hold, tap, centis],
            Self::Toggle(hid) => [10, hid, 0, 0],
            Self::Socd { mode, a, b } => [11, mode as u8, a, b],
            Self::Snap { a, b } => [12, 0, a, b],
            Self::Function(id) => [13, 0, 0, id],
            Self::Unknown(raw) => raw,
        }
    }

    /// La acción que pulsa `hid`, sea una tecla o un modificador.
    pub fn press(hid: u8) -> Self {
        match keycode::modifier_bit(hid) {
            Some(mods) => Self::Key { mods, hid: 0 },
            None => Self::Key { mods: 0, hid },
        }
    }

    /// hec guarda los modificadores con su código HID, y el firmware 1.55 no los reconoce:
    /// la tecla sigue haciendo lo de fábrica. Esto devuelve lo que se quiso guardar.
    pub fn repaired(self) -> Option<Self> {
        match self {
            Self::Key { mods, hid: 0 } => {
                keycode::modifier_bit(mods).map(|mods| Self::Key { mods, hid: 0 })
            }
            _ => None,
        }
    }

    /// La capa Fn solo atiende teclas sueltas, multimedia, ratón y funciones.
    pub const fn works_on_fn(self) -> bool {
        matches!(
            self,
            Self::Default
                | Self::Click(_)
                | Self::Wheel(_)
                | Self::Key { .. }
                | Self::Media(_)
                | Self::Function(_)
        )
    }

    pub fn name(self) -> String {
        let key = |hid| hid_name(hid).map_or_else(|| format!("HID {hid:02X}"), str::to_owned);
        match self {
            Self::Default => "De fábrica".to_owned(),
            Self::Click(button) => button.name().to_owned(),
            Self::Wheel(1..) => "Rueda arriba".to_owned(),
            Self::Wheel(_) => "Rueda abajo".to_owned(),
            Self::Key { mods, hid: 0 } => modifiers_name(mods),
            Self::Key { mods: 0, hid } => key(hid),
            Self::Key { mods, hid } => format!("{} + {}", modifiers_name(mods), key(hid)),
            Self::Media(usage) => MEDIA.iter().find(|(code, _)| *code == usage).map_or_else(
                || format!("Multimedia {usage:03X}"),
                |(_, name)| (*name).to_owned(),
            ),
            Self::Macro { slot, .. } => format!("Macro {}", u16::from(slot) + 1),
            Self::Dks(_) => "DKS".to_owned(),
            Self::ModTap { hold, tap, .. } => format!("{} / {}", key(tap), key(hold)),
            Self::Toggle(hid) => format!("Alternar {}", key(hid)),
            Self::Socd { a, b, .. } => format!("SOCD {} {}", key(a), key(b)),
            Self::Snap { a, b } => format!("Snap {} {}", key(a), key(b)),
            Self::Function(id) => FUNCTIONS
                .get(usize::from(id).wrapping_sub(1))
                .map_or_else(|| format!("Función {id}"), |name| (*name).to_owned()),
            Self::Unknown([a, b, c, d]) => format!("{a:02X} {b:02X} {c:02X} {d:02X}"),
        }
    }
}

pub fn modifiers_name(mods: u8) -> String {
    let names: Vec<&str> = keycode::MODIFIERS
        .iter()
        .filter(|(hid, _)| keycode::modifier_bit(*hid).is_some_and(|bit| mods & bit != 0))
        .map(|(_, name)| *name)
        .collect();
    names.join(" + ")
}

/// Las acciones que se eligen de una lista, por grupos.
pub fn palette() -> Vec<(&'static str, Vec<Action>)> {
    let presses = |keys: &[(u8, &str)]| {
        keys.iter()
            .map(|(hid, _)| Action::press(*hid))
            .collect::<Vec<_>>()
    };
    let mouse = MouseButton::ALL
        .into_iter()
        .map(Action::Click)
        .chain([Action::Wheel(1), Action::Wheel(-1)])
        .collect();
    vec![
        ("Básicas", presses(keycode::BASIC)),
        ("Modificadores", presses(&keycode::MODIFIERS)),
        ("Navegación y F", presses(keycode::NAVIGATION)),
        ("Numérico", presses(keycode::NUMPAD)),
        (
            "Multimedia",
            MEDIA
                .iter()
                .map(|(usage, _)| Action::Media(*usage))
                .collect(),
        ),
        ("Ratón", mouse),
        // La 1 borra toda la configuración. Está en Fn + Esc y no hace falta en más sitios.
        ("Teclado", (2..=22).map(Action::Function).collect()),
    ]
}

const MEDIA: &[(u16, &str)] = &[
    (0x00CD, "Reproducir"),
    (0x00B7, "Detener"),
    (0x00B6, "Anterior"),
    (0x00B5, "Siguiente"),
    (0x00E9, "Subir volumen"),
    (0x00EA, "Bajar volumen"),
    (0x00E2, "Silencio"),
    (0x0183, "Reproductor"),
    (0x018A, "Correo"),
    (0x0192, "Calculadora"),
    (0x0194, "Archivos"),
    (0x0223, "Navegador"),
    (0x0221, "Buscar"),
    (0x0224, "Página atrás"),
    (0x0225, "Página adelante"),
    (0x0227, "Recargar"),
    (0x022A, "Favoritos"),
];

/// Funciones 1 a 22 del firmware.
const FUNCTIONS: [&str; 22] = [
    "Restaurar fábrica",
    "Bluetooth 1",
    "Bluetooth 2",
    "Bluetooth 3",
    "Conectar 2.4 GHz",
    "Fila F",
    "Ver batería",
    "Modo Windows",
    "Modo Mac",
    "Modo Android",
    "Cambiar efecto",
    "Cambiar color",
    "Subir brillo",
    "Bajar brillo",
    "Luz más rápida",
    "Luz más lenta",
    "Apagar luz",
    "Alt + Tab",
    "Win + E",
    "Win + Tab",
    "Win + H",
    "Bloquear Win",
];
