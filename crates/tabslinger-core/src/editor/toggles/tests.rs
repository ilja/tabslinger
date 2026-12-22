use super::*;
use crate::{
    Cursor, Document, EditorKey, Fraction, Strum, beat_text, new_document_song, plain_sample_song,
};

fn session() -> EditorSession {
    EditorSession::new(Document::new(plain_sample_song()))
}

/// The sample with the cursor on bar `bar` (1-based), `pos` and `string`.
fn at(bar: usize, pos: (i64, i64), string: u8) -> EditorSession {
    let mut session = session();
    session.set_cursor(Cursor {
        track: 0,
        bar: bar - 1,
        voice: 0,
        pos: Fraction::new(pos.0, pos.1),
        string,
    });
    session
}

fn press(session: &mut EditorSession, toggle: Toggle) -> KeyEffect {
    session
        .press(EditorKey::Toggle(toggle))
        .expect("key succeeds")
}

fn lens(session: &mut EditorSession, lens: LensKind) -> KeyEffect {
    session.press(EditorKey::Lens(lens)).expect("key succeeds")
}

fn text(session: &EditorSession, bar: usize, beat: usize) -> String {
    beat_text(&session.document().song().tracks[0].bars[bar - 1].voices[0].beats[beat])
}

/// The texts the cursor's beat goes through when `toggle` is pressed `times` times.
fn cycle(session: &mut EditorSession, toggle: Toggle, times: usize) -> Vec<String> {
    let Address { bar, beat, .. } = session.cursor_address();
    (0..times)
        .map(|_| {
            press(session, toggle);
            text(session, bar + 1, beat).replace("length 1/8 notes ", "")
        })
        .collect()
}

#[test]
fn note_keys_toggle_and_cycle_on_the_cursor_note() {
    let cases: [(Toggle, &[&str]); 12] = [
        (Toggle::HammerPull, &["4:7{legato}", "4:7"]),
        (
            Toggle::Vibrato,
            &["4:7{vib slight}", "4:7{vib wide}", "4:7"],
        ),
        (Toggle::Trill, &["4:7{trill 9 1/16}", "4:7"]),
        (Toggle::Attack(Attack::Tap), &["4:7{tap}", "4:7"]),
        (Toggle::Attack(Attack::Slap), &["4:7{slap}", "4:7"]),
        (Toggle::Attack(Attack::Pop), &["4:7{pop}", "4:7"]),
        (Toggle::PalmMute, &["4:7{pm}", "4:7"]),
        (Toggle::LetRing, &["4:7{let-ring}", "4:7"]),
        (Toggle::Ghost, &["4:7{ghost}", "4:7"]),
        (Toggle::Accent, &["4:7{accent}", "4:7{accent heavy}", "4:7"]),
        (Toggle::Staccato, &["4:7{staccato}", "4:7"]),
        (Toggle::Dead, &["4:x", "4:7"]),
    ];
    for (toggle, expected) in cases {
        let mut session = at(1, (1, 8), 4);
        assert_eq!(
            cycle(&mut session, toggle, expected.len()),
            expected,
            "{toggle:?}"
        );
    }
}

#[test]
fn beat_keys_cycle_on_the_cursor_beat() {
    let cases: [(Toggle, &[&str]); 3] = [
        (
            Toggle::TremoloPicking,
            &[
                "4:7 beat{trem 1/32}",
                "4:7 beat{trem 1/16}",
                "4:7 beat{trem 1/8}",
                "4:7",
            ],
        ),
        (
            Toggle::Strum,
            &["4:7 beat{strum down}", "4:7 beat{strum up}", "4:7"],
        ),
        (Toggle::Fermata, &["4:7 beat{fermata}", "4:7"]),
    ];
    for (toggle, expected) in cases {
        let mut session = at(1, (1, 8), 4);
        assert_eq!(
            cycle(&mut session, toggle, expected.len()),
            expected,
            "{toggle:?}"
        );
    }
}

