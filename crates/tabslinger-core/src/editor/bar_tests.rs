use super::*;
use crate::{new_document_song, sample_song};

fn blank() -> EditorSession {
    EditorSession::new(Document::new(new_document_song()))
}

fn press(session: &mut EditorSession, key: EditorKey) -> KeyEffect {
    session.press(key).expect("key succeeds")
}

fn bar_count(session: &EditorSession) -> usize {
    session.document().song().bars.len()
}

fn labels(session: &EditorSession) -> Vec<String> {
    let history = session.document().history();
    history.iter().map(|step| step.label.clone()).collect()
}

fn last_of_sample() -> EditorSession {
    let mut session = EditorSession::new(Document::new(sample_song()));
    let bar = sample_song().bars.len() - 1;
    let end = session.cursor_at(bar, usize::MAX, None);
    session.set_cursor(end);
    session
}

#[test]
fn right_after_the_last_beat_of_the_full_last_bar_appends_a_bar() {
    let mut session = last_of_sample();
    let bars = bar_count(&session);
    // To the last beat of the bar.
    while session.cursor().bar == bars - 1
        && press(&mut session, EditorKey::Right) != KeyEffect::Nothing
    {}
    assert_eq!(bar_count(&session), bars + 1);
    assert_eq!(
        (session.cursor().bar, session.cursor().pos),
        (bars, Fraction::ZERO)
    );
    assert_eq!(labels(&session), ["Add bar"]);
    press(&mut session, EditorKey::Undo);
    assert_eq!(bar_count(&session), bars);
}

#[test]
fn right_from_the_append_point_appends_but_never_from_an_empty_last_bar() {
    let mut session = blank();
    let bars = bar_count(&session);
    let last = session.cursor_at(bars - 1, 0, None);
    session.set_cursor(last);
    assert_eq!(press(&mut session, EditorKey::Right), KeyEffect::Nothing);
    assert_eq!(bar_count(&session), bars);

    press(&mut session, EditorKey::Digit(3));
    press(&mut session, EditorKey::Right);
    assert_eq!(bar_count(&session), bars, "to the append point");
    press(&mut session, EditorKey::Right);
    assert_eq!(bar_count(&session), bars + 1);
    assert_eq!(session.cursor().bar, bars);
    assert_eq!(press(&mut session, EditorKey::Right), KeyEffect::Nothing);
}

#[test]
fn a_string_key_that_advances_past_the_last_bar_appends_a_bar() {
    let mut session = blank();
    session.set_string_keys(true);
    let bars = bar_count(&session);
    let last = session.cursor_at(bars - 1, 0, None);
    session.set_cursor(last);
    // A whole note fills the bar.
    press(&mut session, EditorKey::NoteLength(1));
    press(&mut session, EditorKey::Digit(3));
    press(
        &mut session,
        EditorKey::Toggle(Toggle::Attack(crate::Attack::Tap)),
    );
    assert_eq!(bar_count(&session), bars + 1);
    assert_eq!(session.cursor().bar, bars);
}

fn sample_at(bar: usize) -> EditorSession {
    let mut session = EditorSession::new(Document::new(sample_song()));
    let at = session.cursor_at(bar, 0, None);
    session.set_cursor(at);
    session
}

fn bars(session: &EditorSession) -> &[Bar] {
    &session.document().song().tracks[0].bars
}

#[test]
fn insert_bar_before_and_after_add_an_empty_bar_and_move_to_it() {
    let original = sample_song().tracks[0].bars.clone();

    let mut session = sample_at(2);
    press(&mut session, EditorKey::InsertBarBefore);
    assert_eq!(bars(&session)[2], Bar::empty());
    assert_eq!(bars(&session)[3], original[2]);
    assert_eq!(session.cursor().bar, 2);
    assert_eq!(labels(&session), ["Insert bar"]);

    let mut session = sample_at(2);
    press(&mut session, EditorKey::InsertBarAfter);
    assert_eq!(bars(&session)[3], Bar::empty());
    assert_eq!(bars(&session)[2], original[2]);
    assert_eq!(
        (session.cursor().bar, session.cursor().pos),
        (3, Fraction::ZERO)
    );
}

#[test]
fn delete_and_clear_bar_take_every_bar_the_selection_touches() {
    let original = sample_song().tracks[0].bars.clone();
    let select_bars_2_and_3 = || {
        let mut session = sample_at(1);
        let anchor = session.cursor_at(1, 1, None);
        let focus = session.cursor_at(2, 0, None);
        session.select_range(anchor, focus);
        session
    };

    let mut session = select_bars_2_and_3();
    press(&mut session, EditorKey::DeleteBar);
    assert_eq!(bars(&session).len(), original.len() - 2);
    assert_eq!(bars(&session)[1], original[3]);
    assert_eq!((session.cursor().bar, session.selection()), (1, None));
    assert_eq!(labels(&session), ["Delete 2 bars"]);

    let mut session = select_bars_2_and_3();
    press(&mut session, EditorKey::ClearBar);
    assert_eq!(bars(&session).len(), original.len());
    assert_eq!(bars(&session)[1], Bar::empty());
    assert_eq!(bars(&session)[2], Bar::empty());
    assert_eq!(bars(&session)[3], original[3]);
    assert_eq!(labels(&session), ["Clear 2 bars"]);

    let mut session = sample_at(0);
    press(&mut session, EditorKey::ClearBar);
    assert_eq!(press(&mut session, EditorKey::ClearBar), KeyEffect::Nothing);
    assert_eq!(labels(&session), ["Clear bar"]);
}

#[test]
fn the_last_remaining_bar_is_not_deleted() {
    let mut session = blank();
    for _ in 0..3 {
        press(&mut session, EditorKey::DeleteBar);
    }
    assert_eq!(
        press(&mut session, EditorKey::DeleteBar),
        KeyEffect::Nothing
    );
    assert_eq!(bar_count(&session), 1);
}

#[test]
fn insert_time_and_delete_time_shift_the_rest_of_the_bar() {
    let original = sample_song().tracks[0].bars[0].voices[0].beats.clone();
    let mut session = sample_at(0);
    press(&mut session, EditorKey::DeleteTime);
    assert_eq!(bars(&session)[0].voices[0].beats[0], original[1]);
    press(&mut session, EditorKey::Undo);
    press(&mut session, EditorKey::InsertTime);
    assert_eq!(
        bars(&session)[0].voices[0].beats[1].duration,
        original[0].duration
    );
}
