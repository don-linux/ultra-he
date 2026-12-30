//! Leer el teclado entero y escribir solo lo que cambia.

use std::ops::Range;

use super::frame::payload;
use super::{Keyboard, Link, Transport};
use crate::error::{Error, Result};
use crate::model::{Config, Edits, Identity, Light, Table, macros_end, without_factory_fn};

/// Lo que había en el teclado al leerlo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub link: Link,
    pub identity: Identity,
    pub config: Config,
}

/// La página de flash que el firmware borra y vuelve a grabar con cada trama.
const PAGE: usize = 512;

fn read_config<T: Transport>(
    keyboard: &mut Keyboard<T>,
    whole: bool,
    progress: &mut dyn FnMut(f32),
) -> Result<Config> {
    let total: usize = Table::ALL.iter().map(|table| table.size()).sum();
    let mut config = Config::default();
    let mut done = 0;
    for table in Table::ALL {
        let step = &mut |read| progress((done + read) as f32 / total as f32);
        let bytes = if table == Table::Macros && !whole {
            read_macros(keyboard, step)?
        } else {
            read_table(keyboard, table, 0..table.size(), step)?
        };
        config.put(table, 0, &bytes)?;
        done += table.size();
    }
    Ok(config)
}

/// La tabla de macros, con ceros detrás de la última.
fn read_macros<T: Transport>(
    keyboard: &mut Keyboard<T>,
    progress: &mut dyn FnMut(usize),
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    loop {
        let range = bytes.len()..macros_end(&bytes);
        if range.is_empty() {
            break;
        }
        let step = &mut |read| progress(range.start + read);
        bytes.extend(keyboard.read_range(Table::Macros, range.clone(), step)?);
    }
    bytes.resize(Table::Macros.size(), 0);
    Ok(bytes)
}

/// Lee un tramo y lo deja como lo guarda [`Config`].
fn read_table<T: Transport>(
    keyboard: &mut Keyboard<T>,
    table: Table,
    range: Range<usize>,
    progress: &mut dyn FnMut(usize),
) -> Result<Vec<u8>> {
    let start = range.start;
    let mut bytes = keyboard.read_range(table, range, progress)?;
    match table {
        Table::Fn => without_factory_fn(start, &mut bytes),
        Table::Light => {
            let stored = keyboard.stored_light()?;
            if let (Some(active), Some(stored)) = (bytes.first_chunk(), stored.first_chunk()) {
                bytes = Light::merge(*active, *stored).to_vec();
            }
        }
        _ => {}
    }
    Ok(bytes)
}

fn snapshot<T: Transport>(
    keyboard: &mut Keyboard<T>,
    whole: bool,
    progress: &mut dyn FnMut(f32),
) -> Result<Snapshot> {
    Ok(Snapshot {
        link: keyboard.link(),
        identity: keyboard.identity()?,
        config: read_config(keyboard, whole, progress)?,
    })
}

/// Lee todas las tablas enteras.
pub fn read<T: Transport>(
    keyboard: &mut Keyboard<T>,
    progress: &mut dyn FnMut(f32),
) -> Result<Snapshot> {
    snapshot(keyboard, true, progress)
}

/// Lee lo que enseña la ventana. Más de la mitad de [`read`] es la tabla de macros, casi
/// siempre vacía: de ella pide solo lo que ocupan. Lo que quede detrás sale a ceros, así que
/// no sirve para el respaldo ni para decidir qué escribir; [`write`] lee todo.
pub fn read_used<T: Transport>(
    keyboard: &mut Keyboard<T>,
    progress: &mut dyn FnMut(f32),
) -> Result<Snapshot> {
    snapshot(keyboard, false, progress)
}

/// Aplica `edits` a lo que el teclado tenga ahora mismo y comprueba que quedó guardado.
///
/// Antes de la primera escritura llama a `before` con lo que se va a cambiar, para el
/// respaldo. Si falla, no se escribe nada.
pub fn write<T: Transport>(
    keyboard: &mut Keyboard<T>,
    edits: &Edits,
    before: impl FnOnce(&Snapshot) -> Result<()>,
    progress: &mut dyn FnMut(f32),
) -> Result<Snapshot> {
    let mut snapshot = read(keyboard, &mut |part| progress(part * 0.5))?;
    let mut wanted = snapshot.config.clone();
    edits.apply(&mut wanted)?;
    if wanted == snapshot.config {
        return Ok(snapshot);
    }
    before(&snapshot)?;

    let size = payload(keyboard.link().frame_size());
    let work: Vec<(Table, Vec<Range<usize>>)> = Table::ALL
        .into_iter()
        .map(|table| {
            let (old, new) = (snapshot.config.bytes(table), wanted.bytes(table));
            (table, pieces(table, old, new, size))
        })
        .collect();
    let total: usize = work.iter().map(|(_, pieces)| pieces.len()).sum();
    let mut done = 0;
    for (table, pieces) in work {
        let new = wanted.bytes(table);
        for piece in &pieces {
            keyboard.write_piece(table, piece.start, &new[piece.clone()])?;
            done += 1;
            progress(0.5 + 0.5 * done as f32 / total as f32);
        }
        for piece in pieces {
            let saved = read_table(keyboard, table, piece.clone(), &mut |_| {})?;
            if saved != new[piece] {
                return Err(Error::NotSaved(table.name()));
            }
        }
    }
    snapshot.config = wanted;
    Ok(snapshot)
}

/// Los tramos que hay que enviar para pasar de `old` a `new`: pocos, porque cada uno gasta
/// un borrado de su página, y sin cruzar de una página a otra.
fn pieces(table: Table, old: &[u8], new: &[u8], size: usize) -> Vec<Range<usize>> {
    /// Un registro de tecla nunca se parte.
    const STEP: usize = 4;
    let mut pieces = Vec::new();
    if matches!(table, Table::Globals | Table::Light) {
        // El firmware los vuelve a cargar enteros de flash, así que van enteros: si no,
        // recuperaría valores que se cambiaron con Fn y no se llegaron a guardar.
        if old != new {
            pieces.push(0..new.len());
        }
        return pieces;
    }
    let changed = |at: &usize| old[*at..at + STEP] != new[*at..at + STEP];
    let mut steps = (0..new.len()).step_by(STEP).filter(changed).peekable();
    while let Some(start) = steps.next() {
        let limit = (start + size).min((start / PAGE + 1) * PAGE).min(new.len());
        let mut end = start + STEP;
        while let Some(at) = steps.next_if(|at| at + STEP <= limit) {
            end = at + STEP;
        }
        pieces.push(start..end);
    }
    pieces
}
