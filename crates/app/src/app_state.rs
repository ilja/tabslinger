//! The window state: the score currently installed.

use tabslinger_core::sample_song;
use tabslinger_ui::ScoreView;

/// The window's state. Editing and cursor state will live here.
pub struct AppState {
    pub score: ScoreView,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            score: ScoreView::new(sample_song()),
        }
    }
}
