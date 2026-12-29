/// La luz del teclado. Los efectos son los del firmware, por número.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Light {
    /// 0 es apagada y [`PER_KEY`], un color por tecla.
    pub effect: u8,
    pub color: [u8; 3],
    pub multicolor: bool,
    /// De 0 a 5, igual que la velocidad.
    pub brightness: u8,
    pub speed: u8,
    pub reversed: bool,
}

pub const PER_KEY: u8 = 20;
/// Así informa el teclado de que la luz está apagada.
const REPORTED_OFF: u8 = 21;

pub struct Effect {
    pub name: &'static str,
    pub speed: bool,
    pub direction: bool,
    pub color: bool,
}

const fn effect(name: &'static str, speed: bool, direction: bool, color: bool) -> Effect {
    Effect {
        name,
        speed,
        direction,
        color,
    }
}

/// Por su número. Qué ajustes admite cada uno lo dice el driver web.
pub const EFFECTS: [Effect; 21] = [
    effect("Apagada", false, false, false),
    effect("Fija", false, false, true),
    effect("Reactiva", true, false, true),
    effect("Apagar al pulsar", true, false, true),
    effect("Cielo estrellado", true, false, true),
    effect("Nevada", true, false, true),
    effect("Floración", true, false, false),
    effect("Respiración", true, false, true),
    effect("Espectro", true, false, false),
    effect("Manantial", true, false, true),
    effect("Cruce", true, true, true),
    effect("Deriva", true, true, true),
    effect("Sendero", true, true, true),
    effect("Onda al pulsar", true, false, true),
    effect("Doble toque", true, false, true),
    effect("Ondas", true, false, true),
    effect("Flujo", true, true, true),
    effect("Cumbres", true, false, true),
    effect("Lluvia", true, true, true),
    effect("Lanzadera", true, false, true),
    effect("Color por tecla", false, false, false),
];

pub fn effect_name(effect: u8) -> &'static str {
    EFFECTS
        .get(usize::from(effect))
        .map_or("Desconocido", |effect| effect.name)
}

impl Light {
    pub const MAX_LEVEL: u8 = 5;

    pub(super) const fn decode(raw: [u8; 12]) -> Self {
        Self {
            effect: match raw[0] {
                REPORTED_OFF => 0,
                // Así lo guarda hec; el firmware lo trata igual que el 20.
                0x80 => PER_KEY,
                effect => effect,
            },
            color: [raw[1], raw[2], raw[3]],
            multicolor: raw[8] != 0,
            brightness: raw[9],
            speed: raw[10],
            reversed: raw[11] != 0,
        }
    }

    pub(super) const fn encode(self, mut raw: [u8; 12]) -> [u8; 12] {
        raw[0] = self.effect;
        [raw[1], raw[2], raw[3]] = self.color;
        raw[8] = self.multicolor as u8;
        raw[9] = self.brightness;
        raw[10] = self.speed;
        raw[11] = self.reversed as u8;
        raw
    }

    /// Junta la luz activa con la guardada. El teclado informa del color guardado, fijo o no,
    /// como blanco multicolor; si el efecto es el que se guardó, el bueno es el guardado.
    pub fn merge(active: [u8; 12], stored: [u8; 12]) -> [u8; 12] {
        let (now, saved) = (Self::decode(active), Self::decode(stored));
        let merged = if stored != [0; 12] && saved.effect == now.effect && now.multicolor {
            Self {
                color: saved.color,
                multicolor: saved.multicolor,
                ..now
            }
        } else {
            now
        };
        merged.encode(active)
    }
}
