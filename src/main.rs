use std::process::ExitCode;

use hekit::device::{self, Keyboard};

const HELP: &str = "\
hekit: configurador del teclado AULA MINI 60 HE PRO

  hekit            abre la ventana
  hekit --check    dice si el teclado está conectado y se puede abrir
  hekit --dump     lee el teclado y escribe su perfil en la salida
  hekit --version  versión";

fn check() -> hekit::Result<String> {
    let keyboard = Keyboard::open()?;
    Ok(format!(
        "MINI 60 HE PRO conectado: {}.",
        keyboard.link().name()
    ))
}

fn dump() -> hekit::Result<String> {
    let snapshot = device::read(&mut Keyboard::open()?, &mut |_| {})?;
    let jade_ultra = hekit::storage::load_jade_ultra()?;
    hekit::profile::to_json(&snapshot.config, &jade_ultra, &snapshot.identity.firmware)
}

fn main() -> ExitCode {
    let output = match std::env::args().nth(1).as_deref() {
        Some("--check") => check(),
        Some("--dump") => dump(),
        Some("--version") => Ok(format!("hekit {}", env!("CARGO_PKG_VERSION"))),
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
