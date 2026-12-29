//! La ventana. Las reglas están en `docs/UI.md`.

mod board;
mod editor;
mod icons;
mod legend;
mod listener;
mod pages;
mod theme;
mod widgets;
mod worker;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread::spawn;

use eframe::egui::{
    self, Align, Button, CentralPanel, Context, Frame, Id, Layout, Margin, Modal, Panel,
    ProgressBar, RichText, Sense, Stroke, Ui, Vec2, ViewportCommand,
};

use eframe::egui::containers::menu::MenuButton;

use crate::device::{Keyboard, Link, Transport};
use crate::error::{Error, Result};
use crate::storage::{self, Folders};
use crate::{device, profile};
use editor::{Editor, Message};
use icons::Icon;
use pages::{AdvancedPage, CalibrationPage, KeysPage, MacrosPage, actuation, light, system};
use worker::{Job, Notice, Worker};

pub use worker::Source;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Keys,
    Actuation,
    Advanced,
    Macros,
    Light,
    System,
}

impl Page {
    const ALL: [(Self, Icon, &'static str); 6] = [
        (Self::Keys, Icon::Keyboard, "Teclas"),
        (Self::Actuation, Icon::Lightning, "Actuación"),
        (Self::Advanced, Icon::ArrowsLeftRight, "Avanzadas"),
        (Self::Macros, Icon::Record, "Macros"),
        (Self::Light, Icon::Lightbulb, "Luz"),
        (Self::System, Icon::GearSix, "Sistema"),
    ];
}

/// Lo que el hilo está haciendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Busy {
    Reading,
    Writing,
    Calibrating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    Discard,
    Close,
    Calibrate,
}

/// Lo que el usuario eligió en el diálogo de archivos, que corre en su propio hilo.
enum Picked {
    Open(PathBuf),
    Save(PathBuf),
}

pub struct App {
    editor: Editor,
    worker: Worker,
    link: Result<Link>,
    busy: Option<Busy>,
    progress: f32,
    page: Page,
    dialog: Option<Dialog>,
    files: Option<Receiver<Picked>>,
    folders: Folders,
    /// Las teclas con Jade Ultra que ya están en el disco.
    stored_jade_ultra: BTreeSet<u8>,
    closing: bool,
    keys: KeysPage,
    advanced: AdvancedPage,
    macros: MacrosPage,
    calibration: CalibrationPage,
}

/// Abre la ventana con el teclado de verdad.
pub fn run() -> eframe::Result {
    let folders = match Folders::of_user() {
        Ok(folders) => folders,
        Err(error) => return Err(eframe::Error::AppCreation(Box::new(error))),
    };
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/icon.png")));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Ultra HE")
        // Con este nombre el escritorio busca `ultra-he.desktop` y su icono.
        .with_app_id("ultra-he")
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([940.0, 620.0]);
    if let Ok(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        // Al grabar una macro, Ctrl + C son dos teclas y no «copiar».
        clipboard_shortcuts: false,
        ..Default::default()
    };
    eframe::run_native(
        "ultra-he",
        options,
        Box::new(move |creation| {
            let source = Source {
                find: device::find,
                open: Keyboard::open,
            };
            Ok(Box::new(App::new(&creation.egui_ctx, source, folders)))
        }),
    )
}

impl App {
    pub fn new<F, O, T>(ctx: &Context, source: Source<F, O>, folders: Folders) -> Self
    where
        F: Fn() -> Result<Link> + Send + 'static,
        O: Fn() -> Result<Keyboard<T>> + Send + 'static,
        T: Transport,
    {
        theme::apply(ctx);
        let waker = ctx.clone();
        let mut editor = Editor::default();
        match storage::load_jade_ultra(&folders.switch_map) {
            Ok(keys) => editor.session.jade_ultra = keys,
            Err(error) => editor.fail(&error),
        }
        Self {
            stored_jade_ultra: editor.session.jade_ultra.clone(),
            editor,
            worker: Worker::start(source, folders.backups.clone(), move || {
                waker.request_repaint();
            }),
            folders,
            link: Err(Error::NoKeyboard),
            busy: None,
            progress: 0.0,
            page: Page::Keys,
            dialog: None,
            files: None,
            closing: false,
            keys: KeysPage::default(),
            advanced: AdvancedPage::default(),
            macros: MacrosPage::default(),
            calibration: CalibrationPage::default(),
        }
    }

    fn start(&mut self, busy: Busy, job: Job) {
        self.busy = Some(busy);
        self.progress = 0.0;
        self.worker.send(job);
    }

