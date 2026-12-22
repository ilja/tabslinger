//! New, Open, Save and Save As, the close and quit hooks, and the window chrome that names
//! the song. `UnsavedGuard` decides when an action first has to ask about unsaved changes.

use std::path::{Path, PathBuf};

use rune::{CloseResponse, FileDialogOptions, FileDialogResult, QuitReason, QuitResponse, Tx};
use tabslinger_core::{
    Answer, DocumentId, Pending, Revision, Song, Step, UnsavedGuard, decode_song, encode_song,
    new_document_song,
};
use tabslinger_mcp::{read_document, write_atomic};

use crate::app_state::AppState;
use crate::recent_songs::RecentSongs;

mod names;

use names::{file_stem_for, unused_recovery_path, with_extension};

const EXTENSION: &str = ".tabslinger";

#[derive(Debug, Default)]
pub struct FileState {
    pub guard: UnsavedGuard,
    pub recent: RecentSongs,
    /// A failed read or write, shown until dismissed.
    pub error: Option<FileError>,
    /// Where unsaved songs go when the session ends; None without a home folder.
    pub recovery_dir: Option<PathBuf>,
    /// A native open or save panel is up.
    panel_open: bool,
    /// A file the system asked to open while a panel was up.
    waiting_open: Option<PathBuf>,
    chrome: Option<WindowChrome>,
}

