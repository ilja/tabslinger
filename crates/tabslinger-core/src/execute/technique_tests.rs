//! set_technique and clear_technique on notes, and what edits do to the marks.

use serde_json::{Value, json};

use super::*;
use crate::{new_document_song, plain_sample_song, validate};

fn run(song: &mut Song, command: Value) -> Result<Applied, CommandError> {
    let command: Command = serde_json::from_value(command).expect("a command");
    execute(song, &command)
}

fn ok(song: &mut Song, command: Value) {
    run(song, command).expect("command succeeds");
}

fn code(song: &mut Song, command: Value) -> &'static str {
    run(song, command).expect_err("command fails").code()
}

fn set(bar: u32, pos: &str, string: u8, technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": bar, "pos": pos, "string": string, "technique": technique})
}

/// The text of beat `beat` of bar `bar` (1-based bar).
fn text(song: &Song, bar: usize, beat: usize) -> String {
    crate::beat_text(&song.tracks[0].bars[bar - 1].voices[0].beats[beat])
}

#[test]
fn every_note_technique_prints_its_mark_and_clears_again() {
    let cases = [
        (json!({"type": "legato"}), "legato", "legato"),
        (
            json!({"type": "slide_out", "slide": "shift"}),
            "slide_out",
            "slide shift",
        ),
        (
            json!({"type": "slide_out", "slide": "up"}),
            "slide_out",
            "slide up",
        ),
        (
            json!({"type": "slide_in", "from": "below"}),
            "slide_in",
            "slide-in below",
        ),
        (json!({"type": "vibrato"}), "vibrato", "vib slight"),
        (
            json!({"type": "vibrato", "width": "wide"}),
            "vibrato",
            "vib wide",
        ),
        (json!({"type": "palm_mute"}), "palm_mute", "pm"),
        (json!({"type": "let_ring"}), "let_ring", "let-ring"),
        (json!({"type": "ghost"}), "ghost", "ghost"),
        (json!({"type": "staccato"}), "staccato", "staccato"),
        (json!({"type": "accent"}), "accent", "accent"),
        (
            json!({"type": "accent", "strength": "heavy"}),
            "accent",
            "accent heavy",
        ),
        (json!({"type": "attack", "attack": "pop"}), "attack", "pop"),
        (json!({"type": "trill", "fret": 9}), "trill", "trill 9 1/16"),
        (
            json!({"type": "harmonic", "kind": "artificial"}),
            "harmonic",
            "harm artificial 12",
        ),
        (
            json!({"type": "harmonic", "kind": "tapped", "fret": 19}),
            "harmonic",
            "harm tapped 19",
        ),
        (
            json!({"type": "left_finger", "finger": "ring"}),
            "left_finger",
            "lh 3",
        ),
        (
            json!({"type": "right_finger", "finger": "m"}),
            "right_finger",
            "rh m",
        ),
    ];
    for (technique, kind, mark) in cases {
        // Bar 1 beat 2 is fret 7 on string 4; the next beat has a note on that string.
        let mut song = plain_sample_song();
        ok(&mut song, set(1, "1/8", 4, technique));
        assert_eq!(text(&song, 1, 1), format!("length 1/8 notes 4:7{{{mark}}}"));
        ok(
            &mut song,
            json!({"tool": "clear_technique", "bar": 1, "pos": "1/8", "string": 4, "type": kind}),
        );
        assert_eq!(song, plain_sample_song(), "{kind}");
    }
}

#[test]
fn a_hammer_on_and_a_slide_to_the_next_note_exclude_each_other() {
    let mut song = plain_sample_song();
    ok(&mut song, set(1, "1/8", 4, json!({"type": "legato"})));
    ok(
        &mut song,
        set(1, "1/8", 4, json!({"type": "slide_out", "slide": "legato"})),
    );
    assert_eq!(text(&song, 1, 1), "length 1/8 notes 4:7{slide legato}");
    ok(&mut song, set(1, "1/8", 4, json!({"type": "legato"})));
    assert_eq!(text(&song, 1, 1), "length 1/8 notes 4:7{legato}");
    ok(
        &mut song,
        set(1, "1/8", 4, json!({"type": "slide_out", "slide": "down"})),
    );
    assert_eq!(
        text(&song, 1, 1),
        "length 1/8 notes 4:7{legato; slide down}"
    );
}

