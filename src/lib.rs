//! Lo que Ultra HE sabe del AULA MINI 60 HE PRO, sin la ventana.

#[cfg(not(target_os = "linux"))]
compile_error!("Ultra HE solo funciona en Linux");

pub mod device;
pub mod error;
pub mod model;
pub mod profile;
pub mod session;
pub mod storage;
pub mod ui;

pub use error::{Error, Result};
