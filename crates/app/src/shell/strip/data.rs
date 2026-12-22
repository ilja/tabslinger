//! The strip's picture of the song, built once per document revision and track.

use std::rc::Rc;

use tabslinger_core::{DocumentId, OpenDocument, OverviewBar, Revision, overview};

use super::window::StripWindow;

#[derive(Debug, Default)]
pub struct StripData {
    of: Option<(DocumentId, Revision, usize)>,
    pub bars: Rc<[OverviewBar]>,
    pub(super) window: StripWindow,
}

impl StripData {
    /// Read the current track again when the document, its revision or the track changed.
    pub fn follow(&mut self, open: &OpenDocument) {
        let track = open.session().cursor().track;
        let now = (open.id(), open.document().revision(), track);
        if self.of != Some(now) {
            if self.of.is_some_and(|(document, ..)| document != open.id()) {
                self.window = StripWindow::default();
            }
            self.of = Some(now);
            self.bars = overview(open.document().song(), track).into();
        }
    }

    /// Changes whenever `bars` does.
    pub fn version(&self) -> Option<(DocumentId, Revision, usize)> {
        self.of
    }
}
