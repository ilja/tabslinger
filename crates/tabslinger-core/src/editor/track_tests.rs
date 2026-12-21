use super::{Cursor, EditError, EditorKey, EditorSession, KeyEffect};
use crate::{
    AddTrack, Author, Command, DeleteTrack, Document, Fraction, MoveTrack, SetVoicesEnabled,
    Tuning, sample_song,
};

fn run(session: &mut EditorSession, command: Command) {
    session
        .edit_document(|doc| doc.apply(Author::Agent, "agent", &command))
        .unwrap();
}

fn add(name: &str, at: Option<u32>) -> Command {
    Command::AddTrack(AddTrack {
        name: name.into(),
        instrument: String::new(),
        tuning: Tuning::STANDARD,
        capo: 0,
        at,
    })
}

fn voices(enabled: bool) -> Command {
    Command::SetVoicesEnabled(SetVoicesEnabled { enabled })
}

fn session() -> EditorSession {
    EditorSession::new(Document::new(sample_song()))
}

fn name_at_cursor(session: &EditorSession) -> &str {
    &session.document().song().tracks[session.cursor().track].name
}

#[test]
fn the_cursor_follows_its_track_through_edits_undo_and_redo() {
    let mut session = session();
    run(&mut session, add("Bass", None));
    assert_eq!(session.press(EditorKey::NextTrack), Ok(KeyEffect::Cursor));
    assert_eq!(session.press(EditorKey::NextTrack), Ok(KeyEffect::Nothing));
    assert_eq!(name_at_cursor(&session), "Bass");

    run(&mut session, add("Lead", Some(1)));
    assert_eq!(name_at_cursor(&session), "Bass");
    run(
        &mut session,
        Command::MoveTrack(MoveTrack { track: 3, to: 1 }),
    );
    assert_eq!(session.cursor().track, 0);
    assert_eq!(name_at_cursor(&session), "Bass");
    session.press(EditorKey::Undo).unwrap();
    assert_eq!(name_at_cursor(&session), "Bass");
    session.press(EditorKey::Redo).unwrap();
    assert_eq!(session.cursor().track, 0);

    run(&mut session, Command::DeleteTrack(DeleteTrack { track: 1 }));
    assert_eq!(session.cursor().track, 0);
    assert_eq!(name_at_cursor(&session), "Lead");
}

#[test]
fn voice_switching_is_refused_while_voices_are_off() {
    let mut session = session();
    let error = session.press(EditorKey::Voice(2)).unwrap_err();
    assert!(matches!(error, EditError::Command(ref e) if e.code() == "voices_disabled"));
    assert_eq!(session.cursor().voice, 0);
}

#[test]
fn an_empty_voice_starts_at_the_bar_start_when_typed_in() {
    let mut session = session();
    run(&mut session, voices(true));
    session.press(EditorKey::Right).unwrap();
    session.press(EditorKey::Right).unwrap();
    assert_ne!(session.cursor().pos, Fraction::ZERO);

    assert_eq!(session.press(EditorKey::Voice(2)), Ok(KeyEffect::Cursor));
    assert_eq!(session.cursor().pos, Fraction::ZERO);
    session.press(EditorKey::Digit(5)).unwrap();
    let bar = &session.document().song().tracks[0].bars[0];
    assert_eq!(bar.voices[1].starts(), vec![Fraction::ZERO]);

    // Undo empties the voice again; the cursor stays in it at the bar start.
    session.press(EditorKey::Undo).unwrap();
    assert_eq!(session.cursor().voice, 1);
    assert_eq!(session.cursor().pos, Fraction::ZERO);
    run(&mut session, voices(false));
    assert_eq!(session.cursor().voice, 0);
}

#[test]
fn switching_tracks_keeps_the_bar_and_drops_the_selection() {
    let mut session = session();
    run(&mut session, add("Bass", None));
    session.set_cursor(Cursor {
        bar: 2,
        ..Cursor::START
    });
    session.press(EditorKey::ExtendRight).unwrap();
    session.press(EditorKey::NextTrack).unwrap();
    assert_eq!(session.selection(), None);
    assert_eq!(session.cursor().bar, 2);
    assert_eq!(session.cursor().pos, Fraction::ZERO);
}
