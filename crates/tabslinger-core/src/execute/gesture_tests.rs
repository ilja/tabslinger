//! Arpeggio, pick scrape, volume swell and wah: what each replaces, and how they are kept.

use serde_json::{Value, json};

use super::*;
use crate::{decode_song, encode_song, plain_sample_song};

fn run(song: &mut Song, command: Value) -> Result<Applied, CommandError> {
    let command: Command = serde_json::from_value(command).expect("a command");
    execute(song, &command)
}

fn ok(song: &mut Song, command: Value) {
    run(song, command).expect("command succeeds");
}

fn text(song: &Song) -> String {
    crate::beat_text(&song.tracks[0].bars[0].voices[0].beats[0])
}

fn technique(technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": 1, "pos": "0", "technique": technique})
}

fn on_string(string: u8, technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": 1, "pos": "0", "string": string,
           "technique": technique})
}

/// A chord of a muted low E and a G, in a bar of its own song.
fn chord() -> Song {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        json!({"tool": "clear_range", "first_bar": 1, "last_bar": 1}),
    );
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
               "notes": [{"string": 6, "fret": "x"}, {"string": 3, "fret": 0}]}),
    );
    song
}

#[test]
fn an_arpeggio_takes_the_place_of_the_other_ways_of_the_picking_hand() {
    let mut song = chord();
    let arpeggio = technique(json!({"type": "arpeggio", "direction": "up"}));
    for other in [
        json!({"type": "strum", "direction": "down"}),
        json!({"type": "tremolo_picking"}),
        json!({"type": "rasgueado", "pattern": "ii"}),
        json!({"type": "pick_stroke", "direction": "down"}),
    ] {
        ok(&mut song, technique(other.clone()));
        ok(&mut song, arpeggio.clone());
        let written = text(&song);
        assert!(written.contains("arpeggio up 1/32"), "{written}");
        for gone in ["strum", "trem", "rasg", "pick "] {
            assert!(!written.contains(gone), "{written}");
        }
        ok(&mut song, technique(other));
        assert!(!text(&song).contains("arpeggio"), "{}", text(&song));
    }
}

#[test]
fn a_pick_scrape_takes_a_muted_wound_note_and_its_place_in_the_beat() {
    let mut song = chord();
    let scrape = json!({"type": "pick_scrape", "direction": "down"});
    let plain = run(&mut song, on_string(3, scrape.clone())).expect_err("string 3");
    assert_eq!(plain.code(), "scrape_string");
    ok(
        &mut song,
        technique(json!({"type": "strum", "direction": "down"})),
    );
    ok(&mut song, on_string(6, json!({"type": "palm_mute"})));
    ok(&mut song, on_string(6, scrape.clone()));
    let written = text(&song);
    assert!(written.contains("scrape down"), "{written}");
    assert!(
        !written.contains("strum") && !written.contains("pm"),
        "{written}"
    );
    // Picking the beat in another way takes the scrape off, and so does a fret.
    ok(
        &mut song,
        technique(json!({"type": "strum", "direction": "up"})),
    );
    assert!(!text(&song).contains("scrape"), "{}", text(&song));
    ok(&mut song, on_string(6, scrape.clone()));
    let note = json!({"tool": "set_note", "bar": 1, "pos": "0", "string": 6, "fret": 3});
    ok(&mut song, note);
    assert!(!text(&song).contains("scrape"), "{}", text(&song));
    let fretted = run(&mut song, on_string(6, scrape)).expect_err("a fretted note");
    assert_eq!(fretted.code(), "scrape_needs_dead_note");
}

#[test]
fn the_new_marks_are_saved_and_read_back_as_written() {
    let mut song = chord();
    ok(
        &mut song,
        technique(json!({"type": "arpeggio", "direction": "down", "speed": "1/16"})),
    );
    for mark in [
        json!({"type": "swell", "shape": "both"}),
        json!({"type": "wah", "pedal": "closed"}),
    ] {
        ok(
            &mut song,
            json!({"tool": "set_mark", "bar": 1, "pos": "0", "mark": mark}),
        );
    }
    let saved = encode_song(&song);
    let read = decode_song(&saved).expect("our own file");
    assert_eq!(read, song);
    let written = text(&read);
    for word in ["arpeggio down 1/16", "swell both", "wah closed"] {
        assert!(written.contains(word), "{written}");
    }
    ok(
        &mut song,
        on_string(6, json!({"type": "pick_scrape", "direction": "up"})),
    );
    let read = decode_song(&encode_song(&song)).expect("our own file");
    assert_eq!(read, song);
}

#[test]
fn two_voices_never_disagree_about_the_guitar_s_controls() {
    let mut song = chord();
    ok(
        &mut song,
        json!({"tool": "set_voices_enabled", "enabled": true}),
    );
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "0", "voice": 2, "length": "1/4",
               "notes": [{"string": 5, "fret": 2}]}),
    );
    let mark = |voice: u8, mark: Value| json!({"tool": "set_mark", "bar": 1, "pos": "0", "voice": voice, "mark": mark});
    ok(&mut song, mark(2, json!({"type": "wah", "pedal": "open"})));
    ok(&mut song, mark(2, json!({"type": "swell", "shape": "in"})));
    ok(
        &mut song,
        mark(1, json!({"type": "wah", "pedal": "closed"})),
    );
    ok(&mut song, mark(1, json!({"type": "swell", "shape": "out"})));
    let other = crate::beat_text(&song.tracks[0].bars[0].voices[1].beats[0]);
    assert!(
        !other.contains("wah") && !other.contains("swell"),
        "{other}"
    );
}
