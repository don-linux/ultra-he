//! El hilo que habla con el teclado. La ventana le pide trabajos y recibe avisos, así que
//! nunca se queda parada esperando una respuesta.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::Duration;

use crate::device::{self, Keyboard, Link, Snapshot, Transport, Travel};
use crate::error::{Error, Result};
use crate::model::Edits;
use crate::storage;

/// Cada cuánto se mira si el teclado se conectó o se fue.
const LOOK: Duration = Duration::from_secs(1);

pub enum Job {
    Read,
    Write {
        edits: Edits,
        jade_ultra: BTreeSet<u8>,
    },
    Calibrate,
    EndCalibration,
}

pub enum Notice {
    Link(Result<Link>),
    Progress(f32),
    Read(Result<Snapshot>),
    Written(Result<Snapshot>),
    CalibrationStarted,
    Travel(Travel),
    CalibrationEnded(Result<()>),
}

/// Cómo se llega al teclado. Los tests ponen uno simulado.
pub struct Source<F, O> {
    pub find: F,
    pub open: O,
}

pub struct Worker {
    jobs: Option<Sender<Job>>,
    notices: Receiver<Notice>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// `wake` avisa a la ventana de que hay algo nuevo.
    pub fn start<F, O, T>(
        source: Source<F, O>,
        backups: PathBuf,
        wake: impl Fn() + Send + 'static,
    ) -> Self
    where
        F: Fn() -> Result<Link> + Send + 'static,
        O: Fn() -> Result<Keyboard<T>> + Send + 'static,
        T: Transport,
    {
        let (jobs, inbox) = channel();
        let (outbox, notices) = channel();
        let tell = move |notice| {
            // Si la ventana ya no escucha, el trabajo termina igual.
            let _ = outbox.send(notice);
            wake();
        };
        Self {
            jobs: Some(jobs),
            notices,
            thread: Some(spawn(move || work(&source, &backups, &inbox, &tell))),
        }
    }

    pub fn send(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            // Solo falla si el hilo murió, y entonces no hay nadie a quien pedírselo.
            let _ = jobs.send(job);
        }
    }

    pub fn next(&self) -> Option<Notice> {
        self.notices.try_recv().ok()
    }
}

impl Drop for Worker {
    /// Espera a que acabe lo que esté haciendo: una escritura a medias o una calibración sin
    /// cerrar dejarían mal el teclado.
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            // Un pánico del hilo ya se imprimió; al salir no queda nada que hacer con él.
            let _ = thread.join();
        }
    }
}

fn work<F, O, T>(
    source: &Source<F, O>,
    backups: &Path,
    inbox: &Receiver<Job>,
    tell: &dyn Fn(Notice),
) where
    F: Fn() -> Result<Link>,
    O: Fn() -> Result<Keyboard<T>>,
    T: Transport,
{
    let mut known = None;
    loop {
        let link = (source.find)();
        if known.as_ref() != Some(&link) {
            known = Some(link.clone());
            tell(Notice::Link(link));
        }
        let progress = &mut |part| tell(Notice::Progress(part));
        match inbox.recv_timeout(LOOK) {
            Ok(Job::Read) => {
                let read = open(source)
                    .and_then(|mut keyboard| device::read_used(&mut keyboard, progress));
                tell(Notice::Read(read));
            }
            Ok(Job::Write { edits, jade_ultra }) => {
                let written = open(source).and_then(|mut keyboard| {
                    let backup = |now: &Snapshot| storage::save_backup(backups, now, &jade_ultra);
                    device::write(&mut keyboard, &edits, backup, progress)
                });
                tell(Notice::Written(written));
            }
            Ok(Job::Calibrate) => {
                let ended =
                    open(source).and_then(|mut keyboard| calibrate(&mut keyboard, inbox, tell));
                tell(Notice::CalibrationEnded(ended));
            }
            Ok(Job::EndCalibration) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// Al enchufarlo, el teclado aparece un momento antes que su permiso.
fn open<F, O, T>(source: &Source<F, O>) -> Result<Keyboard<T>>
where
    O: Fn() -> Result<Keyboard<T>>,
{
    for _ in 0..4 {
        match (source.open)() {
            Err(Error::NoPermission) => sleep(Duration::from_millis(250)),
            other => return other,
        }
    }
    (source.open)()
}

fn calibrate<T: Transport>(
    keyboard: &mut Keyboard<T>,
    inbox: &Receiver<Job>,
    tell: &dyn Fn(Notice),
) -> Result<()> {
    let mut calibration = keyboard.calibrate()?;
    tell(Notice::CalibrationStarted);
    loop {
        match inbox.try_recv() {
            // También al cerrar la ventana: sin esto, el teclado seguiría sin escribir.
            Ok(Job::EndCalibration) | Err(TryRecvError::Disconnected) => {
                return calibration.finish();
            }
            Ok(_) | Err(TryRecvError::Empty) => {}
        }
        if let Some(travel) = calibration.next(Duration::from_millis(50))? {
            tell(Notice::Travel(travel));
        }
    }
}
