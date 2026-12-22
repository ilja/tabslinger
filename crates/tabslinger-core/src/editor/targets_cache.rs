//! The lens targets of the session, kept until the song, cursor or selection changes: every
//! redraw reads them, and a long selection costs milliseconds to read.

use std::sync::{Arc, Mutex};

use super::{Cursor, EditorSession, Selection};
use crate::{LensTargets, Revision};

type Key = (Revision, Cursor, Option<Selection>);

#[derive(Debug, Default)]
pub(super) struct TargetsCache(Mutex<Option<(Key, Arc<LensTargets>)>>);

impl EditorSession {
    /// [`LensTargets::of`] this session, read again only after a change.
    pub fn targets(&self) -> Arc<LensTargets> {
        let key = (self.document.revision(), self.cursor, self.selection);
        let mut held = self.targets.0.lock().expect("no panic while held");
        if let Some((_, targets)) = held.as_ref().filter(|held| held.0 == key) {
            return targets.clone();
        }
        let targets = Arc::new(LensTargets::of(self));
        *held = Some((key, targets.clone()));
        targets
    }
}
