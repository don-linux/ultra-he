//! La conexión con el teclado: buscarlo, preguntar y esperar la respuesta.

mod frame;
mod hidraw;
mod sync;

use std::ops::Range;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::model::{Identity, Table};

pub use frame::{Frame, Travel};
pub use hidraw::{Hidraw, find};
pub use sync::{Snapshot, read, read_used, write};

const IDENTITY_LEN: usize = 56;
const ATTEMPTS: usize = 3;
const ANSWER_TIME: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Cable,
    Receiver,
}

impl Link {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cable => "Cable",
            Self::Receiver => "Receptor 2.4 GHz",
        }
    }

    pub const fn frame_size(self) -> usize {
        match self {
            Self::Cable => 64,
            Self::Receiver => 32,
        }
    }
}

/// Por dónde viajan las tramas. Los tests ponen aquí un teclado simulado.
pub trait Transport {
    fn send(&mut self, frame: &Frame) -> Result<()>;
    /// El siguiente reporte, o `None` si no llega ninguno a tiempo.
    fn receive(&mut self, wait: Duration) -> Result<Option<Vec<u8>>>;
}

pub struct Keyboard<T> {
    link: Link,
    transport: T,
}

impl<T: Transport> Keyboard<T> {
    pub const fn new(link: Link, transport: T) -> Self {
        Self { link, transport }
    }

    pub const fn link(&self) -> Link {
        self.link
    }

    const fn size(&self) -> usize {
        self.link.frame_size()
    }

    fn ask(&mut self, frame: &Frame) -> Result<Vec<u8>> {
        // Una respuesta que llegó tarde a la petición anterior no vale para esta.
        while self.transport.receive(Duration::ZERO)?.is_some() {}
        for _ in 0..ATTEMPTS {
            self.transport.send(frame)?;
            let limit = Instant::now() + ANSWER_TIME;
            while let Some(wait) = limit.checked_duration_since(Instant::now()) {
                let Some(report) = self.transport.receive(wait)? else {
                    break;
                };
                if let Some(data) = frame.answer(&report) {
                    return Ok(data.to_vec());
                }
            }
        }
        Err(Error::Timeout)
    }

    fn identity(&mut self) -> Result<Identity> {
        let size = self.size();
        let step = frame::payload(size);
        let mut bytes = Vec::with_capacity(IDENTITY_LEN);
        while bytes.len() < IDENTITY_LEN {
            let len = step.min(IDENTITY_LEN - bytes.len());
            bytes.extend(self.ask(&Frame::identity(size, bytes.len(), len)?)?);
        }
        Ok(Identity::parse(&bytes, self.link == Link::Receiver))
    }

    fn read_range(
        &mut self,
        table: Table,
        range: Range<usize>,
        progress: &mut dyn FnMut(usize),
    ) -> Result<Vec<u8>> {
        let size = self.size();
        let step = frame::payload(size);
        let mut bytes = Vec::with_capacity(range.len());
        while bytes.len() < range.len() {
            let piece = step.min(range.len() - bytes.len());
            let request = Frame::read(size, table, range.start + bytes.len(), piece)?;
            bytes.extend(self.ask(&request)?);
            progress(bytes.len());
        }
        Ok(bytes)
    }

    fn stored_light(&mut self) -> Result<Vec<u8>> {
        self.ask(&Frame::read_stored_light(self.size())?)
    }

    fn write_piece(&mut self, table: Table, offset: usize, data: &[u8]) -> Result<()> {
        self.ask(&Frame::write(self.size(), table, offset, data)?)
            .map(drop)
    }

    /// Empieza a calibrar. El teclado deja de escribir hasta que [`Calibration`] termina.
    pub fn calibrate(&mut self) -> Result<Calibration<'_, T>> {
        let start = Frame::calibration(self.size(), true)?;
        // Antes de preguntar: si se pierde la respuesta, el teclado ya puede haber empezado.
        // Terminar sin haber empezado solo guarda la calibración que está en uso.
        let calibration = Calibration {
            keyboard: self,
            open: true,
        };
        calibration.keyboard.ask(&start)?;
        Ok(calibration)
    }
}

/// Una calibración en marcha. Al soltarla se cierra sola, aunque haya un error de por medio:
/// si no, el teclado se quedaría sin escribir.
pub struct Calibration<'a, T: Transport> {
    keyboard: &'a mut Keyboard<T>,
    open: bool,
}

impl<T: Transport> Calibration<'_, T> {
    pub fn next(&mut self, wait: Duration) -> Result<Option<Travel>> {
        let report = self.keyboard.transport.receive(wait)?;
        Ok(report.as_deref().and_then(Travel::parse))
    }

    pub fn finish(mut self) -> Result<()> {
        self.close()
    }

    fn close(&mut self) -> Result<()> {
        let end = Frame::calibration(self.keyboard.size(), false)?;
        self.keyboard.ask(&end)?;
        self.open = false;
        Ok(())
    }
}

impl<T: Transport> Drop for Calibration<'_, T> {
    fn drop(&mut self) {
        if self.open {
            // Ya se está saliendo por otro error; este no añade nada.
            drop(self.close());
        }
    }
}