#[test]
fn leading_into_the_next_note_needs_one_on_the_string() {
    let mut song = plain_sample_song();
    // The beat after 1/8 has string 4; nothing on string 1 follows bar 7.
    ok(&mut song, set(1, "1/8", 4, json!({"type": "legato"})));
    for technique in [
        json!({"type": "legato"}),
        json!({"type": "slide_out", "slide": "shift"}),
    ] {
        assert_eq!(code(&mut song, set(7, "1/2", 1, technique)), "no_next_note");
    }
    ok(
        &mut song,
        set(7, "1/2", 1, json!({"type": "slide_out", "slide": "down"})),
    );
}

#[test]
fn a_muted_note_refuses_marks_that_need_a_pitch_and_muting_drops_them() {
    let mut song = plain_sample_song();
    for technique in [
        json!({"type": "harmonic", "kind": "natural"}),
        json!({"type": "trill", "fret": 2}),
        json!({"type": "legato"}),
        json!({"type": "vibrato"}),
    ] {
        assert_eq!(code(&mut song, set(5, "3/8", 5, technique)), "muted_note");
    }
    ok(&mut song, set(5, "3/8", 5, json!({"type": "palm_mute"})));
    for technique in [
        json!({"type": "vibrato"}),
        json!({"type": "accent"}),
        json!({"type": "legato"}),
    ] {
        ok(&mut song, set(5, "0", 5, technique));
    }
    ok(
        &mut song,
        json!({"tool": "set_note", "bar": 5, "pos": "0", "string": 5, "fret": "x"}),
    );
    assert_eq!(text(&song, 5, 0), "length 1/8 notes 5:x{accent}");
}

#[test]
fn a_new_fret_keeps_the_marks_and_a_new_beat_has_none() {
    let mut song = plain_sample_song();
    ok(&mut song, set(1, "0", 5, json!({"type": "ghost"})));
    ok(
        &mut song,
        json!({"tool": "set_note", "bar": 1, "pos": "0", "string": 5, "fret": 3}),
    );
    assert_eq!(text(&song, 1, 0), "length 1/8 notes 5:3{ghost}");
    ok(
        &mut song,
        json!({"tool": "set_duration", "bar": 1, "pos": "0", "length": "1/4"}),
    );
    assert_eq!(text(&song, 1, 0), "length 1/4 notes 5:3{ghost}");
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
            "notes": [{"string": 5, "fret": 3}]}),
    );
    assert_eq!(text(&song, 1, 0), "length 1/4 notes 5:3");
}

#[test]
fn a_split_note_keeps_only_the_sustaining_marks_on_later_pieces() {
    let mut song = new_document_song();
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 1, "pos": "3/4", "length": "1/4",
            "notes": [{"string": 2, "fret": 5}]}),
    );
    for technique in [
        json!({"type": "palm_mute"}),
        json!({"type": "let_ring"}),
        json!({"type": "vibrato"}),
        json!({"type": "accent"}),
        json!({"type": "ghost"}),
    ] {
        ok(&mut song, set(1, "3/4", 2, technique));
    }
    ok(
        &mut song,
        json!({"tool": "set_duration", "bar": 1, "pos": "3/4", "length": "1/2"}),
    );
    assert_eq!(
        text(&song, 1, 2),
        "length 1/4 notes 2:5{vib slight; pm; let-ring; ghost; accent}"
    );
    assert_eq!(
        text(&song, 2, 0),
        "length 1/4 notes 2:5~{vib slight; pm; let-ring}"
    );
}

