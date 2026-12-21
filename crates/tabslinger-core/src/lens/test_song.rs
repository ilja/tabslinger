//! The sample song as lens tests open and change it.

use crate::{Command, Cursor, Document, EditorSession, Fraction, Song, execute, sample_song};

pub(super) fn session_at(bar: usize, pos: Fraction, string: u8) -> EditorSession {
    let mut session = EditorSession::new(Document::new(sample_song()));
    session.set_cursor(Cursor {
        track: 0,
        bar,
        voice: 0,
        pos,
        string,
    });
    session
}

pub(super) fn song_after(commands: &[Command]) -> Song {
    let mut song = sample_song();
    for command in commands {
        execute(&mut song, command).expect("a lens writes valid commands");
    }
    song
}
