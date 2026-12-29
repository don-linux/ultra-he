//! La ventana de verdad, con clics de verdad, contra el teclado simulado.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::sleep;
use std::time::{Duration, Instant};

use eframe::egui::Modifiers;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ultra_he::Result;
use ultra_he::device::{Frame, Keyboard, Link, Transport};
use ultra_he::storage::Folders;
use ultra_he::ui::{App, Source};

use crate::fake::{Fake, KEYS};

#[derive(Clone)]
struct Shared(Arc<Mutex<Fake>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Fake> {
        self.0.lock().unwrap()
    }

    fn action(&self, key: usize) -> [u8; 4] {
        *self.lock().flash[KEYS + key * 4..].first_chunk().unwrap()
    }
}

impl Transport for Shared {
    fn send(&mut self, frame: &Frame) -> Result<()> {
        (&mut *self.lock()).send(frame)
    }

    fn receive(&mut self, wait: Duration) -> Result<Option<Vec<u8>>> {
        let report = (&mut *self.lock()).receive(wait);
        if matches!(report, Ok(None)) {
            // Un teclado de verdad tarda; sin esto, calibrar giraría sin parar.
            sleep(wait.min(Duration::from_millis(5)));
        }
        report
    }
}

struct Window {
    harness: Harness<'static, Option<App>>,
    keyboard: Shared,
    folder: PathBuf,
}

impl Window {
    fn open(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("ultra-he-{name}-{}", std::process::id()));
        let keyboard = Shared(Arc::new(Mutex::new(Fake::new(Link::Cable))));
        let (port, folders) = (
            keyboard.clone(),
            Folders {
                backups: folder.join("backups"),
                switch_map: folder.join("switch-map.json"),
            },
        );
        let harness = Harness::builder()
            .with_size([1180.0, 780.0])
            .build_ui_state(
                move |ui, app: &mut Option<App>| {
                    let port = port.clone();
                    let app = app.get_or_insert_with(|| {
                        let source = Source {
                            find: || Ok(Link::Cable),
                            open: move || Ok(Keyboard::new(Link::Cable, port.clone())),
                        };
                        App::new(ui.ctx(), source, folders.clone())
                    });
                    app.draw(ui);
                },
                None,
            );
        let mut window = Self {
            harness,
            keyboard,
            folder,
        };
        window.wait_for("Cable · firmware 1.55");
        window
    }

    /// El hilo del teclado contesta cuando puede.
    fn wait_for(&mut self, label: &str) {
        let limit = Instant::now() + Duration::from_secs(10);
        while self.harness.query_by_label(label).is_none() {
            assert!(Instant::now() < limit, "no apareció «{label}»");
            sleep(Duration::from_millis(5));
            self.harness.step();
        }
    }

    fn click(&mut self, label: &str) {
        self.harness.get_by_label(label).click();
        self.harness.run_steps(3);
    }

    fn ctrl_click(&mut self, label: &str) {
        self.harness
            .get_by_label(label)
            .click_modifiers(Modifiers::COMMAND);
        self.harness.run_steps(3);
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // Puede no existir: solo se crea al escribir.
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_key_is_changed_and_written() {
    let mut window = Window::open("write");
    window.click("Bloq Mayús: Bloq Mayús");
    window.click("Modificadores");
    window.click("Ctrl");
    assert_eq!(window.keyboard.action(48), [0; 4], "aún no se ha escrito");

    window.click("Escribir (1)");
    window.wait_for("Guardado en el teclado.");
    assert_eq!(window.keyboard.action(48), [2, 1, 0, 0]);
    assert_eq!(window.keyboard.lock().writes(), [(0x22, 48 * 4, 4)]);
    let backups = std::fs::read_dir(window.folder.join("backups")).unwrap();
    assert_eq!(backups.count(), 1);
}

#[test]
fn a_pair_is_chosen_on_the_drawing() {
    let mut window = Window::open("pair");
    window.click("Avanzadas");
    window.click("A");
    window.ctrl_click("D");
    window.click("Vale la última");
    window.click("Escribir (2)");
    window.wait_for("Guardado en el teclado.");
    for key in [49, 51] {
        assert_eq!(window.keyboard.action(key), [11, 3, 0x04, 0x07]);
    }
}

/// Si el teclado se quedara calibrando, no volvería a escribir.
#[test]
fn closing_the_window_ends_the_calibration() {
    let mut window = Window::open("calibration");
    window.click("Sistema");
    window.click("Calibrar…");
    window.click("Empezar");
    window.wait_for("0 de 61 teclas");
    let limit = Instant::now() + Duration::from_secs(5);
    while !window.keyboard.lock().calibrating {
        assert!(Instant::now() < limit, "no empezó a calibrar");
        sleep(Duration::from_millis(5));
    }
    *window.harness.state_mut() = None;
    assert!(!window.keyboard.lock().calibrating);
}