#[test]
fn a_toggle_on_a_selection_sets_all_and_clears_only_when_all_have_it() {
    let mut session = at(1, (0, 1), 5);
    press(&mut session, Toggle::PalmMute);
    session.press(EditorKey::ExtendRight).unwrap();
    let history = session.document().history().len();

    press(&mut session, Toggle::PalmMute);
    assert_eq!(text(&session, 1, 0), "length 1/8 notes 5:9{pm}");
    assert_eq!(text(&session, 1, 1), "length 1/8 notes 4:7{pm}");
    assert_eq!(session.document().history().len(), history + 1);

    press(&mut session, Toggle::PalmMute);
    assert_eq!(text(&session, 1, 0), "length 1/8 notes 5:9");
    assert_eq!(text(&session, 1, 1), "length 1/8 notes 4:7");
}

#[test]
fn a_cycle_on_a_mixed_selection_starts_over_and_skips_what_cannot_take_it() {
    // Bar 5, beats 3 and 4: a fretted note and a muted one.
    let mut session = at(5, (1, 4), 5);
    press(&mut session, Toggle::Vibrato);
    press(&mut session, Toggle::Vibrato);
    session.press(EditorKey::ExtendRight).unwrap();
    press(&mut session, Toggle::Vibrato);
    assert_eq!(text(&session, 5, 2), "length 1/8 notes 5:10");
    assert_eq!(text(&session, 5, 3), "length 1/8 notes 5:x");
    press(&mut session, Toggle::Vibrato);
    assert_eq!(text(&session, 5, 2), "length 1/8 notes 5:10{vib slight}");
}

#[test]
fn a_hammer_on_without_a_next_note_is_refused() {
    let mut session = at(7, (1, 2), 1);
    let error = session
        .press(EditorKey::Toggle(Toggle::HammerPull))
        .unwrap_err();
    assert!(
        error.to_string().contains("has no note on string 1"),
        "{error}"
    );
}

#[test]
fn dead_gives_each_string_its_fret_back_or_the_open_string() {
    let mut session = at(2, (0, 1), 2);
    session.press(EditorKey::ExtendRight).unwrap();
    press(&mut session, Toggle::Dead);
    assert_eq!(text(&session, 2, 0), "length 1/2 notes 2:x 3:x 4:x 5:x");
    press(&mut session, Toggle::Dead);
    assert_eq!(text(&session, 2, 0), "length 1/2 notes 2:8 3:9 4:9 5:7");
    assert_eq!(text(&session, 2, 1), "length 1/8 notes 3:7");

    // A muted note that X did not make.
    let mut session = at(5, (3, 8), 5);
    press(&mut session, Toggle::Dead);
    assert_eq!(text(&session, 5, 3), "length 1/8 notes 5:0");
}

#[test]
fn dead_writes_a_muted_note_on_an_empty_string() {
    let mut session = at(1, (0, 1), 1);
    press(&mut session, Toggle::Dead);
    assert_eq!(text(&session, 1, 0), "length 1/8 notes 1:x 5:9");

    let mut session = EditorSession::new(Document::new(new_document_song()));
    press(&mut session, Toggle::Dead);
    assert_eq!(text(&session, 1, 0), "length 1/4 notes 1:x");
}

#[test]
fn a_hairpin_goes_on_one_beat_or_on_a_selection() {
    let mut session = at(1, (0, 1), 5);
    for mark in [" beat{cresc}", " beat{dim}", ""] {
        press(&mut session, Toggle::Hairpin);
        assert_eq!(text(&session, 1, 0), format!("length 1/8 notes 5:9{mark}"));
        assert_eq!(text(&session, 1, 1), "length 1/8 notes 4:7");
    }
    session.press(EditorKey::ExtendRight).unwrap();
    for mark in [" beat{cresc}", " beat{dim}", ""] {
        press(&mut session, Toggle::Hairpin);
        assert_eq!(text(&session, 1, 0), format!("length 1/8 notes 5:9{mark}"));
        assert_eq!(text(&session, 1, 1), format!("length 1/8 notes 4:7{mark}"));
    }
}