#[test]
fn a_range_marks_every_note_in_it_or_one_string() {
    let range = |technique: Value, string: Option<u8>| {
        let mut command = json!({"tool": "set_technique", "bar": 5, "pos": "1/4",
            "to": {"bar": 6, "pos": "1/4"}, "technique": technique});
        if let Some(string) = string {
            command["string"] = string.into();
        }
        command
    };
    let mut song = plain_sample_song();
    ok(&mut song, range(json!({"type": "palm_mute"}), None));
    assert_eq!(text(&song, 5, 1), "length 1/8 notes 5:7");
    assert_eq!(text(&song, 5, 2), "length 1/8 notes 5:10{pm}");
    assert_eq!(text(&song, 5, 3), "length 1/8 notes 5:x{pm}");
    assert_eq!(text(&song, 6, 1), "length 1/2 notes 2:10{pm}");
    assert_eq!(text(&song, 6, 2), "length 1/4 notes 2:8");

    // Vibrato passes over the muted note.
    let mut song = plain_sample_song();
    ok(&mut song, range(json!({"type": "vibrato"}), Some(5)));
    assert_eq!(text(&song, 5, 2), "length 1/8 notes 5:10{vib slight}");
    assert_eq!(text(&song, 5, 3), "length 1/8 notes 5:x");
    assert_eq!(text(&song, 5, 4), "length 1/8 notes 4:7");
    ok(
        &mut song,
        json!({"tool": "clear_technique", "bar": 5, "pos": "0", "to": {"bar": 6, "pos": "3/4"},
            "type": "vibrato"}),
    );
    assert_eq!(song, plain_sample_song());

    assert_eq!(
        code(&mut song, range(json!({"type": "legato"}), None)),
        "range_not_allowed"
    );
}

#[test]
fn a_note_technique_needs_its_note() {
    let mut song = plain_sample_song();
    let technique = json!({"type": "palm_mute"});
    let whole_beat = json!({"tool": "set_technique", "bar": 1, "pos": "0", "technique": technique});
    assert_eq!(code(&mut song, whole_beat), "string_required");
    assert_eq!(
        code(&mut song, set(1, "0", 1, technique.clone())),
        "no_note_at"
    );
    assert_eq!(
        code(&mut song, set(1, "0", 7, technique.clone())),
        "invalid_string"
    );
    assert_eq!(code(&mut song, set(1, "1/16", 5, technique)), "no_beat_at");
    assert_eq!(song, plain_sample_song());
}

#[test]
fn validate_reports_a_hammer_on_whose_target_was_removed() {
    let mut song = plain_sample_song();
    ok(&mut song, set(1, "1/8", 4, json!({"type": "legato"})));
    for (bar, pos) in [(1, "1/4"), (1, "5/8")] {
        ok(
            &mut song,
            json!({"tool": "delete_beat", "bar": bar, "pos": pos}),
        );
    }
    ok(
        &mut song,
        json!({"tool": "clear_range", "first_bar": 2, "last_bar": 8}),
    );
    let dangling: Vec<Value> = validate(&song, None, None)
        .unwrap()
        .dangling_techniques
        .iter()
        .map(|entry| serde_json::to_value(entry).unwrap())
        .collect();
    assert_eq!(
        dangling,
        [
            json!({"code": "dangling_technique", "track": 1, "bar": 1, "voice": 1,
            "pos": "1/8", "string": 4})
        ]
    );
    assert_eq!(text(&song, 1, 1), "length 1/8 notes 4:7{legato}");
}

#[test]
fn marks_survive_the_file_and_hostile_marks_are_refused() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        set(
            1,
            "1/8",
            4,
            json!({"type": "harmonic", "kind": "tapped", "fret": 19}),
        ),
    );
    ok(
        &mut song,
        set(
            1,
            "1/8",
            4,
            json!({"type": "trill", "fret": 9, "speed": "1/64"}),
        ),
    );
    let text = crate::encode_song(&song);
    assert_eq!(crate::decode_song(&text), Ok(song));
    for (from, to) in [("\"fret\": 19", "\"fret\": 25"), ("\"1/64\"", "\"1/3\"")] {
        assert!(crate::decode_song(&text.replace(from, to)).is_err(), "{to}");
    }
}

fn points(values: &[(u8, i8)]) -> Value {
    values
        .iter()
        .map(|&(time, quarter_tones)| json!({"time": time, "quarter_tones": quarter_tones}))
        .collect()
}

