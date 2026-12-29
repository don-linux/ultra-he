use std::ffi::CString;
use std::time::Duration;

use hidapi::{HidApi, HidDevice};

use super::{Frame, Keyboard, Link, Transport};
use crate::error::{Error, Result};

const VENDOR: u16 = 0x0C45;
const CABLE: u16 = 0x80A2;
const RECEIVER: u16 = 0xFEFE;
const OTHER_REVISION: u16 = 0x80B2;
const USAGE: u16 = 0x61;
/// Otros teclados comparten los mismos PID.
const PRODUCT: &str = "MINI 60 HE PRO";

pub struct Hidraw(HidDevice);

fn link_error(error: &hidapi::HidError) -> Error {
    Error::Link(error.to_string())
}

fn classify(pid: u16, page: u16, usage: u16, product: &str) -> Option<Link> {
    if usage != USAGE || !product.to_uppercase().contains(PRODUCT) {
        return None;
    }
    match (pid, page) {
        (CABLE, 0xFF68) => Some(Link::Cable),
        (RECEIVER, 0xFF60) => Some(Link::Receiver),
        _ => None,
    }
}

/// El teclado enchufado. Si está por los dos lados, gana el cable.
fn locate(api: &HidApi) -> Result<(Link, CString)> {
    let mut found: Option<(Link, CString)> = None;
    let mut other = false;
    for info in api.device_list().filter(|info| info.vendor_id() == VENDOR) {
        other |= info.product_id() == OTHER_REVISION;
        let product = info.product_string().unwrap_or_default();
        let Some(link) = classify(info.product_id(), info.usage_page(), info.usage(), product)
        else {
            continue;
        };
        if link == Link::Cable || found.is_none() {
            found = Some((link, info.path().to_owned()));
        }
    }
    found.ok_or(if other {
        Error::UnknownRevision
    } else {
        Error::NoKeyboard
    })
}

/// Dice por dónde está conectado, sin abrirlo.
pub fn find() -> Result<Link> {
    let api = HidApi::new().map_err(|error| link_error(&error))?;
    locate(&api).map(|(link, _)| link)
}

impl Keyboard<Hidraw> {
    pub fn open() -> Result<Self> {
        let api = HidApi::new().map_err(|error| link_error(&error))?;
        let (link, path) = locate(&api)?;
        let node = path.to_string_lossy().into_owned();
        let device = api.open_path(&path).map_err(|error| {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(node)
            {
                Err(cause) if cause.kind() == std::io::ErrorKind::PermissionDenied => {
                    Error::NoPermission
                }
                _ => link_error(&error),
            }
        })?;
        Ok(Self::new(link, Hidraw(device)))
    }
}

impl Transport for Hidraw {
    fn send(&mut self, frame: &Frame) -> Result<()> {
        // hidraw espera el número de reporte delante; este teclado usa el 0.
        let mut report = Vec::with_capacity(frame.bytes().len() + 1);
        report.push(0);
        report.extend_from_slice(frame.bytes());
        self.0
            .write(&report)
            .map(drop)
            .map_err(|error| link_error(&error))
    }

    fn receive(&mut self, wait: Duration) -> Result<Option<Vec<u8>>> {
        let mut report = [0; 64];
        // Por debajo de un milisegundo, 0 significaría no esperar nada.
        let wait = if wait.is_zero() {
            0
        } else {
            i32::try_from(wait.as_millis()).unwrap_or(i32::MAX).max(1)
        };
        let len = self
            .0
            .read_timeout(&mut report, wait)
            .map_err(|error| link_error(&error))?;
        Ok((len > 0).then(|| report[..len].to_vec()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_keyboard_is_accepted() {
        for (pid, page, usage, product, expected) in [
            (CABLE, 0xFF68, 0x61, "MINI 60 HE PRO", Some(Link::Cable)),
            (
                RECEIVER,
                0xFF60,
                0x61,
                "MINI 60 HE PRO Dongle",
                Some(Link::Receiver),
            ),
            // Mismo PID, otro teclado.
            (CABLE, 0xFF68, 0x61, "K87", None),
            (RECEIVER, 0xFF60, 0x61, "F68 PRO 2.4G", None),
            // Este teclado, pero la interfaz por la que se escribe.
            (CABLE, 0x0001, 0x06, "MINI 60 HE PRO", None),
            (OTHER_REVISION, 0xFF68, 0x61, "MINI 60 HE PRO", None),
        ] {
            assert_eq!(
                classify(pid, page, usage, product),
                expected,
                "{product} {pid:04X}"
            );
        }
    }
}