#[test]
fn lens_keys_name_the_note_and_change_nothing() {
    let kinds = [
        LensKind::Slide,
        LensKind::Bend,
        LensKind::Whammy,
        LensKind::Grace,
        LensKind::Harmonic,
        LensKind::Rasgueado,
        LensKind::LeftFinger,
        LensKind::RightFinger,
        LensKind::Dynamic,
        LensKind::Tuplet,
    ];
    for kind in kinds {
        let mut session = at(1, (1, 8), 4);
        let expected = KeyEffect::OpenLens {
            lens: kind,
            at: session.cursor().note_position(),
        };
        assert_eq!(lens(&mut session, kind), expected);
        assert_eq!(session.document().revision(), 0);
    }
}

#[test]
fn a_lens_needs_something_to_work_on() {
    // An empty string: no note lens, but the beat's lenses open.
    let mut session = at(1, (1, 8), 1);
    assert_eq!(lens(&mut session, LensKind::Bend), KeyEffect::Nothing);
    assert_ne!(lens(&mut session, LensKind::Whammy), KeyEffect::Nothing);
    // The append point of the short bar 4: no beat yet.
    let mut session = at(4, (7, 8), 1);
    assert_eq!(lens(&mut session, LensKind::Tuplet), KeyEffect::Nothing);
}

#[test]
fn a_trill_two_frets_above_the_neck_is_refused() {
    let mut session = EditorSession::new(Document::new(new_document_song()));
    for digit in [2, 3] {
        session.press(EditorKey::Digit(digit)).unwrap();
    }
    let error = session.press(EditorKey::Toggle(Toggle::Trill)).unwrap_err();
    assert!(error.to_string().contains("fret 23"), "{error}");
    assert_eq!(text(&session, 1, 0), "length 1/4 notes 1:23");
}

fn agent(session: &mut EditorSession, command: serde_json::Value) {
    let command: crate::Command = serde_json::from_value(command).expect("a command");
    session
        .edit_document(|document| document.apply(crate::Author::Agent, "Agent", &command))
        .expect("the command applies");
}

#[test]
fn a_muted_fret_follows_its_bar_and_is_forgotten_when_its_beat_changes() {
    let mut session = at(2, (0, 1), 5);
    press(&mut session, Toggle::Dead);
    agent(
        &mut session,
        serde_json::json!({"tool": "insert_bars", "bar": 1, "count": 1}),
    );
    session.set_cursor(Cursor {
        bar: 2,
        ..session.cursor()
    });
    press(&mut session, Toggle::Dead);
    assert_eq!(text(&session, 3, 0), "length 1/2 notes 2:8 3:9 4:9 5:7");

    press(&mut session, Toggle::Dead);
    let note = |tool| serde_json::json!({"tool": tool, "bar": 3, "pos": "0", "string": 5});
    agent(&mut session, note("delete_note"));
    let mut muted = note("set_note");
    muted["fret"] = "x".into();
    agent(&mut session, muted);
    press(&mut session, Toggle::Dead);
    assert!(
        text(&session, 3, 0).contains("5:0"),
        "{}",
        text(&session, 3, 0)
    );
}

#[test]
fn alternate_picking_goes_down_on_the_beat_and_up_between() {
    let mut session = at(1, (0, 1), 6);
    for _ in 0..3 {
        session.press(EditorKey::ExtendRight).expect("key succeeds");
    }
    press(&mut session, Toggle::AlternatePicking);
    let strokes = |session: &EditorSession| {
        (0..4)
            .map(|beat| {
                session.document().song().tracks[0].bars[0].voices[0].beats[beat]
                    .marks
                    .pick_stroke
            })
            .collect::<Vec<_>>()
    };
    let (down, up) = (Some(Strum::Down), Some(Strum::Up));
    assert_eq!(strokes(&session), [down, up, down, up]);
    press(&mut session, Toggle::AlternatePicking);
    assert_eq!(strokes(&session), [None; 4]);
}