#[test]
fn a_bend_goes_on_a_note_and_a_whammy_on_the_beat() {
    let mut song = plain_sample_song();
    let bend = json!({"type": "bend", "points": points(&[(0, 0), (4, 4), (8, 4), (12, 0)])});
    ok(&mut song, set(6, "1/4", 2, bend));
    let whammy = json!({"type": "whammy", "points": points(&[(0, 0), (6, -4), (12, 0)])});
    let on_beat = json!({"tool": "set_technique", "bar": 6, "pos": "1/4", "technique": whammy});
    ok(&mut song, on_beat);
    assert_eq!(
        text(&song, 6, 1),
        "length 1/2 notes 2:10{bend 0@0 4@4 4@8 0@12} beat{whammy 0@0 -4@6 0@12}"
    );
    assert_eq!(
        crate::decode_song(&crate::encode_song(&song)),
        Ok(song.clone())
    );

    let with_string = set(
        6,
        "1/4",
        2,
        json!({"type": "whammy", "points": points(&[(0, 0), (12, 0)])}),
    );
    assert_eq!(code(&mut song, with_string), "string_not_allowed");
    let on_rest = json!({"tool": "set_technique", "bar": 6, "pos": "1/4",
        "technique": {"type": "whammy", "points": points(&[(0, 0), (12, 0)])}});
    ok(
        &mut song,
        json!({"tool": "delete_beat", "bar": 6, "pos": "1/4"}),
    );
    assert_eq!(text(&song, 6, 1), "length 1/2 rest");
    assert_eq!(code(&mut song, on_rest), "rest_beat");
}

#[test]
fn a_muted_note_takes_no_bend() {
    let mut song = plain_sample_song();
    let bend = json!({"type": "bend", "points": points(&[(0, 0), (12, 4)])});
    assert_eq!(code(&mut song, set(5, "3/8", 5, bend)), "muted_note");
}

fn set_beat(bar: u32, pos: &str, technique: Value) -> Value {
    json!({"tool": "set_technique", "bar": bar, "pos": pos, "technique": technique})
}

#[test]
fn beat_techniques_print_after_the_notes_and_clear_again() {
    let cases = [
        (
            json!({"type": "grace", "notes": [
                {"string": 5, "fret": 7, "transition": "legato"},
                {"string": 5, "fret": "x", "length": "1/16"}
            ]}),
            "grace",
            "grace 5:7 1/32 legato, 5:x 1/16",
        ),
        (
            json!({"type": "grace", "on_beat": true, "notes": [{"string": 1, "fret": 3}]}),
            "grace",
            "grace 1:3 1/32 on-beat",
        ),
        (
            json!({"type": "tremolo_picking"}),
            "tremolo_picking",
            "trem 1/32",
        ),
        (
            json!({"type": "strum", "direction": "up"}),
            "strum",
            "strum up",
        ),
        (
            json!({"type": "rasgueado", "pattern": "ami_triplet"}),
            "rasgueado",
            "rasg ami_triplet",
        ),
    ];
    for (technique, kind, mark) in cases {
        let mut song = plain_sample_song();
        ok(&mut song, set_beat(1, "0", technique));
        assert_eq!(
            text(&song, 1, 0),
            format!("length 1/8 notes 5:9 beat{{{mark}}}")
        );
        assert_eq!(
            crate::decode_song(&crate::encode_song(&song)),
            Ok(song.clone())
        );
        ok(
            &mut song,
            json!({"tool": "clear_technique", "bar": 1, "pos": "0", "type": kind}),
        );
        assert_eq!(song, plain_sample_song(), "{kind}");
    }
}