    fn read(&mut self) {
        self.start(Busy::Reading, Job::Read);
    }

    fn write(&mut self) {
        self.editor.listener.stop();
        let job = Job::Write {
            edits: self.editor.session.edits(),
            jade_ultra: self.editor.session.jade_ultra.clone(),
        };
        self.start(Busy::Writing, job);
    }

    /// Atiende lo que ha llegado del hilo.
    fn listen(&mut self) {
        while let Some(notice) = self.worker.next() {
            match notice {
                Notice::Link(link) => {
                    let arrived = link.is_ok();
                    self.link = link;
                    if arrived && self.busy.is_none() {
                        self.read();
                    }
                }
                Notice::Progress(progress) => self.progress = progress,
                Notice::Read(read) => {
                    self.busy = None;
                    // Lo que falte por escribir se conserva encima de lo leído.
                    let loaded = read.and_then(|now| self.editor.session.loaded(now, true));
                    match loaded {
                        Ok(()) => self.after_read(),
                        Err(error) => self.editor.fail(&error),
                    }
                }
                Notice::Written(Ok(now)) => {
                    self.busy = None;
                    match self.editor.session.loaded(now, false) {
                        Ok(()) => {
                            self.editor.message =
                                Some(Message::Good("Guardado en el teclado.".to_owned()));
                        }
                        Err(error) => self.editor.fail(&error),
                    }
                }
                Notice::Written(Err(error)) => {
                    self.busy = None;
                    self.editor.fail(&error);
                }
                Notice::CalibrationStarted => {}
                Notice::Travel(travel) => self.calibration.report(travel),
                Notice::CalibrationEnded(ended) => {
                    self.busy = None;
                    match ended {
                        Ok(()) => {
                            self.editor.message =
                                Some(Message::Good("Calibración guardada.".to_owned()));
                        }
                        Err(error) => self.editor.fail(&error),
                    }
                }
            }
        }
    }

    fn after_read(&mut self) {
        let repaired = self.editor.session.repair();
        // Un error anterior sigue a la vista: quizá explica por qué se volvió a leer.
        if repaired > 0 {
            self.editor.message = Some(Message::Info(format!(
                "{repaired} teclas tenían modificadores que el driver web guardó mal. Están corregidas: falta escribirlas."
            )));
        } else if !matches!(self.editor.message, Some(Message::Error(_))) {
            self.editor.message = None;
        }
    }

    fn open(&mut self, path: &std::path::Path) -> Result<()> {
        let profile = profile::parse(&storage::read(path)?)?;
        self.editor.session.open(profile)?;
        self.editor.session.repair();
        let name = path.file_name().unwrap_or_default().display();
        self.editor.message = Some(Message::Info(format!(
            "{name} abierto. Pulsa «Escribir» para llevarlo al teclado."
        )));
        Ok(())
    }

    fn save(&mut self, path: &std::path::Path) -> Result<()> {
        storage::save(path, &self.editor.session.to_json()?)?;
        self.editor.message = Some(Message::Good(format!("Guardado en {}.", path.display())));
        Ok(())
    }

    /// Pide un archivo sin parar la ventana.
    fn pick(&mut self, ctx: &Context, folder: Option<PathBuf>, save: bool) {
        let (sender, receiver) = channel();
        self.files = Some(receiver);
        let ctx = ctx.clone();
        spawn(move || {
            let mut dialog = rfd::FileDialog::new().add_filter("Perfil", &["json"]);
            if let Some(folder) = folder {
                dialog = dialog.set_directory(folder);
            }
            let picked = if save {
                let path = dialog.set_file_name("mini60.json").save_file();
                path.map(|mut path| {
                    if path.extension().is_none() {
                        path.set_extension("json");
                    }
                    Picked::Save(path)
                })
            } else {
                dialog.pick_file().map(Picked::Open)
            };
            if let Some(picked) = picked {
                // Si la ventana ya se cerró, no hay nada que abrir ni guardar.
                let _ = sender.send(picked);
                ctx.request_repaint();
            }
        });
    }

