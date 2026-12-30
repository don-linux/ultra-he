use std::process::ExitCode;

use ultra_he::device::{self, Keyboard};
use ultra_he::storage::Folders;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const HELP: &str = "\
Ultra HE: configurador del teclado AULA MINI 60 HE PRO

  ultra-he            abre la ventana
  ultra-he --check    dice si el teclado está conectado y se puede abrir
  ultra-he --dump     lee el teclado y escribe su perfil en la salida
  ultra-he --version  versión";

fn check() -> ultra_he::Result<String> {
    let keyboard = Keyboard::open()?;
    Ok(format!(
        "MINI 60 HE PRO conectado: {}.",
        keyboard.link().name()
    ))
}

fn dump() -> ultra_he::Result<String> {
    let snapshot = device::read(&mut Keyboard::open()?, &mut |_| {})?;
    let jade_ultra = ultra_he::storage::load_jade_ultra(&Folders::of_user()?.switch_map)?;
    ultra_he::profile::to_json(&snapshot.config, &jade_ultra, &snapshot.identity.firmware)
}

fn main() -> ExitCode {
    if std::env::args().len() == 1 {
        return match ultra_he::ui::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("No se pudo abrir la ventana: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let output = match std::env::args().nth(1).as_deref() {
        Some("--check") => check(),
        Some("--dump") => dump(),
        Some("--version") => Ok(format!("ultra-he {}", env!("CARGO_PKG_VERSION"))),
        _ => Ok(HELP.to_owned()),
    };
    match output {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
