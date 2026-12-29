use super::{Config, Table};
use crate::error::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Patch {
    table: Table,
    start: usize,
    bytes: Vec<u8>,
}

/// Lo que cambia de una configuración a otra. Se puede aplicar sobre una tercera: así, lo
/// que se cambió en el teclado con Fn mientras tanto no se pierde al escribir.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Edits(Vec<Patch>);

impl Edits {
    pub fn between(old: &Config, new: &Config) -> Self {
        let mut patches = Vec::new();
        for table in Table::ALL {
            let size = table.record();
            let records = old
                .bytes(table)
                .chunks(size)
                .zip(new.bytes(table).chunks(size));
            for (index, (before, after)) in records.enumerate() {
                if before != after {
                    patches.push(Patch {
                        table,
                        start: index * size,
                        bytes: after.to_vec(),
                    });
                }
            }
        }
        Self(patches)
    }

    /// Añade un tramo entero, cambie o no.
    pub fn push(&mut self, table: Table, start: usize, bytes: Vec<u8>) {
        self.0.push(Patch {
            table,
            start,
            bytes,
        });
    }

    pub fn append(&mut self, mut later: Self) {
        self.0.append(&mut later.0);
    }

    /// Los mismos tramos, con los bytes que `config` tiene ahora.
    #[must_use]
    pub fn refreshed(&self, config: &Config) -> Self {
        let refresh = |patch: &Patch| Patch {
            bytes: config.bytes(patch.table)[patch.start..][..patch.bytes.len()].to_vec(),
            ..*patch
        };
        Self(self.0.iter().map(refresh).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Cuántos registros cambian en cada tabla.
    pub fn count(&self) -> Vec<(Table, usize)> {
        Table::ALL
            .into_iter()
            .map(|table| (table, self.0.iter().filter(|p| p.table == table).count()))
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    pub fn tables(&self) -> impl Iterator<Item = Table> {
        self.count().into_iter().map(|(table, _)| table)
    }

    pub fn apply(&self, config: &mut Config) -> Result<()> {
        self.0
            .iter()
            .try_for_each(|patch| config.put(patch.table, patch.start, &patch.bytes))
    }
}
