use super::*;
use crate::{Attack, Fret, Note, new_document_song};

const A: EditorKey = EditorKey::Toggle(Toggle::Attack(Attack::Tap));
const F: EditorKey = EditorKey::Lens(LensKind::LeftFinger);

fn session() -> EditorSession {
    let mut session = EditorSession::new(Document::new(new_document_song()));
    session.set_string_keys(true);
    session
}

fn type_keys(session: &mut EditorSession, keys: &[EditorKey]) {
    for &key in keys {
        session.press(key).expect("key succeeds");
    }
}

fn notes(session: &EditorSession) -> Vec<Vec<(u8, Fret)>> {
    session.document().song().tracks[0].bars[0].voices[0]
        .beats
        .iter()
        .map(|beat| {
            let mut notes: Vec<Note> = beat.content.notes().collect();
            notes.sort_by_key(|note| note.string);
            notes.iter().map(|note| (note.string, note.fret)).collect()
        })
        .collect()
}

#[test]
fn a_string_letter_moves_the_typed_fret_and_advances_as_one_step() {
    let mut session = session();
    type_keys(&mut session, &[EditorKey::Digit(1), EditorKey::Digit(0), F]);
    assert_eq!(notes(&session), [vec![(4, Fret::Number(10))]]);
    assert_eq!(session.cursor().pos, Fraction::new(1, 4));
    assert_eq!(session.cursor().string, 1);
    assert_eq!(session.document().history().len(), 1);
    type_keys(&mut session, &[EditorKey::Undo]);
    assert_eq!(notes(&session), Vec::<Vec<(u8, Fret)>>::new());
}

#[test]
fn a_string_letter_takes_back_every_digit_typed_on_the_old_string() {
    let mut session = session();
    type_keys(&mut session, &[EditorKey::Digit(3), EditorKey::Right]);
    type_keys(&mut session, &[EditorKey::Left]);
    // 2 then 5 is above fret 24, so 5 replaces the 2.
    type_keys(&mut session, &[EditorKey::Digit(2), EditorKey::Digit(5), F]);
    assert_eq!(
        notes(&session),
        [vec![(1, Fret::Number(3)), (4, Fret::Number(5))]]
    );
    assert_eq!(session.document().history().len(), 2);
}

#[test]
fn shift_writes_a_chord_without_advancing() {
    let mut session = session();
    type_keys(
        &mut session,
        &[
            EditorKey::Digit(3),
            EditorKey::StringChord(1),
            EditorKey::Digit(5),
            EditorKey::StringChord(2),
        ],
    );
    assert_eq!(
        notes(&session),
        [vec![(1, Fret::Number(3)), (2, Fret::Number(5))]]
    );
    assert_eq!(session.cursor().pos, Fraction::ZERO);
    // Shift+F is the right finger key otherwise.
    type_keys(
        &mut session,
        &[EditorKey::Digit(7), EditorKey::Lens(LensKind::RightFinger)],
    );
    assert_eq!(notes(&session)[0][2], (4, Fret::Number(7)));
}

#[test]
fn letters_keep_their_meaning_without_a_fret_just_typed() {
    let mut off = EditorSession::new(Document::new(new_document_song()));
    type_keys(&mut off, &[EditorKey::Digit(3), A]);
    assert_eq!(notes(&off), [vec![(1, Fret::Number(3))]]);
    assert!(
        off.document().song().tracks[0].bars[0].voices[0].beats[0]
            .content
            .notes()
            .all(|note| note.marks.attack == Some(Attack::Tap))
    );

    let mut moved = session();
    type_keys(
        &mut moved,
        &[EditorKey::Digit(3), EditorKey::Down, EditorKey::Up, A],
    );
    assert_eq!(notes(&moved), [vec![(1, Fret::Number(3))]]);
    assert_eq!(moved.document().history().len(), 2);
    assert_eq!(
        moved.press(EditorKey::StringChord(2)).unwrap(),
        KeyEffect::Nothing
    );
}

#[test]
fn the_string_key_option_outlives_the_document() {
    let mut open = crate::OpenDocument::new(new_document_song());
    open.session_mut().set_string_keys(true);
    open.replace(new_document_song(), None);
    type_keys(open.session_mut(), &[EditorKey::Digit(3), F]);
    assert_eq!(notes(open.session()), [vec![(4, Fret::Number(3))]]);
}