#[test]
fn a_strum_covers_a_range_and_a_grace_note_is_checked() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        json!({"tool": "set_technique", "bar": 2, "pos": "0", "to": {"bar": 2, "pos": "1/2"},
            "technique": {"type": "strum", "direction": "down"}}),
    );
    assert_eq!(text(&song, 2, 1), "length 1/8 notes 3:7 beat{strum down}");
    assert_eq!(text(&song, 2, 3), "length 1/4 notes 2:8");
    let fret = set_beat(
        1,
        "0",
        json!({"type": "grace", "notes": [{"string": 1, "fret": 25}]}),
    );
    assert_eq!(code(&mut song, fret), "invalid_fret");
    let string = set_beat(
        1,
        "0",
        json!({"type": "grace", "notes": [{"string": 7, "fret": 1}]}),
    );
    assert!(serde_json::from_value::<Command>(string).is_err());
    let file = crate::encode_song(&song).replacen("\"down\"", "\"sideways\"", 1);
    assert!(crate::decode_song(&file).is_err());
}

#[test]
fn a_note_that_lost_its_target_still_takes_and_drops_other_marks() {
    let mut song = plain_sample_song();
    ok(&mut song, set(1, "1/8", 4, json!({"type": "legato"})));
    ok(
        &mut song,
        json!({"tool": "clear_range", "first_bar": 2, "last_bar": 8}),
    );
    for pos in ["1/4", "5/8"] {
        ok(
            &mut song,
            json!({"tool": "delete_beat", "bar": 1, "pos": pos}),
        );
    }
    ok(&mut song, set(1, "1/8", 4, json!({"type": "palm_mute"})));
    ok(
        &mut song,
        json!({"tool": "clear_technique", "bar": 1, "pos": "1/8", "string": 4, "type": "palm_mute"}),
    );
    assert_eq!(text(&song, 1, 1), "length 1/8 notes 4:7{legato}");
    assert_eq!(
        code(&mut song, set(1, "1/8", 4, json!({"type": "legato"}))),
        "no_next_note"
    );
}

#[test]
fn a_hammer_on_reaches_only_the_directly_following_beat() {
    let mut song = plain_sample_song();
    // The next note on string 5 is a bar away.
    let far = set(1, "0", 5, json!({"type": "legato"}));
    assert_eq!(code(&mut song, far), "no_next_note");
    // A tied continuation of the note is passed over.
    let mut song = new_document_song();
    for (pos, fret) in [(0, 5), (1, 5), (2, 7)] {
        let command = json!({"tool": "write_beat", "bar": 1, "pos": format!("{pos}/4"),
            "length": "1/4", "notes": [{"string": 1, "fret": fret}]});
        ok(&mut song, command);
    }
    let tie = json!({"tool": "set_tie", "bar": 1, "pos": "1/4", "string": 1, "tied": true});
    ok(&mut song, tie);
    ok(&mut song, set(1, "0", 1, json!({"type": "legato"})));
    let view = validate(&song, None, None).unwrap();
    assert!(view.dangling_techniques.is_empty());
}

#[test]
fn a_hammer_on_or_slide_may_name_its_second_note_with_to() {
    let mut song = plain_sample_song();
    for technique in [
        json!({"type": "legato"}),
        json!({"type": "slide_out", "slide": "legato"}),
    ] {
        let mut command = set(1, "1/8", 4, technique);
        command["to"] = json!({"bar": 1, "pos": "3/8"});
        assert_eq!(code(&mut song, command.clone()), "not_next_note");
        command["to"] = json!({"bar": 1, "pos": "1/4"});
        ok(&mut song, command);
    }
}

fn set_rake(bar: u32, pos: &str, rake: Value) -> Value {
    let mut technique = json!({"type": "rake"});
    technique
        .as_object_mut()
        .expect("an object")
        .extend(rake.as_object().expect("an object").clone());
    json!({"tool": "set_technique", "bar": bar, "pos": pos, "technique": technique})
}

/// Bar 1 with one quarter on `string` and three rests.
fn one_note(string: u8) -> Song {
    let mut song = new_document_song();
    let command = json!({"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4",
        "notes": [{"string": string, "fret": 5}]});
    ok(&mut song, command);
    song
}

