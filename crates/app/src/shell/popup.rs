//! The one popup that can be over the frame. It takes the keys from the song.

use crate::app_state::AppState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Popup {
    /// The track picker, with the track whose name is being typed.
    Tracks { renaming: Option<usize> },
}

impl AppState {
    /// Show `popup`, or hide it when it is already up. An open lens is applied first.
    pub fn toggle_popup(&mut self, popup: Popup) {
        if self.popup.as_ref() == Some(&popup) {
            self.popup = None;
        } else {
            self.show_popup(popup);
        }
    }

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
