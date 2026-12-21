//! The window state: the editing session and the score currently shown.

use tabslinger_core::{
    Document, EditError, EditorKey, EditorSession, KeyEffect, Revision, Song, new_document_song,
    sample_song,
};
use tabslinger_ui::ScoreView;

/// The window's state.
pub struct AppState {
    pub session: EditorSession,
    pub score: ScoreView,
    shown: Revision,
}

impl AppState {
    /// A session on `song`; the score shows it with the cursor.
    pub fn with_song(song: Song) -> Self {
        let session = EditorSession::new(Document::new(song));
        let mut score = ScoreView::new(session.document().song().clone());
        score.set_cursor(Some(session.cursor_address()));
        let shown = session.document().revision();
        Self {
            session,
            score,
            shown,
        }
    }

    /// `new_document_song()`.
    pub fn blank() -> Self {
        Self::with_song(new_document_song())
    }

    /// Press one key; re-engrave when the revision changed; always update the cursor.
    pub fn press(&mut self, key: EditorKey) -> Result<KeyEffect, EditError> {
        let effect = self.session.press(key)?;
        let revision = self.session.document().revision();
        if revision != self.shown {
            self.shown = revision;
            self.score = ScoreView::new(self.session.document().song().clone());
        }
        self.score.set_cursor(Some(self.session.cursor_address()));
        Ok(effect)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::with_song(sample_song())
    }
}
