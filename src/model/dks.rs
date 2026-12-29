/// Una ranura DKS: hasta cuatro acciones que se disparan en cuatro puntos del recorrido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dks {
    /// Décimas de milímetro: al bajar, al llegar al fondo, al empezar a subir y al soltar.
    pub points: [u8; 4],
    pub actions: [DksAction; 4],
    stages: [u8; 4],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DksAction {
    pub mods: u8,
    pub hid: u8,
}

/// Lo que una acción hace al pasar por un punto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Nothing,
    Tap,
    /// Sigue pulsada hasta el punto siguiente.
    Hold,
}

impl Stage {
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Nothing => Self::Tap,
            Self::Tap => Self::Hold,
            Self::Hold => Self::Nothing,
        }
    }
}

impl Dks {
    pub const SLOTS: u8 = 64;
    pub const POINT_NAMES: [&'static str; 4] = ["Al bajar", "Al fondo", "Al subir", "Al soltar"];

    /// Una ranura sin acciones, con los puntos que propone el driver web.
    pub const fn blank() -> Self {
        Self {
            points: [16, 30, 30, 16],
            actions: [DksAction { mods: 0, hid: 0 }; 4],
            stages: [0; 4],
        }
    }

    pub(super) fn decode(raw: [u8; 16]) -> Self {
        let action = |at: usize| DksAction {
            mods: raw[at],
            hid: raw[at + 1],
        };
        Self {
            points: [raw[0], raw[1], raw[2], raw[3]],
            actions: [action(4), action(6), action(8), action(10)],
            stages: [raw[12], raw[13], raw[14], raw[15]],
        }
    }

    pub(super) const fn encode(self) -> [u8; 16] {
        let [a, b, c, d] = self.actions;
        let [p0, p1, p2, p3] = self.points;
        let [s0, s1, s2, s3] = self.stages;
        [
            p0, p1, p2, p3, a.mods, a.hid, b.mods, b.hid, c.mods, c.hid, d.mods, d.hid, s0, s1, s2,
            s3,
        ]
    }

    pub const fn stage(&self, action: usize, point: usize) -> Stage {
        let mask = self.stages[point];
        if mask & (0x10 << action) != 0 {
            Stage::Hold
        } else if mask & (1 << action) != 0 {
            Stage::Tap
        } else {
            Stage::Nothing
        }
    }

    pub const fn set_stage(&mut self, action: usize, point: usize, stage: Stage) {
        let clean = self.stages[point] & !(0x11 << action);
        self.stages[point] = match stage {
            Stage::Nothing => clean,
            Stage::Tap => clean | 1 << action,
            Stage::Hold => clean | 0x10 << action,
        };
    }
}