    fn picked(&mut self) {
        let Some(picked) = self.files.as_ref().and_then(|files| files.try_recv().ok()) else {
            return;
        };
        self.files = None;
        let result = match picked {
            Picked::Open(path) => self.open(&path),
            Picked::Save(path) => self.save(&path),
        };
        if let Err(error) = result {
            self.editor.fail(&error);
        }
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            let (color, status) = match (&self.link, self.editor.session.saved()) {
                (Ok(link), Some(saved)) => {
                    let mut status =
                        format!("{} · firmware {}", link.name(), saved.identity.firmware);
                    if let Some(battery) = saved.identity.battery {
                        status = format!("{status} · batería {battery} %");
                    }
                    (theme::GOOD, status)
                }
                (Ok(link), None) => (theme::WARNING, link.name().to_owned()),
                (Err(Error::NoKeyboard), _) => (theme::MUTED, "Sin teclado".to_owned()),
                (Err(_), _) => (theme::ERROR, "No disponible".to_owned()),
            };
            ui.label(RichText::new("MINI 60 HE PRO").size(15.0));
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            ui.painter().circle_filled(dot.center(), 4.0, color);
            ui.label(RichText::new(status).color(theme::MUTED));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let changes = self.editor.session.edits();
                let count: usize = changes.count().iter().map(|(_, count)| count).sum();
                let ready = self.busy.is_none() && self.link.is_ok();
                let text = match count {
                    0 => "Escribir".to_owned(),
                    count => format!("Escribir ({count})"),
                };
                let write = widgets::primary(ui, ready && count > 0, Icon::DownloadSimple, &text);
                if count > 0 {
                    let tables: Vec<&str> =
                        changes.tables().map(crate::model::Table::name).collect();
                    write.clone().on_hover_text(format!(
                        "Cambia {}. Antes se guarda un respaldo.",
                        tables.join(", ")
                    ));
                }
                if write.clicked() {
                    self.write();
                }
                ui.add_enabled_ui(self.busy.is_none() && count > 0, |ui| {
                    if widgets::button(ui, Icon::ArrowUUpLeft, "Descartar").clicked() {
                        self.dialog = Some(Dialog::Discard);
                    }
                });
                ui.add_enabled_ui(ready, |ui| {
                    let read = widgets::button(ui, Icon::ArrowClockwise, "Leer");
                    if read
                        .on_hover_text("Lee otra vez el teclado. No toca tus cambios.")
                        .clicked()
                    {
                        self.read();
                    }
                });
                ui.add_enabled_ui(self.busy.is_none(), |ui| self.profile_menu(ui));
            });
        });
    }

    fn profile_menu(&mut self, ui: &mut Ui) {
        let title = (Icon::FolderOpen.image(ui.ctx(), theme::TEXT), "Perfil");
        MenuButton::from_button(Button::new(title)).ui(ui, |ui| {
            let ctx = ui.ctx().clone();
            if ui.button("Abrir…").clicked() {
                self.pick(&ctx, None, false);
            }
            if ui.button("Guardar como…").clicked() {
                self.pick(&ctx, None, true);
            }
            ui.separator();
            if ui.button("Abrir un respaldo…").clicked() {
                self.pick(&ctx, Some(self.folders.backups.clone()), false);
            }
        });
    }

    fn navigation(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (page, icon, name) in Page::ALL {
            let selected = self.page == page;
            let color = if selected { theme::TEXT } else { theme::MUTED };
            let button = Button::selectable(
                selected,
                (
                    icon.image(ui.ctx(), color),
                    RichText::new(name).color(color),
                ),
            )
            .min_size(Vec2::new(ui.available_width(), 36.0));
            if ui.add(button).clicked() && !selected {
                self.editor.listener.stop();
                self.page = page;
            }
        }
    }

    fn status(&self, ui: &mut Ui) {
        ui.horizontal_centered(|ui| {
            if let Some(busy) = self.busy {
                let name = match busy {
                    Busy::Reading => "Leyendo el teclado…",
                    Busy::Writing => "Escribiendo. No lo desconectes…",
                    Busy::Calibrating => "Calibrando…",
                };
                ui.label(name);
                if busy != Busy::Calibrating {
                    ui.add(
                        ProgressBar::new(self.progress)
                            .desired_width(220.0)
                            .desired_height(8.0),
                    );
                }
                return;
            }
            let (icon, color, text) = match (&self.editor.message, &self.link) {
                (Some(Message::Error(text)), _) => (Icon::Warning, theme::ERROR, text.clone()),
                (Some(Message::Good(text)), _) => (Icon::Check, theme::GOOD, text.clone()),
                (Some(Message::Info(text)), _) => (Icon::Info, theme::ACCENT, text.clone()),
                (None, Err(error)) => (Icon::Plugs, theme::MUTED, error.to_string()),
                (None, Ok(_)) => return,
            };
            ui.add(icon.image(ui.ctx(), color));
            ui.label(text);
        });
    }

    fn page(&mut self, ui: &mut Ui) {
        if self.busy == Some(Busy::Calibrating) {
            if self.calibration.show(ui) {
                self.worker.send(Job::EndCalibration);
            }
            return;
        }
        // Lo que se cambiara a media lectura o escritura se perdería al terminar.
        let enabled = self.busy.is_none();
        ui.add_enabled_ui(enabled, |ui| match self.page {
            Page::Keys => self.keys.show(ui, &mut self.editor),
            Page::Actuation => actuation::show(ui, &mut self.editor),
            Page::Advanced => self.advanced.show(ui, &mut self.editor),
            Page::Macros => self.macros.show(ui, &mut self.editor),
            Page::Light => light::show(ui, &mut self.editor),
            Page::System => {
                let link = self.link.as_ref().ok().copied();
                if system::show(ui, &mut self.editor, link, &self.folders.backups) {
                    self.dialog = Some(Dialog::Calibrate);
                }
            }
        });
    }

    fn dialog(&mut self, ctx: &Context) {
        let Some(dialog) = self.dialog else { return };
        let (title, text, action) = match dialog {
            Dialog::Discard => (
                "¿Descartar los cambios?",
                "Vuelve a lo que hay en el teclado. Lo que no hayas escrito o guardado en un perfil se pierde.",
                "Descartar",
            ),
            Dialog::Close => (
                "¿Cerrar sin escribir?",
                "Hay cambios que no están en el teclado y se van a perder.",
                "Cerrar",
            ),
            Dialog::Calibrate => (
                "¿Empezar a calibrar?",
                "El teclado deja de escribir hasta que termines, así que ten el ratón a mano. La calibración anterior de las teclas que pulses se reemplaza y no está en los respaldos. Si Ultra HE se cerrara de golpe, desconecta el teclado y vuelve a conectarlo.",
                "Empezar",
            ),
        };
        let modal = Modal::new(Id::unique("dialog")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading(title);
            ui.add(egui::Label::new(text).wrap());
            ui.add_space(8.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let accepted = widgets::primary(ui, true, Icon::Check, action).clicked();
                let cancelled = ui.button("Cancelar").clicked();
                (accepted, cancelled)
            })
            .inner
        });
        let (accepted, cancelled) = modal.inner;
        if accepted {
            self.dialog = None;
            match dialog {
                Dialog::Discard => {
                    self.editor.session.discard();
                    self.editor.message = None;
                }
                Dialog::Close => {
                    self.closing = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Dialog::Calibrate => {
                    self.calibration = CalibrationPage::default();
                    self.start(Busy::Calibrating, Job::Calibrate);
                }
            }
        } else if cancelled || modal.should_close() {
            self.dialog = None;
        }
    }

    /// Las teclas con Jade Ultra no caben en el teclado: se guardan en el disco al cambiarlas.
    fn store_jade_ultra(&mut self) {
        let current = &self.editor.session.jade_ultra;
        if *current == self.stored_jade_ultra {
            return;
        }
        self.stored_jade_ultra.clone_from(current);
        if let Err(error) = storage::save_jade_ultra(&self.folders.switch_map, current) {
            self.editor.fail(&error);
        }
    }

    /// Todo lo que se dibuja, sin nada de `eframe`: así también lo usan los tests.
    pub fn draw(&mut self, ui: &mut Ui) {
        self.listen();
        self.picked();
        let pad = |x, y| {
            Frame::new()
                .fill(theme::BACKGROUND)
                .inner_margin(Margin::symmetric(x, y))
        };
        Panel::top("bar")
            .exact_size(52.0)
            .frame(pad(14, 8).fill(theme::SURFACE))
            .show(ui, |ui| self.bar(ui));
        Panel::bottom("status")
            .exact_size(36.0)
            .frame(pad(14, 4).fill(theme::SURFACE))
            .show(ui, |ui| self.status(ui));
        if self.busy != Some(Busy::Calibrating) {
            Panel::left("navigation")
                .exact_size(150.0)
                .resizable(false)
                .frame(pad(8, 12).stroke(Stroke::NONE))
                .show(ui, |ui| self.navigation(ui));
        }
        CentralPanel::default()
            .frame(pad(16, 12))
            .show(ui, |ui| self.page(ui));
        let ctx = ui.ctx().clone();
        self.dialog(&ctx);
        self.store_jade_ultra();
        if ctx.input(|input| input.viewport().close_requested())
            && !self.closing
            && !self.editor.session.edits().is_empty()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Close);
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &Context, input: &mut egui::RawInput) {
        self.editor.listener.filter(input);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}
