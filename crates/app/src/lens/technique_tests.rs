//! The grace, tuplet, chooser and text lenses, driven with real key and pointer events.

use rune::{Key, Mods, Runtime};
use tabslinger_core::{
    Beat, Dynamic, Fraction, Fret, GraceTransition, Hairpin, LeftFinger, LensKind, MarkText,
    Ottava, Rasgueado, RightFinger, Strum, Swell, Wah,
};

use super::tests::{click, element, note, press, runtime_at, send, typed};
use crate::app_state::AppState;

/// The bent half note of bar 6, on string 2.
fn half_note() -> Runtime<AppState> {
    runtime_at(5, Fraction::new(1, 4), 2)
}

fn beat(rt: &Runtime<AppState>, bar: usize, beat: usize) -> Beat {
    rt.state.open.document().song().tracks[0].bars[bar].voices[0].beats[beat].clone()
}

fn revision(rt: &Runtime<AppState>) -> u64 {
    rt.state.open.document().revision()
}

fn keys(rt: &mut Runtime<AppState>, text: &str) {
    for key in text.chars() {
        typed(rt, &key.to_string());
    }
}

fn shift(rt: &mut Runtime<AppState>, text: &str) {
    send(rt, Key::Text(text.into()), Mods::SHIFT);
}

/// The lens is open, its draft is on the score only, and Escape leaves no trace.
fn assert_cancels(rt: &mut Runtime<AppState>) {
    assert!(!rt.state.draft_commands().is_empty());
    assert_eq!(revision(rt), 0);
    press(rt, Key::Escape);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(revision(rt), 0);
}

#[test]
fn grace_notes_are_typed_chained_and_applied_as_one_step() {
    let mut rt = half_note();
    typed(&mut rt, "g");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Grace));
    keys(&mut rt, "8h");
    press(&mut rt, Key::Right);
    press(&mut rt, Key::Down);
    keys(&mut rt, "12o]");
    press(&mut rt, Key::Enter);
    assert_eq!(revision(&rt), 1);
    let marks = beat(&rt, 5, 1).marks;
    let written: Vec<_> = marks
        .grace
        .iter()
        .map(|grace| (grace.string.get(), grace.fret, grace.transition))
        .collect();
    assert_eq!(
        written,
        [
            (2, Fret::Number(8), Some(GraceTransition::Legato)),
            (3, Fret::Number(12), None),
        ]
    );
    assert!(marks.grace_on_beat);
}

#[test]
fn a_grace_cell_takes_the_cursor_and_remove_clears_the_chain() {
    let mut rt = half_note();
    typed(&mut rt, "g");
    click(&mut rt, "grace-cell-0-4");
    typed(&mut rt, "7");
    click(&mut rt, "grace-B");
    assert_cancels(&mut rt);

    typed(&mut rt, "g");
    typed(&mut rt, "7");
    typed(&mut rt, "g");
    assert_eq!(beat(&rt, 5, 1).marks.grace.len(), 1);
    typed(&mut rt, "g");
    click(&mut rt, "lens-remove");
    assert!(beat(&rt, 5, 1).marks.grace.is_empty());
    assert_eq!(revision(&rt), 2);
}

#[test]
fn a_tuplet_is_typed_drawn_live_and_removed() {
    let mut rt = runtime_at(0, Fraction::ZERO, 5);
    typed(&mut rt, "/");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Tuplet));
    keys(&mut rt, "7:6");
    assert_cancels(&mut rt);

    typed(&mut rt, "/");
    click(&mut rt, "tuplet-3");
    press(&mut rt, Key::Enter);
    let tuplets = |rt: &Runtime<AppState>, at| beat(rt, 0, at).duration.tuplets.to_string();
    assert_eq!(tuplets(&rt, 0), "3:2");
    assert_eq!(tuplets(&rt, 2), "3:2");
    assert_eq!(tuplets(&rt, 3), "");
    assert_eq!(revision(&rt), 1);

    typed(&mut rt, "/");
    press(&mut rt, Key::Enter);
    assert_eq!(revision(&rt), 1, "an untouched tuplet makes no step");
    typed(&mut rt, "/");
    press(&mut rt, Key::Delete);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(tuplets(&rt, 0), "");
}

#[test]
fn a_left_finger_goes_on_the_note() {
    let mut rt = half_note();
    typed(&mut rt, "f");
    typed(&mut rt, "3");
    assert_cancels(&mut rt);
    typed(&mut rt, "f");
    typed(&mut rt, "t");
    typed(&mut rt, "f");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 5, 1).marks.left_finger, Some(LeftFinger::Thumb));
    typed(&mut rt, "f");
    press(&mut rt, Key::Delete);
    assert_eq!(note(&rt, 5, 1).marks.left_finger, None);
}

#[test]
fn a_right_finger_takes_its_letter_over_the_technique_keys() {
    let mut rt = half_note();
    shift(&mut rt, "F");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::RightFinger));
    // A alone is a tap.
    typed(&mut rt, "a");
    press(&mut rt, Key::Enter);
    let marks = note(&rt, 5, 1).marks;
    assert_eq!(marks.right_finger, Some(RightFinger::A));
    assert_eq!(marks.attack, None);
    shift(&mut rt, "F");
    click(&mut rt, "choice-m");
    assert_eq!(revision(&rt), 1);
    press(&mut rt, Key::Enter);
    assert_eq!(note(&rt, 5, 1).marks.right_finger, Some(RightFinger::M));
}

#[test]
fn a_rasgueado_is_picked_from_the_grid() {
    let mut rt = half_note();
    shift(&mut rt, "U");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Rasgueado));
    press(&mut rt, Key::Down);
    assert_cancels(&mut rt);
    shift(&mut rt, "U");
    typed(&mut rt, "b");
    shift(&mut rt, "U");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(beat(&rt, 5, 1).marks.rasgueado, Some(Rasgueado::AmiTriplet));
}

