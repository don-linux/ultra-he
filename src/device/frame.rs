//! Las tramas del protocolo. Ver `docs/PROTOCOL.md`.
//!
//! El firmware no comprueba límites y detrás de las tablas hay código: una escritura
//! fuera de rango puede inutilizar el teclado. Por eso [`Frame`] solo se construye
//! aquí, y cada constructor comprueba que el rango cabe en su tabla.

use crate::error::{Error, Result};
use crate::model::Table;

const REQUEST: u8 = 0xAA;
const REPLY: u8 = 0x55;
const HEADER: usize = 8;
const TRAVEL_REPORT: u8 = 0xFB;
const CALIBRATION_START: u8 = 0x64;
const CALIBRATION_END: u8 = 0x65;

/// Dónde cae la copia guardada de la luz al leer desde la tabla de teclas.
const STORED_LIGHT_OFFSET: usize = 0x200;
pub const STORED_LIGHT_LEN: usize = 16;

const fn get_command(table: Table) -> u8 {
    match table {
        Table::Globals => 0x11,
        Table::Keys => 0x12,
        Table::Light => 0x13,
        Table::Colors => 0x14,
        Table::Macros => 0x15,
        Table::Fn => 0x16,
        Table::Actuation => 0x17,
        Table::Dks => 0x18,
    }
}

const fn set_command(table: Table) -> u8 {
    get_command(table) + 0x10
}

/// Una petición lista para enviar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    bytes: Vec<u8>,
    write: bool,
}

impl Frame {
    fn build(size: usize, command: u8, offset: usize, len: usize, data: &[u8]) -> Result<Self> {
        let refused = Error::OutOfTable { offset, len };
        if len > payload(size) || data.len() > len {
            return Err(refused);
        }
        let (Ok(short), Ok(position)) = (u8::try_from(len), u16::try_from(offset)) else {
            return Err(refused);
        };
        let mut bytes = vec![0; size];
        bytes[0] = REQUEST;
        bytes[1] = command;
        bytes[2] = short;
        bytes[3..5].copy_from_slice(&position.to_le_bytes());
        bytes[HEADER..HEADER + data.len()].copy_from_slice(data);
        Ok(Self {
            bytes,
            write: !data.is_empty(),
        })
    }

    pub fn identity(size: usize, offset: usize, len: usize) -> Result<Self> {
        if offset + len > super::IDENTITY_LEN {
            return Err(Error::OutOfTable { offset, len });
        }
        Self::build(size, 0x10, offset, len, &[])
    }

    pub fn read(size: usize, table: Table, offset: usize, len: usize) -> Result<Self> {
        if offset + len > table.size() {
            return Err(Error::OutOfTable { offset, len });
        }
        Self::build(size, get_command(table), offset, len, &[])
    }

    /// Lee la luz guardada en flash. La orden normal solo informa del efecto activo.
    pub fn read_stored_light(size: usize) -> Result<Self> {
        let command = get_command(Table::Keys);
        Self::build(size, command, STORED_LIGHT_OFFSET, STORED_LIGHT_LEN, &[])
    }

    pub fn write(size: usize, table: Table, offset: usize, data: &[u8]) -> Result<Self> {
        let len = data.len();
        if len == 0 || offset + len > table.size() {
            return Err(Error::OutOfTable { offset, len });
        }
        let mut frame = Self::build(size, set_command(table), offset, len, data)?;
        frame.bytes[6] = 1;
        Ok(frame)
    }

    pub fn calibration(size: usize, start: bool) -> Result<Self> {
        let command = if start {
            CALIBRATION_START
        } else {
            CALIBRATION_END
        };
        Self::build(size, command, 0, 0, &[])
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Los datos de `report` si contesta a esta petición. `None` si es de otra: una
    /// respuesta tardía o un aviso espontáneo.
    pub fn answer<'a>(&self, report: &'a [u8]) -> Option<&'a [u8]> {
        let len = usize::from(self.bytes[2]);
        let same = report.first() == Some(&REPLY) && report.get(1..5) == self.bytes.get(1..5);
        let data = report.get(HEADER..HEADER + len).filter(|_| same)?;
        // El teclado repite lo que recibió: si algo cambió por el camino, no vale.
        (!self.write || data == &self.bytes[HEADER..HEADER + len]).then_some(data)
    }
}

pub const fn payload(size: usize) -> usize {
    size - HEADER
}

/// Lo que el teclado cuenta de una tecla durante la calibración.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Travel {
    pub key: u8,
    pub done: bool,
    /// Centésimas de milímetro.
    pub depth: u16,
}

impl Travel {
    pub fn parse(report: &[u8]) -> Option<Self> {
        let [
            REPLY,
            TRAVEL_REPORT,
            key,
            done,
            _,
            _,
            _,
            _,
            _,
            _,
            low,
            high,
            ..,
        ] = *report
        else {
            return None;
        };
        Some(Self {
            key,
            done: done != 0,
            depth: u16::from_le_bytes([low, high]),
        })
    }
}
