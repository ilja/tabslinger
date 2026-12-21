//! The one popup that can be over the frame. It takes the keys from the song.

use tabslinger_core::{DocumentId, TrackId};

use crate::app_state::AppState;
use crate::shell::command_palette::CommandSearch;

#[derive(Debug, Clone)]
pub enum Popup {
    /// The track picker, with the track whose name is being typed.
    Tracks {
        renaming: Option<(DocumentId, TrackId)>,
    },
    Commands(CommandSearch),
    /// The key sheet.
    Keys,
    /// The list of playability notes.
    Warnings,
    About,
}

impl AppState {
    /// Show `popup` over the frame, unless a dialog holds the window. An open lens is
    /// left first.
    pub fn show_popup(&mut self, popup: Popup) {
        if self.has_modal() {
            return;
        }
        self.apply_lens_or_report();
        self.popup = Some(popup);
    }

    pub fn close_popup(&mut self) {
        self.popup = None;
    }
}
