//! An export on its own thread: the song rendered into a temporary file that takes the chosen
//! name once it is whole.

use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread::JoinHandle;

use tabslinger_core::Song;
use tabslinger_sound::{BitDepth, Export, ExportSource, SongPos, wav_header, wav_samples};

const SAMPLE_RATE: u32 = 48_000;
const BLOCK: usize = 1024;
const WHOLE: f64 = 1000.0;

/// What to write where. Bars count from 0.
pub struct ExportRequest {
    pub song: Song,
    pub path: PathBuf,
    /// Indices of the tracks to hear; None for the mix as the song plays it.
    pub tracks: Option<Vec<usize>>,
    pub from: SongPos,
    pub to: Option<SongPos>,
    pub depth: BitDepth,
    pub seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// The length of the file in seconds.
    Done(f64),
    Cancelled,
    Failed(String),
}

/// What the app and the thread share.
#[derive(Default)]
struct Shared {
    permille: AtomicU32,
    cancelled: AtomicBool,
}

pub struct ExportJob {
    pub path: PathBuf,
    shared: Arc<Shared>,
    result: Receiver<Outcome>,
    outcome: Option<Outcome>,
    thread: Option<JoinHandle<()>>,
}

impl ExportJob {
    /// Starts writing. The receiver gets the outcome too, for a caller that waits for it.
    pub fn start(request: ExportRequest) -> (Self, Receiver<Outcome>) {
        let shared = Arc::new(Shared::default());
        let (done, result) = channel();
        let (also_done, waiter) = channel();
        let path = request.path.clone();
        let thread_shared = Arc::clone(&shared);
        let spawned = std::thread::Builder::new()
            .name("tabslinger-export".into())
            .spawn(move || {
                let outcome = run(&request, &thread_shared);
                // Either end may be gone by now.
                let _ = done.send(outcome.clone());
                let _ = also_done.send(outcome);
            });
        let (thread, outcome) = match spawned {
            Ok(thread) => (Some(thread), None),
            Err(error) => (None, Some(Outcome::Failed(error.to_string()))),
        };
        let job = Self {
            path,
            shared,
            result,
            outcome,
            thread,
        };
        (job, waiter)
    }

    /// Cancels and waits until the thread has removed its temporary file, for an app that is
    /// about to leave.
    pub fn abandon(&mut self) {
        self.cancel();
        if let Some(thread) = self.thread.take() {
            // A thread that panicked has nothing left to wait for.
            let _ = thread.join();
        }
        self.poll();
    }

    /// How far it is, 0 to 1.
    pub fn progress(&self) -> f64 {
        f64::from(self.shared.permille.load(Ordering::Relaxed)) / WHOLE
    }

    pub fn cancel(&self) {
        self.shared.cancelled.store(true, Ordering::Relaxed);
    }

    /// None while it runs.
    pub fn outcome(&self) -> Option<&Outcome> {
        self.outcome.as_ref()
    }

    pub fn is_running(&self) -> bool {
        self.outcome.is_none()
    }

    /// Takes the outcome once the thread has one; true when it just arrived.
    pub fn poll(&mut self) -> bool {
        if self.outcome.is_some() {
            return false;
        }
        self.outcome = self.result.try_recv().ok();
        self.outcome.is_some()
    }
}

fn run(request: &ExportRequest, shared: &Shared) -> Outcome {
    let temp = temporary_beside(&request.path);
    let written = write(request, &temp, shared);
    let outcome = match written {
        Ok(Some(seconds)) => match fs::rename(&temp, &request.path) {
            Ok(()) => return Outcome::Done(seconds),
            Err(error) => Outcome::Failed(error.to_string()),
        },
        Ok(None) => Outcome::Cancelled,
        Err(error) => Outcome::Failed(error.to_string()),
    };
    // The file may not exist; either way nothing half written stays.
    let _ = fs::remove_file(&temp);
    outcome
}

fn temporary_beside(path: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".tmp-{}", std::process::id()));
    path.with_file_name(name)
}

/// Renders into `path`; the seconds written, or None when cancelled.
fn write(request: &ExportRequest, path: &Path, shared: &Shared) -> io::Result<Option<f64>> {
    let mut export = Export::new(ExportSource {
        song: &request.song,
        tracks: request.tracks.as_deref(),
        from: request.from,
        to: request.to,
        seed: request.seed,
        sample_rate: SAMPLE_RATE,
    });
    let depth = request.depth;
    let mut file = BufWriter::new(File::create(path)?);
    // The lengths are known at the end.
    file.write_all(&wav_header(depth, SAMPLE_RATE, 0))?;
    let mut block = [[0.0; 2]; BLOCK];
    let mut bytes = Vec::new();
    let mut frames = 0_u64;
    loop {
        if shared.cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let rendered = export.render(&mut block);
        if rendered == 0 {
            break;
        }
        frames += rendered as u64;
        if frames > depth.most_frames() {
            return Err(io::Error::other("the song is too long for one WAV file"));
        }
        bytes.clear();
        wav_samples(depth, &block[..rendered], &mut bytes);
        file.write_all(&bytes)?;
        let permille = (export.progress() * WHOLE) as u32;
        shared.permille.store(permille, Ordering::Relaxed);
    }
    file.rewind()?;
    file.write_all(&wav_header(depth, SAMPLE_RATE, frames))?;
    file.into_inner()?.sync_all()?;
    Ok(Some(frames as f64 / f64::from(SAMPLE_RATE)))
}
