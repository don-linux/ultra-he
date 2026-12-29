use super::{Action, Actuation, Dks, Light, Macro, Settings, Table, macros};
use crate::error::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Base,
    Fn,
}

impl Layer {
    pub const fn table(self) -> Table {
        match self {
            Self::Base => Table::Keys,
            Self::Fn => Table::Fn,
        }
    }
}

/// Todas las tablas del teclado, tal como están en su memoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config([Vec<u8>; Table::ALL.len()]);

impl Default for Config {
    /// Todo a cero: cada tecla hace lo que trae de fábrica.
    fn default() -> Self {
        let mut tables: [Vec<u8>; Table::ALL.len()] = Default::default();
        for table in Table::ALL {
            tables[table as usize] = vec![0; table.size()];
        }
        Self(tables)
    }
}

impl Config {
    pub fn bytes(&self, table: Table) -> &[u8] {
        &self.0[table as usize]
    }

    pub fn put(&mut self, table: Table, start: usize, bytes: &[u8]) -> Result<()> {
        let refused = Error::OutOfTable {
            offset: start,
            len: bytes.len(),
        };
        self.0[table as usize]
            .get_mut(start..start + bytes.len())
            .ok_or(refused)?
            .copy_from_slice(bytes);
        Ok(())
    }

    fn record<const N: usize>(&self, table: Table, index: u8) -> [u8; N] {
        self.bytes(table)
            .as_chunks()
            .0
            .get(usize::from(index))
            .copied()
            .unwrap_or([0; N])
    }

    fn set_record<const N: usize>(&mut self, table: Table, index: u8, record: [u8; N]) {
        if let Some(place) = self.0[table as usize]
            .as_chunks_mut()
            .0
            .get_mut(usize::from(index))
        {
            *place = record;
        }
    }

    pub fn action(&self, layer: Layer, key: u8) -> Action {
        Action::decode(self.record(layer.table(), key))
    }

    pub fn set_action(&mut self, layer: Layer, key: u8, action: Action) {
        self.set_record(layer.table(), key, action.encode());
    }

    pub fn actuation(&self, key: u8) -> Actuation {
        Actuation::decode(self.record(Table::Actuation, key))
    }

    pub fn set_actuation(&mut self, key: u8, actuation: Actuation) {
        self.set_record(Table::Actuation, key, actuation.encode());
    }

    pub fn dks(&self, slot: u8) -> Dks {
        Dks::decode(self.record(Table::Dks, slot))
    }

    pub fn set_dks(&mut self, slot: u8, dks: Dks) {
        self.set_record(Table::Dks, slot, dks.encode());
    }

    /// La primera ranura DKS que ninguna tecla usa.
    pub fn free_dks_slot(&self) -> Option<u8> {
        let used: Vec<u8> = (0..128)
            .filter_map(|key| match self.action(Layer::Base, key) {
                Action::Dks(slot) => Some(slot),
                _ => None,
            })
            .collect();
        (0..Dks::SLOTS).find(|slot| !used.contains(slot))
    }

    pub fn color(&self, key: u8) -> [u8; 3] {
        let [_, red, green, blue] = self.record(Table::Colors, key);
        [red, green, blue]
    }

    pub fn set_color(&mut self, key: u8, [red, green, blue]: [u8; 3]) {
        self.set_record(Table::Colors, key, [key, red, green, blue]);
    }

    pub fn light(&self) -> Light {
        Light::decode(self.record(Table::Light, 0))
    }

    pub fn set_light(&mut self, light: Light) {
        let bytes = light.encode(self.record(Table::Light, 0));
        self.set_record(Table::Light, 0, bytes);
    }

    pub fn settings(&self) -> Settings {
        Settings::decode(self.record(Table::Globals, 0))
    }

    pub fn set_settings(&mut self, settings: Settings) {
        let bytes = settings.encode(self.record(Table::Globals, 0));
        self.set_record(Table::Globals, 0, bytes);
    }

    /// Las cien macros. Una dañada sale vacía: el teclado tampoco puede reproducirla.
    pub fn macros(&self) -> Vec<Macro> {
        macros::decode(self.bytes(Table::Macros))
    }

    pub fn set_macros(&mut self, macros: &[Macro]) -> Result<()> {
        self.0[Table::Macros as usize] = macros::encode(macros)?;
        Ok(())
    }
}
