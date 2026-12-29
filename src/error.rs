use std::fmt;

/// Lo que puede salir mal. El texto se enseña tal cual en la ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No hay un MINI 60 HE PRO enchufado.
    NoKeyboard,
    /// Está, pero esta sesión no puede abrirlo.
    NoPermission,
    /// Es la revisión `80B2`, que nadie ha comprobado.
    UnknownRevision,
    /// El sistema devolvió un error al hablar con el teclado.
    Link(String),
    /// El teclado no contestó.
    Timeout,
    /// Una lectura o escritura que se sale de su tabla. Nunca llega al teclado.
    OutOfTable { offset: usize, len: usize },
    /// Lo que quedó en el teclado no es lo que se escribió.
    NotSaved(&'static str),
    /// Un valor que el teclado no admite.
    Invalid(String),
    /// Un archivo que no se puede leer, guardar o entender.
    File(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoKeyboard => f.write_str("No hay un MINI 60 HE PRO conectado."),
            Self::NoPermission => f.write_str(
                "El teclado está conectado, pero falta permiso para abrirlo. Instala el paquete de Ultra HE o su regla udev y vuelve a enchufarlo.",
            ),
            Self::UnknownRevision => f.write_str(
                "Esta revisión del teclado (80B2) no está comprobada, así que Ultra HE no la abre.",
            ),
            Self::Link(detail) => write!(f, "Se perdió la conexión con el teclado: {detail}"),
            Self::Timeout => f.write_str("El teclado no respondió. Vuelve a intentarlo."),
            Self::OutOfTable { offset, len } => {
                write!(f, "Operación rechazada: {len} bytes en {offset} se salen de la tabla.")
            }
            Self::NotSaved(table) => {
                write!(f, "El teclado no guardó bien {table}. Vuelve a escribir.")
            }
            Self::Invalid(detail) | Self::File(detail) => f.write_str(detail),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
