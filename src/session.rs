//! La configuración que se está editando y su relación con la que hay en el teclado.

use std::collections::BTreeSet;

use crate::device::Snapshot;
use crate::error::Result;
use crate::model::{Action, Config, Edits, FN_KEY, Key, Layer, Switch, factory_action, keys};
use crate::profile::{self, Profile};

#[derive(Default)]
pub struct Session {
    saved: Option<Snapshot>,
    pub config: Config,
    /// Teclas con un Gateron Jade Ultra. El teclado solo sabe que son del tipo 2.
    pub jade_ultra: BTreeSet<u8>,
    /// Lo que trajo un archivo abierto antes de leer ningún teclado. Se escribe entero:
    /// todavía no se sabe qué parte es distinta.
    opened: Edits,
}

impl Session {
    /// Lo último que se sabe del teclado.
    pub const fn saved(&self) -> Option<&Snapshot> {
        self.saved.as_ref()
    }

    /// Lo que falta por escribir.
    pub fn edits(&self) -> Edits {
        if let Some(saved) = &self.saved {
            return Edits::between(&saved.config, &self.config);
        }
        let mut edits = self.opened.refreshed(&self.config);
        edits.append(Edits::between(&Config::default(), &self.config));
        edits
    }

    /// El teclado se acaba de leer. Con `keep`, los cambios pendientes se conservan encima.
    pub fn loaded(&mut self, snapshot: Snapshot, keep: bool) -> Result<()> {
        let edits = if keep { self.edits() } else { Edits::default() };
        self.config = snapshot.config.clone();
        self.saved = Some(snapshot);
        self.opened = Edits::default();
        edits.apply(&mut self.config)
    }

    /// Vuelve a lo que hay en el teclado.
    pub fn discard(&mut self) {
        self.config = self
            .saved
            .as_ref()
            .map_or_default(|saved| saved.config.clone());
        self.opened = Edits::default();
    }

    /// Pone encima lo que trae un archivo. No llega al teclado hasta que se escribe.
    pub fn open(&mut self, profile: Profile) -> Result<()> {
        profile.edits.apply(&mut self.config)?;
        if self.saved.is_none() {
            self.opened.append(profile.edits);
        }
        if let Some(jade_ultra) = profile.jade_ultra {
            self.jade_ultra = jade_ultra;
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String> {
        let firmware = self
            .saved
            .as_ref()
            .map_or("", |saved| &saved.identity.firmware);
        profile::to_json(&self.config, &self.jade_ultra, firmware)
    }

    pub fn switch(&self, key: u8) -> Switch {
        match self.config.actuation(key).axis {
            0 => Switch::Factory,
            2 if self.jade_ultra.contains(&key) => Switch::JadeUltra,
            axis => Switch::Axis(axis),
        }
    }

    /// Cambia el switch y baja al recorrido nuevo los valores que ya no caben.
    pub fn set_switch(&mut self, key: u8, switch: Switch) {
        let mut actuation = self.config.actuation(key).clamped(switch.travel());
        actuation.axis = switch.axis();
        self.config.set_actuation(key, actuation);
        if switch == Switch::JadeUltra {
            self.jade_ultra.insert(key);
        } else {
            self.jade_ultra.remove(&key);
        }
    }

    /// Asigna una acción a una tecla. Si formaba pareja con otra, la pareja se deshace.
    pub fn assign(&mut self, layer: Layer, key: &Key, action: Action) {
        let config = &mut self.config;
        // Lo que ya hace de fábrica se guarda vacío: así no gasta una escritura.
        let action = if action == factory_action(layer, key) {
            Action::Default
        } else {
            action
        };
        // Con otra cosa en la tecla Fn, el teclado se queda sin capa Fn.
        if key.index == FN_KEY && action != Action::Default {
            return;
        }
        let old = config.action(layer, key.index);
        if old != action && matches!(old, Action::Socd { .. } | Action::Snap { .. }) {
            for other in keys() {
                if config.action(layer, other.index) == old {
                    config.set_action(layer, other.index, Action::Default);
                }
            }
        }
        config.set_action(layer, key.index, action);
    }

    /// Une dos teclas con una acción de pareja, que se guarda igual en las dos.
    /// La tecla Fn no se puede cambiar, así que con ella no hay pareja.
    pub fn pair(&mut self, keys: [&Key; 2], action: Action) {
        if keys.iter().any(|key| key.index == FN_KEY) {
            return;
        }
        for key in keys {
            self.assign(Layer::Base, key, Action::Default);
        }
        for key in keys {
            self.assign(Layer::Base, key, action);
        }
    }

    /// hec deja modificadores que el teclado no entiende. Los corrige y dice cuántos eran.
    pub fn repair(&mut self) -> usize {
        let mut repaired = 0;
        for layer in [Layer::Base, Layer::Fn] {
            for key in keys() {
                if let Some(action) = self.config.action(layer, key.index).repaired() {
                    self.config.set_action(layer, key.index, action);
                    repaired += 1;
                }
            }
        }
        repaired
    }
}