impl FileState {
    /// A file question or message is on screen, so keys are not for the song.
    pub fn blocks_keys(&self) -> bool {
        self.guard.is_asking() || self.error.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileError {
    pub title: String,
    pub reason: String,
}

/// What the window shows about the song.
#[derive(Debug, Clone, PartialEq, Eq)]
struct WindowChrome {
    title: String,
    edited: bool,
    file: Option<PathBuf>,
}

/// The revision a save panel or open panel was asked for.
type Shown = (DocumentId, Revision);

impl AppState {
    /// Do `action`, asking about unsaved changes first.
    pub fn request(&mut self, action: Pending, tx: &mut Tx) {
        if self.files.panel_open {
            return;
        }
        if let Step::Run(action) = self.guard_step(action) {
            self.run(action, tx);
        }
    }

    pub fn answer_unsaved(&mut self, answer: Answer, tx: &mut Tx) {
        if self.files.panel_open {
            return;
        }
        if answer == Answer::Cancel {
            tx.cancel_quit();
        }
        match self.files.guard.answer(answer) {
            Step::Save => self.write_current(tx),
            Step::Run(action) => self.run(action, tx),
            Step::Ask | Step::Stay => {}
        }
    }

    /// File › Save. While the unsaved question is up it answers that question.
    pub fn save(&mut self, tx: &mut Tx) {
        if self.files.guard.is_asking() {
            self.answer_unsaved(Answer::Save, tx);
        } else if !self.files.panel_open {
            self.write_current(tx);
        }
    }

    pub fn save_as(&mut self, tx: &mut Tx) {
        if self.files.panel_open {
            return;
        }
        // Saving under another name answers the question too.
        if self.files.guard.is_asking() {
            self.files.guard.answer(Answer::Save);
        }
        self.files.panel_open = true;
        let asked_for = self.open.id();
        let file_name = self.suggested_file_name();
        let options = panel_options("Save Song", "Save", Some(file_name));
        tx.save_file(options, move |state: &mut AppState, result, tx| {
            state.files.panel_open = false;
            let saved = state.write_chosen(asked_for, result);
            state.finish_save(saved, tx);
            state.open_waiting(tx);
        });
    }

    pub fn clear_recent(&mut self) {
        self.files.recent.clear(&mut self.prefs);
        self.refresh_menu();
    }

    pub fn remember_file(&mut self, path: &Path) {
        self.files.recent.remember(path, &mut self.prefs);
        self.refresh_menu();
    }

    pub fn dismiss_file_error(&mut self) {
        self.files.error = None;
    }

    /// Read `path` into the window. A failure keeps the open song and says why.
    pub fn open_path(&mut self, path: PathBuf) {
        let song = read_document(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| decode_song(&text).map_err(|error| error.to_string()));
        match song {
            Ok(song) => {
                self.replace_song(song, Some(path.clone()));
                self.remember_file(&path);
            }
            Err(reason) => self.show_file_error("open", &path, reason),
        }
    }

    /// Open the song the app was started with, or else the one that was open last.
    pub fn open_first(&mut self, launch_file: Option<PathBuf>) {
        if let Some(path) = launch_file.or_else(|| self.files.recent.newest()) {
            self.open_path(path);
        }
    }

    /// Put the song's name, edited dot and file on the window when any of them changed.
    pub fn sync_window_chrome(&mut self, tx: &mut Tx) {
        let chrome = WindowChrome {
            title: self.open.name(),
            edited: self.open.is_dirty(),
            file: self.open.path().map(Path::to_path_buf),
        };
        if self.files.chrome.as_ref() == Some(&chrome) {
            return;
        }
        tx.set_title(chrome.title.clone());
        tx.set_document_edited(chrome.edited);
        tx.set_represented_file(chrome.file.clone());
        self.files.chrome = Some(chrome);
    }

    /// The guard's decision on `action`. The question takes the place of an open Settings.
    fn guard_step(&mut self, action: Pending) -> Step {
        // Leaving the song closes an open lens, so that the question covers it.
        self.apply_lens_or_report();
        let step = self.files.guard.request(action, self.open.is_dirty());
        if step == Step::Ask {
            self.settings_dialog.open = false;
        }
        step
    }

    fn run(&mut self, action: Pending, tx: &mut Tx) {
        match action {
            Pending::NewSong => self.replace_song(new_document_song(), None),
            Pending::Browse => self.browse(tx),
            Pending::OpenFile(path) => self.open_path(path),
            Pending::CloseWindow => {
                self.abandon_export();
                tx.close_window();
            }
            Pending::Quit => {
                self.abandon_export();
                tx.quit();
            }
        }
    }

    fn browse(&mut self, tx: &mut Tx) {
        self.files.panel_open = true;
        let shown = self.shown_revision();
        let options = panel_options("Open Song", "Open", None);
        tx.open_file(options, move |state: &mut AppState, result, tx| {
            state.files.panel_open = false;
            state.open_chosen(shown, result, tx);
            state.open_waiting(tx);
        });
    }

    fn open_chosen(&mut self, shown: Shown, result: FileDialogResult, tx: &mut Tx) {
        match result {
            // An agent edited behind the panel: those changes are asked about too.
            Ok(Some(path)) if self.shown_revision() != shown => {
                self.request(Pending::OpenFile(path), tx);
            }
            Ok(Some(path)) => self.open_path(path),
            Ok(None) => {}
            Err(error) => self.show_panel_error("open", error.to_string()),
        }
    }

    fn open_waiting(&mut self, tx: &mut Tx) {
        if !self.files.panel_open
            && let Some(path) = self.files.waiting_open.take()
        {
            self.request(Pending::OpenFile(path), tx);
        }
    }

    fn shown_revision(&self) -> Shown {
        (self.open.id(), self.open.document().revision())
    }

    /// Save to the song's file, or ask for one.
    fn write_current(&mut self, tx: &mut Tx) {
        match self.open.path().map(Path::to_path_buf) {
            Some(path) => {
                let saved = self.write_song(path);
                self.finish_save(saved, tx);
            }
            None => self.save_as(tx),
        }
    }

    fn finish_save(&mut self, saved: bool, tx: &mut Tx) {
        if let Some(action) = self.files.guard.saved(saved) {
            self.run(action, tx);
        }
    }

    /// True when the current revision of the song `asked_for` reached the chosen file.
    fn write_chosen(&mut self, asked_for: DocumentId, result: FileDialogResult) -> bool {
        let chosen = match result {
            Ok(Some(chosen)) => chosen,
            Ok(None) => return false,
            Err(error) => {
                self.show_panel_error("save", error.to_string());
                return false;
            }
        };
        if self.open.id() != asked_for {
            let reason = "Another song was opened while the save panel was up.";
            self.show_panel_error("save", reason.into());
            return false;
        }
        let path = with_extension(&chosen);
        // The panel asked about replacing the chosen name, not the one with the extension.
        if path != chosen && path.exists() {
            let reason = "A file with that name exists. Choose it in the panel to replace it.";
            self.show_file_error("save", &path, reason.into());
            return false;
        }
        self.write_song(path)
    }

    fn write_song(&mut self, path: PathBuf) -> bool {
        match write_atomic(&path, encode_song(self.open.document().song())) {
            Ok(()) => {
                self.open.mark_saved(path.clone());
                self.remember_file(&path);
                true
            }
            Err(error) => {
                self.show_file_error("save", &path, error.to_string());
                false
            }
        }
    }

    fn replace_song(&mut self, song: Song, path: Option<PathBuf>) {
        self.open.replace(song, path);
        self.clear_agent_marks();
        self.refresh_score();
    }

    pub(crate) fn show_file_error(&mut self, verb: &str, path: &Path, reason: String) {
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        self.files.error = Some(FileError {
            title: format!("Couldn’t {verb} “{name}”"),
            reason,
        });
    }

    fn show_panel_error(&mut self, verb: &str, reason: String) {
        self.files.error = Some(FileError {
            title: format!("Couldn’t {verb} the song"),
            reason,
        });
    }

    fn suggested_file_name(&self) -> String {
        match self.open.path().and_then(Path::file_name) {
            Some(name) => name.to_string_lossy().into_owned(),
            None => format!("{}{EXTENSION}", file_stem_for(&self.open.name())),
        }
    }

    /// Keep a copy of the unsaved song where Open Recent finds it.
    fn write_recovery_copy(&mut self) -> bool {
        let Some(dir) = self.files.recovery_dir.clone() else {
            return false;
        };
        let path = unused_recovery_path(&dir, &file_stem_for(&self.open.name()));
        let written = std::fs::create_dir_all(&dir)
            .and_then(|()| write_atomic(&path, encode_song(self.open.document().song())));
        match written {
            Ok(()) => {
                self.remember_file(&path);
                true
            }
            Err(error) => {
                self.show_file_error("save", &path, error.to_string());
                false
            }
        }
    }
}

/// `App::on_close_request`.
pub fn close_requested(state: &mut AppState, tx: &mut Tx) -> CloseResponse {
    if may_leave(state, Pending::CloseWindow, tx) {
        state.abandon_export();
        CloseResponse::Close
    } else {
        CloseResponse::Defer
    }
}

/// `App::on_quit_request_with_reason`. A log-out or restart does not wait for an answer:
/// the unsaved song goes to a recovery copy instead.
pub fn quit_requested(state: &mut AppState, reason: QuitReason, tx: &mut Tx) -> QuitResponse {
    let leave = if reason == QuitReason::SessionEnd && state.open.is_dirty() {
        state.write_recovery_copy()
    } else {
        may_leave(state, Pending::Quit, tx)
    };
    if leave {
        state.abandon_export();
        QuitResponse::Quit
    } else {
        QuitResponse::Defer
    }
}

/// `App::on_open_files`: the window holds one song, so the first file opens.
pub fn files_opened(state: &mut AppState, paths: &[PathBuf], tx: &mut Tx) {
    let Some(path) = paths.first() else {
        return;
    };
    if state.files.panel_open {
        state.files.waiting_open = Some(path.clone());
    } else {
        state.request(Pending::OpenFile(path.clone()), tx);
    }
}

/// True when the window may go now; otherwise the question is up or a panel is in the way.
fn may_leave(state: &mut AppState, action: Pending, tx: &mut Tx) -> bool {
    if state.files.panel_open {
        return !state.open.is_dirty();
    }
    let step = state.guard_step(action);
    if step == Step::Ask {
        tx.focus_window("main");
    }
    matches!(step, Step::Run(_))
}

fn panel_options(title: &str, confirm: &str, file_name: Option<String>) -> FileDialogOptions {
    let options = FileDialogOptions {
        title: title.into(),
        file_name,
        ..FileDialogOptions::default()
    };
    options
        .filter("TabSlinger Song", &["tabslinger"])
        .confirm_label(confirm)
}

#[cfg(test)]
mod tests;
