//! The sample song as lens tests open and change it.

use serde_json::{Value, json};

use crate::{
    Author, Command, Cursor, Document, EditorSession, Fraction, Song, execute, sample_song,
};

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

/// The sample song after `commands`, with the cursor on string 1 at `pos` of `bar`.
pub(super) fn session_after(commands: &[Value], bar: usize, pos: Fraction) -> EditorSession {
    let mut document = Document::new(sample_song());
    for command in commands {
        let command: Command = serde_json::from_value(command.clone()).expect("a command");
        document
            .apply(Author::Agent, "Agent", &command)
            .expect("the command applies");
    }
    let mut session = EditorSession::new(document);
    session.set_cursor(Cursor {
        track: 0,
        bar,
        voice: 0,
        pos,
        string: 1,
    });
    session
}

/// `mark` on the first beat of bar 1, carried by a second voice only.
pub(super) fn second_voice_mark(mark: Value) -> [Value; 3] {
    [
        json!({"tool": "set_voices_enabled", "enabled": true}),
        json!({"tool": "write_beat", "bar": 1, "pos": "0", "voice": 2,
               "length": "1/2", "notes": [{"string": 6, "fret": 0}]}),
        json!({"tool": "set_mark", "bar": 1, "pos": "0", "voice": 2, "mark": mark}),
    ]
}
