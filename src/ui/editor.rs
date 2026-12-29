use std::collections::BTreeSet;

use super::listener::Listener;
use crate::model::{Action, Key, Layer, factory_action, key, keys};
use crate::session::Session;

/// Un aviso en la barra de abajo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    Info(String),
    Good(String),
    Error(String),
}

/// Lo que comparten las páginas: qué se edita y qué teclas están elegidas.
#[derive(Default)]
pub struct Editor {
    pub session: Session,
    pub selection: BTreeSet<u8>,
    pub listener: Listener,
    pub message: Option<Message>,
}

impl Editor {
    /// Las teclas elegidas, por orden de lectura en el teclado.
    pub fn selected(&self) -> Vec<&'static Key> {
        keys()
            .iter()
            .filter(|key| self.selection.contains(&key.index))
            .collect()
    }

    /// Si solo hay una tecla elegida, cuál.
    pub fn single(&self) -> Option<&'static Key> {
        match self.selection.len() {
            1 => self.selection.first().and_then(|index| key(*index)),
            _ => None,
        }
    }

    /// Lo que la tecla hace de verdad: si no tiene nada propio, lo de fábrica.
    pub fn effective(&self, layer: Layer, key: &Key) -> Action {
        match self.session.config.action(layer, key.index) {
            Action::Default => factory_action(layer, key),
            action => action,
        }
    }

    /// «Q» o «5 teclas».
    pub fn selection_name(&self) -> String {
        match self.selected().as_slice() {
            [] => "Ninguna tecla".to_owned(),
            [key] => key_name(key),
            several => format!("{} teclas", several.len()),
        }
    }

    pub fn fail(&mut self, error: &impl ToString) {
        self.message = Some(Message::Error(error.to_string()));
    }
}

/// El nombre impreso en la tecla.
pub fn key_name(key: &Key) -> String {
    Action::press(key.hid).name()
}
