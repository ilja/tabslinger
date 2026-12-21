//! The selection stays on existing beats, whatever is pressed, pointed at or edited by an agent.

use proptest::prelude::*;
use tabslinger_core::{
    Attack, Author, Command, DeleteBars, Document, EditorKey, EditorSession, InsertBars, Toggle,
    decode_song, encode_song, sample_song,
};

#[derive(Clone, Debug)]
enum Op {
    Key(EditorKey),
    Click(usize, usize),
    Drag((usize, usize), (usize, usize)),
    ShiftClick(usize, usize),
    Agent(Command),
}

fn key() -> impl Strategy<Value = EditorKey> {
    prop_oneof![
        (0u8..=9).prop_map(EditorKey::Digit),
        (1u8..=8).prop_map(EditorKey::NoteLength),
        prop::sample::select(vec![
            EditorKey::Left,
            EditorKey::Right,
            EditorKey::Up,
            EditorKey::Down,
            EditorKey::Halve,
            EditorKey::Double,
            EditorKey::Dot,
            EditorKey::Tie,
            EditorKey::Rest,
            EditorKey::Delete,
            EditorKey::Pad,
            EditorKey::Undo,
            EditorKey::Redo,
        ]),
        prop::sample::select(vec![
            EditorKey::ExtendLeft,
            EditorKey::ExtendRight,
            EditorKey::SelectAll,
            EditorKey::ClearSelection,
        ]),
        technique_key(),
    ]
}

fn technique_key() -> impl Strategy<Value = EditorKey> {
    prop::sample::select(vec![
        Toggle::HammerPull,
        Toggle::Vibrato,
        Toggle::Trill,
        Toggle::Attack(Attack::Tap),
        Toggle::PalmMute,
        Toggle::LetRing,
        Toggle::Dead,
        Toggle::Ghost,
        Toggle::Accent,
        Toggle::Staccato,
        Toggle::TremoloPicking,
        Toggle::Strum,
        Toggle::Hairpin,
        Toggle::Fermata,
    ])
    .prop_map(EditorKey::Toggle)
}

fn point() -> impl Strategy<Value = (usize, usize)> {
    (0usize..10, 0usize..10)
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        6 => key().prop_map(Op::Key),
        1 => point().prop_map(|(bar, beat)| Op::Click(bar, beat)),
        1 => (point(), point()).prop_map(|(from, to)| Op::Drag(from, to)),
        1 => point().prop_map(|(bar, beat)| Op::ShiftClick(bar, beat)),
        1 => (1u32..=10, 1u32..=8).prop_map(|(bar, count)| {
            Op::Agent(Command::DeleteBars(DeleteBars { bar, count }))
        }),
        1 => (1u32..=10, 1u32..=2).prop_map(|(bar, count)| {
            Op::Agent(Command::InsertBars(InsertBars { bar, count }))
        }),
    ]
}

fn run(session: &mut EditorSession, op: &Op) {
    // Refused keys and commands are part of the sequence; they must leave it valid too.
    match op {
        Op::Key(key) => drop(session.press(*key)),
        Op::Click(bar, beat) => session.set_cursor(session.cursor_at(*bar, *beat, None)),
        Op::Drag(from, to) => session.select_range(
            session.cursor_at(from.0, from.1, None),
            session.cursor_at(to.0, to.1, None),
        ),
        Op::ShiftClick(bar, beat) => session.extend_to(session.cursor_at(*bar, *beat, None)),
        Op::Agent(command) => {
            drop(session.edit_document(|document| document.apply(Author::Agent, "agent", command)))
        }
    }
}

proptest! {
    #[test]
    fn selection_ends_are_existing_beats_and_focus_is_the_cursor(
        ops in prop::collection::vec(op(), 1..60)
    ) {
        let mut session = EditorSession::new(Document::new(sample_song()));
        for op in &ops {
            run(&mut session, op);
            let Some(selection) = session.selection() else {
                continue;
            };
            let cursor = session.cursor();
            let bars = &session.document().song().tracks[cursor.track].bars;
            for end in [selection.anchor, selection.focus] {
                let beat = bars
                    .get(end.bar)
                    .and_then(|bar| bar.voices.get(cursor.voice))
                    .and_then(|voice| voice.beat_at(end.pos));
                prop_assert!(beat.is_some(), "{end:?} after {op:?}");
            }
            prop_assert_eq!((selection.focus.bar, selection.focus.pos), (cursor.bar, cursor.pos));
            prop_assert!(session.selected_beats().next().is_some());
        }
    }

    #[test]
    fn whatever_the_keys_made_saves_and_loads(ops in prop::collection::vec(op(), 1..60)) {
        let mut session = EditorSession::new(Document::new(sample_song()));
        for op in &ops {
            run(&mut session, op);
        }
        let song = session.document().song();
        prop_assert_eq!(&decode_song(&encode_song(song)), &Ok(song.clone()));
    }
}
