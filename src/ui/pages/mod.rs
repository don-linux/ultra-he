//! Una página por sección de la ventana.

pub mod actuation;
mod advanced;
mod calibration;
mod keys;
pub mod light;
mod macros;
pub mod system;

pub use advanced::AdvancedPage;
pub use calibration::CalibrationPage;
pub use keys::KeysPage;
pub use macros::MacrosPage;
