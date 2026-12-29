/// Los ajustes generales que el firmware 1.55 atiende.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// Minutos sin usar, sin cable, hasta que se duerme. 0 es nunca.
    pub sleep_minutes: u8,
    /// Un valor de [`RATES`].
    pub rate: u8,
    /// Centésimas de milímetro, hasta [`MAX_DEAD_ZONE`].
    pub top_dead: u8,
    pub bottom_dead: u8,
    pub stability: bool,
    pub auto_calibration: bool,
    /// Solo una tecla despierta al teclado, en lugar de cualquiera.
    pub single_key_wake: bool,
}

pub const MAX_DEAD_ZONE: u8 = 50;

/// El 1 no está aquí a propósito: el firmware no lo implementa y dejaría de enviar teclas.
pub const RATES: [(u8, &str); 5] = [
    (2, "500 Hz"),
    (3, "1 kHz"),
    (4, "2 kHz"),
    (5, "4 kHz"),
    (6, "8 kHz"),
];

impl Settings {
    pub(super) const fn decode(raw: [u8; 16]) -> Self {
        Self {
            sleep_minutes: raw[3],
            rate: if raw[5] == 0 { 6 } else { raw[5] },
            top_dead: raw[8],
            bottom_dead: raw[9],
            stability: raw[11] != 0,
            auto_calibration: raw[14] != 0,
            single_key_wake: raw[15] != 0,
        }
    }

    pub(super) const fn encode(self, mut raw: [u8; 16]) -> [u8; 16] {
        raw[3] = self.sleep_minutes;
        raw[5] = self.rate;
        raw[8] = self.top_dead;
        raw[9] = self.bottom_dead;
        raw[11] = self.stability as u8;
        raw[14] = self.auto_calibration as u8;
        raw[15] = self.single_key_wake as u8;
        raw
    }
}