#[test]
fn a_rake_is_chosen_by_key_and_pointer_and_applied_as_one_step() {
    let mut rt = half_note();
    shift(&mut rt, "X");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Rake));
    typed(&mut rt, "u");
    assert_cancels(&mut rt);

    shift(&mut rt, "X");
    click(&mut rt, "rake-strings-2");
    shift(&mut rt, "X");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(revision(&rt), 1);
    let rake = beat(&rt, 5, 1).marks.rake.expect("a rake");
    assert_eq!((rake.direction, rake.strings.get()), (Strum::Down, 2));

    shift(&mut rt, "X");
    send(&mut rt, Key::Delete, Mods::SHIFT);
    assert_eq!(beat(&rt, 5, 1).marks.rake, None);
}

#[test]
fn a_dynamic_goes_on_every_selected_beat() {
    let mut rt = half_note();
    send(&mut rt, Key::Right, Mods::SHIFT);
    typed(&mut rt, "d");
    typed(&mut rt, "7");
    assert_cancels(&mut rt);
    typed(&mut rt, "d");
    click(&mut rt, "choice-3");
    press(&mut rt, Key::Enter);
    assert_eq!(revision(&rt), 1);
    assert_eq!(beat(&rt, 5, 1).marks.dynamic, Some(Dynamic::P));
    assert_eq!(beat(&rt, 5, 2).marks.dynamic, Some(Dynamic::P));
}

/// The marks stand at the foot of the palette, which scrolls.
fn click_tile(rt: &mut Runtime<AppState>, key: &str) {
    let [x, y, width, height] = element(rt, "technique-list").expect("the palette").rect;
    rt.wheel_xy(x + width / 2.0, y + height / 2.0, 0.0, -2000.0);
    for frame in 0..60 {
        rt.frame(10.0 + f64::from(frame) / 60.0);
    }
    click(rt, key);
}

#[test]
fn a_chord_name_is_typed_into_the_field_and_a_click_elsewhere_applies() {
    let mut rt = half_note();
    click_tile(&mut rt, "technique-Chord name…");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::ChordName));
    keys(&mut rt, "Am7");
    assert_eq!(rt.state.lens_field.text, "Am7");
    assert_cancels(&mut rt);

    click_tile(&mut rt, "technique-Chord name…");
    keys(&mut rt, "Em");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(beat(&rt, 5, 1).marks.chord_name, MarkText::new("Em"));
    assert_eq!(revision(&rt), 1);

    // The field starts with the name selected, so typing replaces it.
    click_tile(&mut rt, "technique-Chord name…");
    keys(&mut rt, "G");
    let page = element(&rt, "score-scroll").expect("the score").rect;
    super::tests::click_at(&mut rt, page[0] + 10.0, page[1] + page[3] - 20.0);
    assert_eq!(beat(&rt, 5, 1).marks.chord_name, MarkText::new("G"));
}

#[test]
fn text_is_typed_and_emptied_again() {
    let mut rt = half_note();
    click_tile(&mut rt, "technique-Text…");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Text));
    keys(&mut rt, "solo");
    press(&mut rt, Key::Enter);
    assert_eq!(beat(&rt, 5, 1).marks.text, MarkText::new("solo"));
    click_tile(&mut rt, "technique-Text…");
    press(&mut rt, Key::Backspace);
    press(&mut rt, Key::Enter);
    assert_eq!(beat(&rt, 5, 1).marks.text, None);
}

#[test]
fn the_hairpin_key_works_on_one_beat() {
    let mut rt = half_note();
    typed(&mut rt, "<");
    assert_eq!(beat(&rt, 5, 1).marks.hairpin, Some(Hairpin::Crescendo));
}

#[test]
fn a_barre_is_typed_in_its_lens_over_a_selection_and_removed() {
    let mut rt = half_note();
    send(&mut rt, Key::Right, Mods::SHIFT);
    shift(&mut rt, "B");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Barre));
    typed(&mut rt, "7");
    typed(&mut rt, "f");
    press(&mut rt, Key::Enter);
    assert_eq!(revision(&rt), 1);
    for index in [1, 2] {
        let barre = beat(&rt, 5, index).marks.barre.expect("a barre");
        assert_eq!(barre.label(), "C VII");
    }

    shift(&mut rt, "B");
    send(&mut rt, Key::Delete, Mods::SHIFT);
    assert_eq!(beat(&rt, 5, 1).marks.barre, None);
    assert_eq!(beat(&rt, 5, 2).marks.barre, None);
}

#[test]
fn an_octave_sign_is_chosen_by_number() {
    let mut rt = half_note();
    shift(&mut rt, "O");
    typed(&mut rt, "2");
    press(&mut rt, Key::Enter);
    assert_eq!(beat(&rt, 5, 1).marks.octave, Some(Ottava::Down8));
}

#[test]
fn the_swell_and_wah_keys_open_their_choosers_and_apply_the_pick() {
    let mut rt = half_note();
    send(&mut rt, Key::Text("V".into()), Mods::SHIFT);
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Swell));
    typed(&mut rt, "2");
    press(&mut rt, Key::Enter);
    assert_eq!(beat(&rt, 5, 1).marks.swell, Some(Swell::Out));
    send(&mut rt, Key::Text("W".into()), Mods::SHIFT);
    typed(&mut rt, "c");
    press(&mut rt, Key::Enter);
    assert_eq!(beat(&rt, 5, 1).marks.wah, Some(Wah::Closed));
    assert_eq!(revision(&rt), 2);
}
