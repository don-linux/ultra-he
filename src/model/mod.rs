//! La configuración del teclado: los bytes de sus tablas y cómo leerlos.
//!
//! Los bytes son la única verdad. Cada módulo traduce un registro a un tipo y de vuelta,
//! y solo cambia los bytes que entiende: lo que Ultra HE no conoce se queda como estaba.

mod action;
mod actuation;
mod config;
mod dks;
mod edits;
mod keycode;
mod layout;
mod light;
mod macros;
mod settings;

pub use action::{Action, MouseButton, Repeat, Socd, modifiers_name, palette};
pub use actuation::{Actuation, FACTORY_TRIP, MIN_TRIP, Switch, factory_switch};
pub use config::{Config, Layer};
pub use dks::{Dks, DksAction, Stage};
pub use edits::Edits;
pub use keycode::{hid_name, modifier_bit};
pub use layout::{COLUMNS, FN_KEY, Key, ROWS, factory_action, key, keys, without_factory_fn};
pub use light::{EFFECTS, Light, PER_KEY, effect_name};
pub use macros::{Input, MACRO_BYTES, MACROS, Macro, MacroEvent, macro_bytes, macros_end};
pub use settings::{MAX_DEAD_ZONE, RATES, Settings};

/// Una tabla del teclado. `size` es el límite que ninguna lectura ni escritura pasa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Table {
    Globals,
    Keys,
    Light,
    Colors,
    Macros,
    Fn,
    Actuation,
    Dks,
}

impl Table {
    /// En el orden en que se escriben: primero lo que otras tablas nombran, y al final
    /// los ajustes generales y la luz, que se aplican en cuanto llegan.
    pub const ALL: [Self; 8] = [
        Self::Macros,
        Self::Dks,
        Self::Actuation,
        Self::Keys,
        Self::Fn,
        Self::Colors,
        Self::Light,
        Self::Globals,
    ];

    pub const fn size(self) -> usize {
        match self {
            Self::Globals => 16,
            // El firmware no usa los cuatro bytes siguientes.
            Self::Light => 12,
            Self::Keys | Self::Colors | Self::Fn => 512,
            Self::Actuation | Self::Dks => 1024,
            Self::Macros => 4608,
        }
    }

    /// Lo mínimo que cambia junto. El índice de macros y sus cuerpos dependen uno de otro.
    pub const fn record(self) -> usize {
        match self {
            Self::Globals | Self::Light => 1,
            Self::Keys | Self::Colors | Self::Fn => 4,
            Self::Actuation => 8,
            Self::Dks => 16,
            Self::Macros => self.size(),
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Globals => "los ajustes generales",
            Self::Keys => "las teclas",
            Self::Light => "la luz",
            Self::Colors => "los colores por tecla",
            Self::Macros => "las macros",
            Self::Fn => "la capa Fn",
            Self::Actuation => "la actuación",
            Self::Dks => "las ranuras DKS",
        }
    }
}

/// Lo que el teclado dice de sí mismo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub firmware: String,
    /// Solo llega por el receptor: por cable, ese byte es del número de serie.
    pub battery: Option<u8>,
    pub switch_model: u8,
}

impl Identity {
    pub fn parse(bytes: &[u8], wireless: bool) -> Self {
        let byte = |at: usize| bytes.get(at).copied().unwrap_or_default();
        Self {
            firmware: format!("{:x}.{:02x}", byte(9), byte(8)),
            battery: wireless.then(|| byte(17)),
            switch_model: byte(20),
        }
    }
}
