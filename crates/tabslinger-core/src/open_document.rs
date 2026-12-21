//! Id of an open document: "d1", "d2", ... per app run.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::{Document, EditorSession, Revision, Song};

/// Id of an open document: "d1", "d2", ... per app run.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct DocumentId(u64);

impl DocumentId {
    /// The number after the "d".
    pub fn number(self) -> u64 {
        self.0
    }
}

impl fmt::Display for DocumentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "d{}", self.0)
    }
}

/// The one document an app window edits: session, id, file and dirty state. Pure: paths are
/// values, nothing here touches the disk.
pub struct OpenDocument {
    session: EditorSession,
    id: DocumentId,
    path: Option<PathBuf>,
    /// The revision that matches the file (or the fresh document).
    clean_revision: Revision,
    next_id: u64,
}

impl OpenDocument {
    /// Id d1, no path, clean at revision 0.
    pub fn new(song: Song) -> Self {
        Self {
            session: EditorSession::new(Document::new(song)),
            id: DocumentId(1),
            path: None,
            clean_revision: 0,
            next_id: 2,
        }
    }

    pub fn id(&self) -> DocumentId {
        self.id
    }

    /// True when `text` is this document's id ("d2").
    pub fn is(&self, text: &str) -> bool {
        text == self.id.to_string()
    }

    pub fn session(&self) -> &EditorSession {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut EditorSession {
        &mut self.session
    }

    pub fn document(&self) -> &Document {
        self.session.document()
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// What the window and its questions call the song: its title, else its file name.
    pub fn name(&self) -> String {
        let title = self.document().song().title.trim();
        if !title.is_empty() {
            return title.to_owned();
        }
        self.path.as_deref().and_then(Path::file_stem).map_or_else(
            || "Untitled".to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        )
    }

    /// Revision differs from the clean revision.
    pub fn is_dirty(&self) -> bool {
        self.document().revision() != self.clean_revision
    }

    /// new_document and open: a fresh session (cursor at START) on `song`, the next id,
    /// revision 0, clean, `path`. Returns the new id.
    pub fn replace(&mut self, song: Song, path: Option<PathBuf>) -> DocumentId {
        let id = DocumentId(self.next_id);
        self.next_id += 1;
        let string_keys = self.session.string_keys();
        self.session = EditorSession::new(Document::new(song));
        self.session.set_string_keys(string_keys);
        self.id = id;
        self.path = path;
        self.clean_revision = 0;
        id
    }

    /// After the shell wrote the current revision to `path`: remember the path, mark clean.
    /// Returns the saved revision. The id stays.
    pub fn mark_saved(&mut self, path: PathBuf) -> Revision {
        let revision = self.document().revision();
        self.path = Some(path);
        self.clean_revision = revision;
        revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Author, BeatPosition, Command, Fraction, Fret, NoteInput, NoteValue, WriteBeat,
        new_document_song,
    };

    #[test]
    fn the_name_is_the_title_else_the_file_else_untitled() {
        let mut open = OpenDocument::new(new_document_song());
        assert_eq!(open.name(), "Untitled");
        open.mark_saved(PathBuf::from("/tmp/riff.tabslinger"));
        assert_eq!(open.name(), "riff");
        open.replace(crate::sample_song(), None);
        assert_eq!(open.name(), "Night Signal");
    }

    #[test]
    fn new_document_ids_dirty_state_and_save_tracking() {
        let mut open = OpenDocument::new(new_document_song());
        assert_eq!(open.id().to_string(), "d1");
        assert!(open.is("d1"));
        assert!(!open.is("d2"));
        assert!(!open.is_dirty());
        assert_eq!(open.path(), None);
        assert_eq!(open.document().revision(), 0);

        let command = Command::WriteBeat(WriteBeat {
            at: BeatPosition {
                track: 1,
                bar: 1,
                voice: 1,
                pos: Fraction::ZERO,
            },
            value: NoteValue::plain(4),
            notes: vec![NoteInput {
                string: 1,
                fret: Fret::Number(3),
            }],
        });
        open.session_mut()
            .edit_document(|doc| doc.apply(Author::User, "Write fret 3", &command))
            .unwrap();
        assert!(open.is_dirty());

        let saved = open.mark_saved(PathBuf::from("/tmp/a.tabslinger"));
        assert_eq!(saved, 1);
        assert!(!open.is_dirty());
        assert_eq!(open.path(), Some(Path::new("/tmp/a.tabslinger")));
        assert_eq!(open.id().to_string(), "d1");

        let id = open.replace(new_document_song(), None);
        assert_eq!(id.to_string(), "d2");
        assert_eq!(open.id(), id);
        assert_eq!(open.document().revision(), 0);
        assert!(!open.is_dirty());
        assert_eq!(open.path(), None);
        assert!(!open.is("d1"));
        assert!(open.is("d2"));
    }
}
