//! Los archivos que Ultra HE abre: el suyo, que sirve de perfil y de respaldo, y los perfiles
//! que exporta el driver web de AULA. Ver `docs/PROFILES.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};
use crate::model::{
    Action, Config, Edits, Layer, Light, MAX_DEAD_ZONE, PER_KEY, RATES, Switch, Table, keys,
    without_factory_fn,
};

const FORMAT: &str = "ultra-he";
const VERSION: u32 = 3;
/// Los `productId` de hec: el del teclado y el de su receptor.
const PRODUCTS: [u64; 2] = [0x80A2, 0xFEFE];
const KEYBOARD: &str = "MINI 60 HE PRO";

/// Lo que trae un archivo abierto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub edits: Edits,
    /// Las teclas con Jade Ultra, si el archivo lo dice.
    pub jade_ultra: Option<BTreeSet<u8>>,
}

#[derive(Serialize, Deserialize)]
struct File {
    format: String,
    version: u32,
    #[serde(default)]
    firmware: String,
    /// Para leerlo una persona. Ultra HE lo escribe y no lo mira.
    #[serde(default, skip_deserializing)]
    summary: Vec<String>,
    #[serde(default)]
    jade_ultra: BTreeSet<u8>,
    /// En hexadecimal, sin los ceros del final.
    tables: BTreeMap<String, String>,
}

const fn table_key(table: Table) -> &'static str {
    match table {
        Table::Globals => "globals",
        Table::Keys => "keys",
        Table::Light => "light",
        Table::Colors => "colors",
        Table::Macros => "macros",
        Table::Fn => "fn",
        Table::Actuation => "actuation",
        Table::Dks => "dks",
    }
}

