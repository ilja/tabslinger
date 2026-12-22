//! Exports: audio, by File > Export Audio… and the agent's export_audio, one at a time, and the
//! score as a PDF.

mod dialog;
mod job;
mod pdf;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use rune::{FileDialogOptions, FileDialogResult, Tx};
use tabslinger_core::DocumentId;
use tabslinger_sound::{BitDepth, SongPos};

use crate::app_state::AppState;
use crate::playback::SEED;

pub use dialog::export_dialog_view;
pub use job::{ExportJob, ExportRequest, Outcome};
pub use pdf::pdf_dialog_view;

/// How often the progress is looked at.
const PROGRESS_STEP: Duration = Duration::from_millis(100);
const EXTENSION: &str = "wav";

/// What the dialog asks for.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Choice {
    /// The selected beats rather than the whole song.
    pub selection: bool,
    pub depth: BitDepth,
}

#[derive(Default)]
pub struct ExportState {
    /// The dialog is up.
    pub open: bool,
    pub choice: Choice,
    /// The running export, or the last one.
    pub job: Option<ExportJob>,
    /// For the agent call that started the job and waits for its end.
    pub waiter: Option<Receiver<Outcome>>,
}

impl ExportState {
    pub fn is_running(&self) -> bool {
        self.job.as_ref().is_some_and(ExportJob::is_running)
    }
}

impl AppState {
    /// File > Export Audio…: the dialog, or the running export's progress.
    pub fn show_export(&mut self) {
        if self.has_modal() {
            return;
        }
        self.apply_lens_or_report();
        self.popup = None;
        if !self.export.is_running() {
            self.export.job = None;
            self.export.choice.selection = self.open.session().selection().is_some();
        }
        self.export.open = true;
    }

    /// Closes the dialog; a running export is cancelled.
    pub fn close_export(&mut self) {
        if let Some(job) = &self.export.job {
            job.cancel();
        }
        self.export.open = false;
    }

    /// Before the window or the app goes: a running export leaves nothing behind.
    pub(crate) fn abandon_export(&mut self) {
        if let Some(job) = &mut self.export.job {
            job.abandon();
        }
    }

    /// The dialog's button: ask where, then write.
    pub fn choose_export_file(&mut self, tx: &mut Tx) {
        let asked_for = self.open.id();
        let choice = self.export.choice;
        let name = format!("{}.{EXTENSION}", self.open.name());
        let options = FileDialogOptions {
            title: "Export Audio".into(),
            file_name: Some(name.replace(['/', ':'], "-")),
            ..FileDialogOptions::default()
        }
        .filter("WAV Audio", &[EXTENSION])
        .confirm_label("Export");
        tx.save_file(options, move |state: &mut AppState, result, tx| {
            state.export_chosen(asked_for, choice, result, tx);
        });
    }

    fn export_chosen(
        &mut self,
        asked_for: DocumentId,
        choice: Choice,
        result: FileDialogResult,
        tx: &mut Tx,
    ) {
        let chosen = match result {
            Ok(Some(chosen)) => chosen,
            Ok(None) => return,
            Err(error) => return self.report(Some(error.to_string()), tx),
        };
        // Another song was opened behind the panel, or the dialog was closed.
        if self.open.id() != asked_for || !self.export.open {
            return;
        }
        let path = with_extension(&chosen, EXTENSION);
        // The panel asked about replacing the chosen name, not the one with the extension.
        if path != chosen && path.exists() {
            let reason = "A file with that name exists. Choose it in the panel to replace it.";
            return self.report(Some(reason.into()), tx);
        }
        if !self.start_export(path, choice) {
            // Closed without cancelling: the running export is not the one asked for here.
            self.export.open = false;
            return self.report(Some("An export is already running.".into()), tx);
        }
        tx.wake_after(PROGRESS_STEP);
    }

    /// Exports what `choice` says to `path`, unless an export is running.
    pub(crate) fn start_export(&mut self, path: PathBuf, choice: Choice) -> bool {
        let start = choice
            .selection
            .then(|| self.open.session().play_start())
            .and_then(|start| Some((start.from, start.to?)));
        let pos = |place: tabslinger_core::BeatRef| SongPos {
            bar: place.bar,
            pos: place.pos,
        };
        // A selection is what the cursor's track shows, but every track is heard.
        let request = ExportRequest {
            song: self.open.document().song().clone(),
            path,
            tracks: None,
            from: start.map_or_else(SongPos::default, |(from, _)| pos(from)),
            to: start.map(|(_, to)| pos(to)),
            depth: choice.depth,
            seed: SEED,
        };
        self.run_export(request)
    }

    /// Starts `request` unless an export is running.
    pub(crate) fn run_export(&mut self, request: ExportRequest) -> bool {
        if self.export.is_running() {
            return false;
        }
        let (job, waiter) = ExportJob::start(request);
        self.export.job = Some(job);
        self.export.waiter = Some(waiter);
        true
    }

    /// Every frame: takes the outcome, and keeps frames coming while the export runs.
    pub(crate) fn export_poll(&mut self, tx: &mut Tx) -> bool {
        let Some(job) = &mut self.export.job else {
            return false;
        };
        let finished = job.poll();
        if job.is_running() {
            tx.wake_after(PROGRESS_STEP);
            return true;
        }
        finished
    }
}

/// `path`, ending in `wanted`.
fn with_extension(path: &Path, wanted: &str) -> PathBuf {
    let has_it = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(wanted));
    if has_it {
        return path.to_path_buf();
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(wanted);
    name.into()
}
