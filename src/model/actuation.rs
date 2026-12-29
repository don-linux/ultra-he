//! Punto de actuación, Rapid Trigger y switch de cada tecla. Todo en centésimas de mm.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actuation {
    pub axis: u8,
    pub flags: u8,
    /// 0 es [`FACTORY_TRIP`].
    pub trip: u16,
    /// Sensibilidad de Rapid Trigger al pulsar; 0 lo apaga.
    pub press: u16,
    pub release: u16,
}

/// Lo que el firmware usa cuando la tabla dice 0. hec enseña 1.20.
pub const FACTORY_TRIP: u16 = 150;
/// Por encima de este punto ninguna tecla se activa.
pub const MIN_TRIP: u16 = 20;
const FULL_TRAVEL: u8 = 1;

impl Actuation {
    pub(super) const fn decode(raw: [u8; 8]) -> Self {
        Self {
            axis: raw[0],
            flags: raw[1],
            trip: u16::from_le_bytes([raw[2], raw[3]]),
            press: u16::from_le_bytes([raw[4], raw[5]]),
            release: u16::from_le_bytes([raw[6], raw[7]]),
        }
    }

    pub(super) const fn encode(self) -> [u8; 8] {
        let [trip, trip_high] = self.trip.to_le_bytes();
        let [press, press_high] = self.press.to_le_bytes();
        let [release, release_high] = self.release.to_le_bytes();
        [
            self.axis,
            self.flags,
            trip,
            trip_high,
            press,
            press_high,
            release,
            release_high,
        ]
    }

    pub const fn effective_trip(self) -> u16 {
        if self.trip == 0 {
            FACTORY_TRIP
        } else {
            self.trip
        }
    }

    pub const fn rapid(self) -> bool {
        self.press != 0
    }

    /// Rapid Trigger también por encima del punto de actuación.
    pub const fn full_travel(self) -> bool {
        self.flags & FULL_TRAVEL != 0
    }

    pub const fn set_full_travel(&mut self, on: bool) {
        self.flags = if on {
            self.flags | FULL_TRAVEL
        } else {
            self.flags & !FULL_TRAVEL
        };
    }

    /// Baja lo que pase del recorrido `max`.
    #[must_use]
    pub fn clamped(self, max: u16) -> Self {
        Self {
            trip: self.trip.min(max),
            press: self.press.min(max),
            release: self.release.min(max),
            ..self
        }
    }
}

/// El switch puesto en una tecla. El firmware elige con él la curva del sensor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// El que el teclado traía.
    Factory,
    Axis(u8),
    /// Para el teclado es un Jade Pro; Ultra HE recuerda aparte que recorre menos.
    JadeUltra,
}

impl Switch {
    /// En el orden en que se ofrecen.
    pub const ALL: [Self; 10] = [
        Self::Factory,
        Self::JadeUltra,
        Self::Axis(2),
        Self::Axis(3),
        Self::Axis(1),
        Self::Axis(4),
        Self::Axis(5),
        Self::Axis(6),
        Self::Axis(7),
        Self::Axis(8),
    ];

    pub const fn axis(self) -> u8 {
        match self {
            Self::Factory => 0,
            Self::Axis(axis) => axis,
            Self::JadeUltra => 2,
        }
    }

    /// Recorrido útil. Los topes de los ejes son del firmware; el de Jade Ultra, del switch.
    pub const fn travel(self) -> u16 {
        match self {
            Self::JadeUltra => 320,
            Self::Axis(1..=3) => 330,
            Self::Factory | Self::Axis(_) => 340,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Factory => "El de fábrica",
            Self::JadeUltra => "Jade Ultra",
            Self::Axis(1) => "Madera gris",
            Self::Axis(2) => "Jade Pro",
            Self::Axis(3) => "Magneto",
            Self::Axis(4) => "Emperador negro",
            Self::Axis(5) => "Nube espiritual",
            Self::Axis(6) => "Nube de humo",
            Self::Axis(7) => "Nube de viento",
            Self::Axis(8) => "Nube de hielo",
            Self::Axis(_) => "Desconocido",
        }
    }
}

/// El switch de fábrica según el modelo que informa el teclado.
pub const fn factory_switch(model: u8) -> Switch {
    if model == 15 {
        Switch::Axis(6)
    } else {
        Switch::Axis(7)
    }
}