fn to_hex(bytes: &[u8]) -> String {
    let used = bytes
        .iter()
        .rposition(|byte| *byte != 0)
        .map_or(0, |last| last + 1);
    let mut text = String::with_capacity(used * 2);
    for byte in &bytes[..used] {
        // Escribir en un `String` no puede fallar.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let (pairs, []) = text.as_bytes().as_chunks::<2>() else {
        return None;
    };
    pairs
        .iter()
        .map(|pair| u8::from_str_radix(str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// Una línea por tecla cambiada.
fn summary(config: &Config, jade_ultra: &BTreeSet<u8>) -> Vec<String> {
    let mut lines = Vec::new();
    for key in keys() {
        let actuation = config.actuation(key.index);
        let mut parts = Vec::new();
        for (layer, name) in [(Layer::Base, "normal"), (Layer::Fn, "con Fn")] {
            let action = config.action(layer, key.index);
            if action != Action::Default {
                parts.push(format!("{name} «{}»", action.name()));
            }
        }
        if actuation.trip != 0 {
            parts.push(format!(
                "actúa a {:.2} mm",
                f32::from(actuation.trip) / 100.0
            ));
        }
        if actuation.rapid() {
            parts.push("Rapid Trigger".to_owned());
        }
        if actuation.axis != 0 {
            let switch = if jade_ultra.contains(&key.index) {
                Switch::JadeUltra
            } else {
                Switch::Axis(actuation.axis)
            };
            parts.push(format!("switch {}", switch.name()));
        }
        if !parts.is_empty() {
            let name = Action::press(key.hid).name();
            lines.push(format!("{name}: {}", parts.join(", ")));
        }
    }
    lines
}

pub fn to_json(config: &Config, jade_ultra: &BTreeSet<u8>, firmware: &str) -> Result<String> {
    let file = File {
        format: FORMAT.to_owned(),
        version: VERSION,
        firmware: firmware.to_owned(),
        summary: summary(config, jade_ultra),
        jade_ultra: jade_ultra.clone(),
        tables: Table::ALL
            .into_iter()
            .map(|table| (table_key(table).to_owned(), to_hex(config.bytes(table))))
            .collect(),
    };
    serde_json::to_string_pretty(&file).map_err(|error| Error::File(error.to_string()))
}

fn invalid(detail: impl Into<String>) -> Error {
    Error::File(detail.into())
}

pub fn parse(text: &str) -> Result<Profile> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| invalid(format!("El archivo no es un JSON válido: {error}.")))?;
    match value.get("format").and_then(Value::as_str) {
        Some(FORMAT) => from_file(value),
        Some("mini60-config" | "hekit-backup") => Err(invalid(
            "Este archivo es de hekit, la versión anterior del programa. Ultra HE solo abre los suyos y los del driver web.",
        )),
        Some(_) => Err(invalid("Este archivo no es un perfil del MINI 60 HE PRO.")),
        None => from_hec(&value),
    }
}

fn from_file(value: Value) -> Result<Profile> {
    let file: File = serde_json::from_value(value)
        .map_err(|error| invalid(format!("Al perfil le falta algo o está dañado: {error}.")))?;
    if file.version != VERSION {
        return Err(invalid(format!(
            "El perfil es de la versión {} y este programa abre la {VERSION}.",
            file.version
        )));
    }
    let mut draft = Draft::default();
    for table in Table::ALL {
        let key = table_key(table);
        let Some(text) = file.tables.get(key) else {
            continue;
        };
        let mut bytes = from_hex(text)
            .filter(|bytes| bytes.len() <= table.size())
            .ok_or_else(|| invalid(format!("La tabla «{key}» del perfil está dañada.")))?;
        bytes.resize(table.size(), 0);
        draft.put(table, 0, &bytes)?;
    }
    Ok(Profile {
        edits: draft.finish()?,
        jade_ultra: Some(file.jade_ultra),
    })
}

fn from_hec(value: &Value) -> Result<Profile> {
    let packs = value
        .as_object()
        .ok_or_else(|| invalid("Este archivo no es un perfil."))?;
    // Otros teclados comparten esos números; los distingue el nombre.
    let product = packs.get("productId").and_then(Value::as_u64);
    let name = packs
        .get("deviceName")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if product.is_some_and(|id| !PRODUCTS.contains(&id))
        || !(name.is_empty() || name.to_uppercase().contains(KEYBOARD))
    {
        return Err(invalid("El perfil es de otro teclado."));
    }
    let mut draft = Draft::default();
    // El tercer dato son los bytes que hacen falta. «allMarcoPack» es la errata de hec.
    let tables = [
        (Table::Actuation, "RTlist", 126 * 8),
        (Table::Keys, "allKeyPack", 126 * 4),
        (Table::Fn, "allFnPack", 126 * 4),
        (Table::Dks, "allDksPack", 1024),
        (Table::Light, "allledPack", 12),
        (Table::Colors, "allColorPack", 126 * 4),
        (Table::Macros, "allMarcoPack", 400),
    ];
    for (table, name, least) in tables {
        let Some(pack) = packs.get(name) else {
            if table == Table::Actuation {
                return Err(invalid("Este archivo no es un perfil del MINI 60 HE PRO."));
            }
            continue;
        };
        let mut bytes = byte_list(pack)
            .filter(|bytes| bytes.len() >= least)
            .ok_or_else(|| invalid(format!("La lista «{name}» del perfil está dañada.")))?;
        // La última trama de hec rellena más allá del final de la tabla.
        bytes.truncate(table.size());
        if table == Table::Macros {
            bytes.resize(table.size(), 0);
        }
        draft.put(table, 0, &bytes)?;
    }
    if let Some(zone) = packs.get("zone").and_then(Value::as_object) {
        for (name, at) in [("topValue", 8), ("bottomValue", 9)] {
            if let Some(depth) = zone.get(name).and_then(Value::as_u64) {
                let depth = u8::try_from(depth).unwrap_or(MAX_DEAD_ZONE);
                draft.put(Table::Globals, at, &[depth.min(MAX_DEAD_ZONE)])?;
            }
        }
    }
    draft.repair_hec()?;
    Ok(Profile {
        edits: draft.finish()?,
        jade_ultra: None,
    })
}

/// hec guarda los bytes como lista o como objeto `{"0": 1, "1": 2}`. Lo que nunca leyó del
/// teclado queda en `null`.
fn byte_list(value: &Value) -> Option<Vec<u8>> {
    let byte = |value: &Value| match value {
        Value::Null => Some(0),
        _ => u8::try_from(value.as_u64()?).ok(),
    };
    match value {
        Value::Array(list) => list.iter().map(byte).collect(),
        Value::Object(object) => {
            let mut bytes = vec![0; object.len()];
            for (index, value) in object {
                *bytes.get_mut(index.parse::<usize>().ok()?)? = byte(value)?;
            }
            Some(bytes)
        }
        _ => None,
    }
}

/// Las tablas de un archivo mientras se revisan.
#[derive(Default)]
struct Draft {
    config: Config,
    ranges: Vec<(Table, usize, usize)>,
}

impl Draft {
    fn put(&mut self, table: Table, start: usize, bytes: &[u8]) -> Result<()> {
        self.config.put(table, start, bytes)?;
        self.ranges.push((table, start, bytes.len()));
        Ok(())
    }

    fn has(&self, table: Table) -> bool {
        self.ranges.iter().any(|(found, ..)| *found == table)
    }

    fn repair_hec(&mut self) -> Result<()> {
        for layer in [Layer::Base, Layer::Fn] {
            for key in keys() {
                if let Some(action) = self.config.action(layer, key.index).repaired() {
                    self.config.set_action(layer, key.index, action);
                }
            }
        }
        // Con el índice rehecho, ninguna macro apunta fuera de la tabla.
        self.config.set_macros(&self.config.macros())
    }

    /// Ajusta lo que el teclado recortaría y rechaza lo que le haría daño.
    fn finish(mut self) -> Result<Edits> {
        for index in 0..128 {
            let actuation = self.config.actuation(index);
            let travel = Switch::Axis(actuation.axis).travel();
            self.config.set_actuation(index, actuation.clamped(travel));
        }
        let mut fn_layer = self.config.bytes(Table::Fn).to_vec();
        without_factory_fn(0, &mut fn_layer);
        self.config.put(Table::Fn, 0, &fn_layer)?;
        if self.has(Table::Light) {
            let light = self.config.light();
            if light.effect > PER_KEY {
                return Err(invalid(
                    "El perfil pide un efecto de luz que este teclado no tiene.",
                ));
            }
            self.config.set_light(Light {
                brightness: light.brightness.min(Light::MAX_LEVEL),
                speed: light.speed.min(Light::MAX_LEVEL),
                ..light
            });
        }
        if self
            .ranges
            .contains(&(Table::Globals, 0, Table::Globals.size()))
        {
            let mut settings = self.config.settings();
            if !RATES.iter().any(|(rate, _)| *rate == settings.rate) {
                return Err(invalid(
                    "El perfil pide una tasa de sondeo con la que el teclado dejaría de escribir.",
                ));
            }
            settings.top_dead = settings.top_dead.min(MAX_DEAD_ZONE);
            settings.bottom_dead = settings.bottom_dead.min(MAX_DEAD_ZONE);
            self.config.set_settings(settings);
        }
        let mut edits = Edits::default();
        for (table, start, len) in self.ranges {
            let bytes = self.config.bytes(table)[start..start + len].to_vec();
            edits.push(table, start, bytes);
        }
        Ok(edits)
    }
}
