//! Los archivos que Ultra HE guarda en el disco.

use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::device::Snapshot;
use crate::error::{Error, Result};
use crate::profile;

fn failed(what: &str, path: &Path, error: &std::io::Error) -> Error {
    Error::File(format!("No se pudo {what} {}: {error}.", path.display()))
}

pub fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| failed("leer", path, &error))
}

/// Guarda el archivo entero o no lo toca: un corte a medias no deja uno roto.
pub fn save(path: &Path, text: &str) -> Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let draft = folder.join(name);
    let write = || {
        fs::create_dir_all(folder)?;
        let mut file = fs::File::create(&draft)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(&draft, path)
    };
    write().map_err(|error| {
        // Puede no existir; el error que cuenta es el primero.
        let _ = fs::remove_file(&draft);
        failed("guardar", path, &error)
    })
}

/// Dónde guarda Ultra HE lo suyo.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Un respaldo por escritura.
    pub backups: PathBuf,
    /// Qué teclas llevan un Jade Ultra: el teclado no lo puede guardar.
    pub switch_map: PathBuf,
}

impl Folders {
    pub fn of_user() -> Result<Self> {
        let under = |variable: &str, fallback: &str| {
            std::env::var_os(variable)
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(fallback)))
                .map(|base| base.join("ultra-he"))
                .ok_or_else(|| Error::File("No se encontró tu carpeta personal.".to_owned()))
        };
        Ok(Self {
            backups: match std::env::var_os("ULTRA_HE_BACKUP_DIR") {
                Some(folder) => PathBuf::from(folder),
                None => under("XDG_DATA_HOME", ".local/share")?.join("backups"),
            },
            switch_map: under("XDG_CONFIG_HOME", ".config")?.join("switch-map.json"),
        })
    }
}

/// Fecha y hora UTC como `2026-12-29-153012`, que ordena por antigüedad.
fn stamp(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Días a fecha civil, contando los años desde marzo: así el día bisiesto va al final.
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (rest / 3600, rest / 60 % 60, rest % 60);
    format!("{year}-{month:02}-{day:02}-{hour:02}{minute:02}{second:02}")
}

/// Guarda lo que hay en el teclado. Si es igual al último respaldo, no lo repite.
pub fn save_backup(folder: &Path, now: &Snapshot, jade_ultra: &BTreeSet<u8>) -> Result<()> {
    let text = profile::to_json(&now.config, jade_ultra, &now.identity.firmware)?;
    let latest = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .max();
    if latest.is_some_and(|path| fs::read_to_string(path).is_ok_and(|last| last == text)) {
        return Ok(());
    }
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    save(&folder.join(format!("{}.json", stamp(seconds))), &text)
}

#[derive(Default, Serialize, Deserialize)]
struct SwitchMap {
    ultra: BTreeSet<u8>,
}

pub fn load_jade_ultra(path: &Path) -> Result<BTreeSet<u8>> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<SwitchMap>(&text)
            .map(|map| map.ultra)
            .map_err(|error| Error::File(format!("{} está dañado: {error}.", path.display()))),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(failed("leer", path, &error)),
    }
}

pub fn save_jade_ultra(path: &Path, keys: &BTreeSet<u8>) -> Result<()> {
    let map = SwitchMap {
        ultra: keys.clone(),
    };
    let text = serde_json::to_string(&map).map_err(|error| Error::File(error.to_string()))?;
    save(path, &text)
}

#[cfg(test)]
mod tests {
    use super::stamp;

    #[test]
    fn a_stamp_is_the_date_in_utc() {
        for (seconds, expected) in [
            (0, "1970-01-01-000000"),
            (951_782_399, "2000-02-28-235959"),
            (951_782_400, "2000-02-29-000000"),
            (1_798_556_412, "2026-12-29-150012"),
            (4_107_542_400, "2100-03-01-000000"),
        ] {
            assert_eq!(stamp(seconds), expected);
        }
    }
}