#[test]
fn a_rake_takes_the_place_of_strum_rasgueado_and_grace_and_they_of_it() {
    let others = [
        json!({"type": "strum", "direction": "down"}),
        json!({"type": "rasgueado", "pattern": "ii"}),
        json!({"type": "grace", "notes": [{"string": 1, "fret": 3}]}),
    ];
    for other in others {
        let mut song = one_note(2);
        let set_other = json!({"tool": "set_technique", "bar": 1, "pos": "0", "technique": other});
        ok(&mut song, set_other.clone());
        ok(&mut song, set_rake(1, "0", json!({"direction": "down"})));
        assert_eq!(text(&song, 1, 0), "length 1/4 notes 2:5 beat{rake down 3}");
        ok(&mut song, set_other);
        assert!(!text(&song, 1, 0).contains("rake"));
    }
}

#[test]
fn a_rake_keeps_the_marks_of_its_note() {
    let mut song = one_note(2);
    ok(
        &mut song,
        set(1, "0", 2, json!({"type": "vibrato", "width": "wide"})),
    );
    ok(
        &mut song,
        set_rake(1, "0", json!({"direction": "up", "strings": 1})),
    );
    assert_eq!(
        text(&song, 1, 0),
        "length 1/4 notes 2:5{vib wide} beat{rake up 1}"
    );
    let clear = json!({"tool": "clear_technique", "bar": 1, "pos": "0", "type": "rake"});
    ok(&mut song, clear);
    assert_eq!(text(&song, 1, 0), "length 1/4 notes 2:5{vib wide}");
}

#[test]
fn a_rake_needs_a_beat_that_plays_and_a_string_beside_it() {
    let mut song = one_note(6);
    let rest = json!({"tool": "write_beat", "bar": 1, "pos": "1/4", "length": "1/4", "notes": []});
    ok(&mut song, rest);
    let down = set_rake(1, "0", json!({"direction": "down"}));
    assert_eq!(code(&mut song, down), "no_rake_string");
    let on_rest = set_rake(1, "1/4", json!({"direction": "down"}));
    assert_eq!(code(&mut song, on_rest), "rest_beat");
    let six = set_rake(1, "0", json!({"direction": "up", "strings": 6}));
    assert!(serde_json::from_value::<Command>(six).is_err());
}

#[test]
fn a_rake_follows_its_beat_through_edits() {
    let mut song = one_note(5);
    ok(&mut song, set_rake(1, "0", json!({"direction": "down"})));
    let beat = |song: &Song| song.tracks[0].bars[0].voices[0].beats[0].clone();
    assert_eq!(beat(&song).raked_strings(), [6]);

    // The note moves to the lowest string: the rake stays, with nothing to cross.
    ok(&mut song, set_note_on(6));
    ok(
        &mut song,
        json!({"tool": "delete_note", "bar": 1, "pos": "0", "string": 5}),
    );
    assert!(beat(&song).raked_strings().is_empty());
    let view = validate(&song, None, None).unwrap();
    assert_eq!(view.dangling_techniques.len(), 1);
    assert_eq!(view.dangling_techniques[0].string, 6);

    // A rest drops it.
    ok(
        &mut song,
        json!({"tool": "delete_note", "bar": 1, "pos": "0", "string": 6}),
    );
    assert_eq!(beat(&song).marks.rake, None);
}

fn set_note_on(string: u8) -> Value {
    json!({"tool": "set_note", "bar": 1, "pos": "0", "string": string, "fret": 3})
}

#[test]
fn a_range_rakes_every_beat_that_has_room() {
    let mut song = new_document_song();
    for (pos, string) in [("0", 2), ("1/4", 6), ("1/2", 3)] {
        let command = json!({"tool": "write_beat", "bar": 1, "pos": pos, "length": "1/4",
            "notes": [{"string": string, "fret": 5}]});
        ok(&mut song, command);
    }
    let mut command = set_rake(1, "0", json!({"direction": "down"}));
    command["to"] = json!({"bar": 1, "pos": "1/2"});
    ok(&mut song, command);
    let raked: Vec<bool> = song.tracks[0].bars[0].voices[0]
        .beats
        .iter()
        .map(|beat| beat.marks.rake.is_some())
        .collect();
    assert_eq!(raked, [true, false, true]);
}
