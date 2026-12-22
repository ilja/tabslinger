//! Pick strokes, barres and octave signs, and what edits do to them.

use serde_json::{Value, json};

use super::*;
use crate::{Ottava, Touched, plain_sample_song, playability_warnings};

fn run(song: &mut Song, command: Value) -> Result<Applied, CommandError> {
    let command: Command = serde_json::from_value(command).expect("a command");
    execute(song, &command)
}

fn ok(song: &mut Song, command: Value) {
    run(song, command).expect("command succeeds");
}

/// The texts of the beats of a voice of bar 1.
fn texts(song: &Song, voice: usize) -> Vec<String> {
    let beats = &song.tracks[0].bars[0].voices[voice].beats;
    beats.iter().map(crate::beat_text).collect()
}

fn holds(song: &Song, voice: usize, word: &str) -> Vec<bool> {
    texts(song, voice)
        .iter()
        .map(|text| text.contains(word))
        .collect()
}

fn pick(pos: &str, direction: &str) -> Value {
    json!({"tool": "set_technique", "bar": 1, "pos": pos,
           "technique": {"type": "pick_stroke", "direction": direction}})
}

fn other(pos: &str, technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": 1, "pos": pos, "technique": technique})
}

fn barre(pos: &str, to: &str) -> Value {
    json!({"tool": "set_mark", "bar": 1, "pos": pos, "to": {"bar": 1, "pos": to},
           "mark": {"type": "barre", "fret": 7}})
}

#[test]
fn a_pick_stroke_takes_the_place_of_what_moves_the_pick_otherwise() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        other("0", json!({"type": "strum", "direction": "down"})),
    );
    ok(&mut song, pick("0", "down"));
    let both = &texts(&song, 0)[0];
    assert!(
        both.contains("strum down") && both.contains("pick down"),
        "{both}"
    );

    ok(&mut song, pick("0", "up"));
    let text = &texts(&song, 0)[0];
    assert!(
        text.contains("pick up") && !text.contains("strum"),
        "{text}"
    );

    ok(
        &mut song,
        other("0", json!({"type": "rasgueado", "pattern": "ii"})),
    );
    assert!(!texts(&song, 0)[0].contains("pick"));
    ok(&mut song, pick("0", "up"));
    assert!(!texts(&song, 0)[0].contains("rasg"));

    ok(
        &mut song,
        json!({"tool": "clear_technique", "bar": 1, "pos": "0", "type": "pick_stroke"}),
    );
    assert!(!texts(&song, 0)[0].contains("pick"));
}

#[test]
fn a_barre_stays_whole_when_a_beat_inside_it_is_halved_or_retyped() {
    let mut song = plain_sample_song();
    ok(&mut song, barre("0", "3/8"));
    assert_eq!(
        holds(&song, 0, "barre 7")[..5],
        [true, true, true, true, false]
    );

    ok(
        &mut song,
        json!({"tool": "set_duration", "bar": 1, "pos": "1/8", "length": "1/16"}),
    );
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "1/4",
                         "length": "1/16", "notes": [{"string": 1, "fret": 7}]}),
    );
    let marked = holds(&song, 0, "barre 7");
    assert_eq!(
        marked.iter().filter(|&&on| on).count(),
        6,
        "{:?}",
        texts(&song, 0)
    );
    assert!(marked[..6].iter().all(|&on| on));
}

#[test]
fn time_put_inside_an_octave_sign_belongs_to_it() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        json!({"tool": "set_mark", "bar": 1, "pos": "0", "to": {"bar": 1, "pos": "1/2"},
                         "mark": {"type": "octave", "shift": "8va"}}),
    );
    ok(
        &mut song,
        json!({"tool": "insert_time", "bar": 1, "pos": "1/4", "length": "1/8"}),
    );
    assert_eq!(holds(&song, 0, "8va")[..5], [true; 5]);
    ok(
        &mut song,
        json!({"tool": "delete_beat", "bar": 1, "pos": "0"}),
    );
    assert!(texts(&song, 0)[0].contains("8va"), "a rest keeps the sign");
}

#[test]
fn one_staff_has_one_sign_at_a_time() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        json!({"tool": "set_voices_enabled", "enabled": true}),
    );
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "0", "voice": 2,
                         "length": "1/2", "notes": [{"string": 6, "fret": 0}]}),
    );
    let octave = |voice: u32, shift: &str| {
        json!({"tool": "set_mark", "bar": 1, "pos": "0", "voice": voice,
               "mark": {"type": "octave", "shift": shift}})
    };
    ok(&mut song, octave(2, "8vb"));
    ok(&mut song, octave(1, "8va"));
    let bar = &song.tracks[0].bars[0];
    assert_eq!(bar.octave_at(Fraction::ZERO), Some(Ottava::Up8));
    assert!(!texts(&song, 1)[0].contains("8vb"));

    ok(
        &mut song,
        json!({"tool": "clear_mark", "bar": 1, "pos": "0", "voice": 2, "type": "octave"}),
    );
    assert_eq!(song.tracks[0].bars[0].octave_at(Fraction::ZERO), None);
}

#[test]
fn a_barring_finger_counts_once() {
    let mut song = plain_sample_song();
    let notes = json!([{"string": 1, "fret": 5}, {"string": 3, "fret": 6}, {"string": 4, "fret": 7},
                       {"string": 5, "fret": 8}, {"string": 2, "fret": 5}]);
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "0",
                         "length": "1/8", "notes": notes}),
    );
    let fingers = |song: &Song| {
        playability_warnings(song, &Touched::AllBars)
            .into_iter()
            .any(|warning| warning.code == "too_many_fingers" && warning.bar == 1)
    };
    assert!(!fingers(&song), "one finger already bars the two 5s");
    ok(
        &mut song,
        json!({"tool": "set_mark", "bar": 1, "pos": "0",
                         "mark": {"type": "barre", "fret": 3}}),
    );
    assert!(fingers(&song), "a barre elsewhere is one more finger");
}

/// Bars 1 and 2 under one barre.
fn barred() -> Song {
    let mut song = plain_sample_song();
    let end = *song.tracks[0].bars[1].voices[0]
        .starts()
        .last()
        .expect("a beat");
    ok(
        &mut song,
        json!({"tool": "set_mark", "bar": 1, "pos": "0", "to": {"bar": 2, "pos": end},
               "mark": {"type": "barre", "fret": 7}}),
    );
    song
}

#[test]
fn a_tuplet_made_or_removed_inside_a_barre_leaves_no_hole() {
    let mut song = barred();
    ok(
        &mut song,
        json!({"tool": "make_tuplet", "bar": 1, "pos": "0", "to_pos": "1/4",
               "tuplet": "3:2"}),
    );
    let marked = holds(&song, 0, "barre 7");
    assert!(marked.iter().all(|&on| on), "{:?}", texts(&song, 0));
    ok(
        &mut song,
        json!({"tool": "remove_tuplet", "bar": 1, "pos": "0"}),
    );
    let marked = holds(&song, 0, "barre 7");
    assert!(marked.iter().all(|&on| on), "{:?}", texts(&song, 0));
}

#[test]
fn time_put_at_the_start_of_a_bar_inside_a_barre_belongs_to_it() {
    let mut song = barred();
    ok(
        &mut song,
        json!({"tool": "insert_time", "bar": 2, "pos": "0", "length": "1/8"}),
    );
    let first = &song.tracks[0].bars[1].voices[0].beats[0];
    assert!(first.marks.barre.is_some(), "{}", crate::beat_text(first));
}
