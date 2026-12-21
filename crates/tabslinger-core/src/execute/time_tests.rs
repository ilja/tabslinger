//! Tuplet and time commands.

use super::*;
use crate::{Document, new_document_song, plain_sample_song, tuplet_groups};

fn run(song: &mut Song, command: serde_json::Value) -> Result<Applied, CommandError> {
    let command: Command = serde_json::from_value(command).expect("a command");
    execute(song, &command)
}

fn ok(song: &mut Song, command: serde_json::Value) -> Applied {
    run(song, command).expect("command succeeds")
}

/// One line per beat of bar `bar` (1-based): "pos text".
fn beats(song: &Song, bar: usize) -> Vec<String> {
    let voice = &song.tracks[0].bars[bar - 1].voices[0];
    voice
        .starts()
        .iter()
        .zip(&voice.beats)
        .map(|(pos, beat)| format!("{pos} {}", crate::beat_text(beat)))
        .collect()
}

fn groups(song: &Song, bar: usize) -> Vec<(usize, usize, usize)> {
    tuplet_groups(&song.tracks[0].bars[bar - 1].voices[0])
        .iter()
        .map(|group| (group.level, group.first_beat, group.last_beat))
        .collect()
}

fn write(pos: &str, length: &str, tuplet: Option<&str>, fret: u8) -> serde_json::Value {
    let mut command = serde_json::json!({
        "tool": "write_beat", "bar": 1, "pos": pos, "length": length,
        "notes": [{"string": 3, "fret": fret}]
    });
    if let Some(tuplet) = tuplet {
        command["tuplet"] = tuplet.into();
    }
    command
}

#[test]
fn writing_triplet_members_fills_the_rest_of_the_group_with_triplet_rests() {
    let mut song = new_document_song();
    ok(&mut song, write("0", "1/4", None, 1));
    ok(&mut song, write("1/4", "1/8", Some("3:2"), 7));
    assert_eq!(
        beats(&song, 1),
        [
            "0 length 1/4 notes 3:1",
            "1/4 length 1/8 tuplet 3:2 notes 3:7",
        ]
    );
    ok(&mut song, write("0", "1/4", None, 2));
    ok(&mut song, write("1/2", "1/4", None, 3));
    assert_eq!(
        beats(&song, 1)[2],
        "1/3 length 1/4 tuplet 3:2 rest",
        "the gap before a later beat stays in the triplet"
    );
    assert_eq!(groups(&song, 1), [(0, 1, 2)]);
}

#[test]
fn make_tuplet_wraps_the_range_and_fills_the_freed_time_with_rests() {
    let mut song = plain_sample_song();
    let applied = ok(
        &mut song,
        serde_json::json!({"tool": "make_tuplet", "bar": 1, "pos": "0", "to_pos": "1/4", "tuplet": "3:2"}),
    );
    assert_eq!(
        beats(&song, 1)[..5],
        [
            "0 length 1/8 tuplet 3:2 notes 5:9",
            "1/12 length 1/8 tuplet 3:2 notes 4:7",
            "1/6 length 1/8 tuplet 3:2 notes 4:10",
            "1/4 length 1/8 rest",
            "3/8 length 1/8 notes 3:10",
        ]
    );
    assert!(applied.replaced.is_empty(), "{:?}", applied.replaced);
    assert_eq!(groups(&song, 1), [(0, 0, 2)]);
}

#[test]
fn make_tuplet_completes_a_short_group_with_a_tuplet_rest() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        serde_json::json!({"tool": "make_tuplet", "bar": 1, "pos": "0", "to_pos": "1/8", "tuplet": "3:2"}),
    );
    assert_eq!(beats(&song, 1)[2], "1/6 length 1/8 tuplet 3:2 rest");
    assert_eq!(groups(&song, 1), [(0, 0, 2)]);
}

#[test]
fn make_tuplet_nests_inside_one_group_and_around_a_wider_range() {
    let mut song = plain_sample_song();
    let make = |pos: &str, to_pos: &str| serde_json::json!({"tool": "make_tuplet", "bar": 3, "pos": pos, "to_pos": to_pos, "tuplet": "3:2"});
    ok(&mut song, make("1/3", "1/3"));
    assert_eq!(
        beats(&song, 3)[2],
        "1/3 length 1/8 tuplet 3:2/3:2 notes 2:10"
    );
    assert_eq!(groups(&song, 3), [(0, 1, 4), (1, 2, 3)]);

    let mut song = plain_sample_song();
    let cut = run(&mut song, make("0", "1/4")).unwrap_err();
    assert_eq!(cut.code(), "invalid_range");
    ok(&mut song, make("0", "5/12"));
    assert_eq!(
        beats(&song, 3)[1],
        "1/6 length 1/8 tuplet 3:2/3:2 notes 2:8"
    );
}

#[test]
fn make_tuplet_refuses_a_backward_range_and_a_fourth_level() {
    let mut song = plain_sample_song();
    let error = run(
        &mut song,
        serde_json::json!({"tool": "make_tuplet", "bar": 1, "pos": "1/4", "to_pos": "0", "tuplet": "3:2"}),
    )
    .unwrap_err();
    assert_eq!(error.code(), "invalid_range");
    let wrap = serde_json::json!({"tool": "make_tuplet", "bar": 3, "pos": "1/4", "to_pos": "1/4", "tuplet": "3:2"});
    ok(&mut song, wrap.clone());
    ok(&mut song, wrap.clone());
    assert_eq!(run(&mut song, wrap).unwrap_err().code(), "invalid_tuplet");
}

#[test]
fn remove_tuplet_lengthens_the_group_over_later_beats() {
    let mut song = plain_sample_song();
    let applied = ok(
        &mut song,
        serde_json::json!({"tool": "remove_tuplet", "bar": 3, "pos": "1/3"}),
    );
    assert_eq!(
        beats(&song, 3),
        [
            "0 length 1/4 notes 4:9",
            "1/4 length 1/8 notes 2:8",
            "3/8 length 1/8 notes 2:10",
            "1/2 length 1/8 notes 2:8",
            "5/8 length 1/8 rest",
            "3/4 length 1/8 notes 2:7",
            "7/8 length 1/8 notes 3:9",
        ]
    );
    assert_eq!(applied.replaced.len(), 1);
    let error = run(
        &mut song,
        serde_json::json!({"tool": "remove_tuplet", "bar": 3, "pos": "1/4"}),
    )
    .unwrap_err();
    assert_eq!(error.code(), "no_tuplet");
}

#[test]
fn remove_tuplet_at_the_end_of_a_bar_splits_and_ties_across_the_barline() {
    let mut song = new_document_song();
    ok(&mut song, write("3/4", "1/4", Some("3:2"), 5));
    ok(&mut song, write("11/12", "1/8", Some("3:2"), 6));
    ok(
        &mut song,
        serde_json::json!({"tool": "remove_tuplet", "bar": 1, "pos": "3/4"}),
    );
    assert_eq!(beats(&song, 1).last().unwrap(), "3/4 length 1/4 notes 3:5");
    assert_eq!(beats(&song, 2), ["0 length 1/8 notes 3:6"]);
}

#[test]
fn insert_time_shifts_later_beats_and_drops_what_passes_the_barline() {
    let mut song = plain_sample_song();
    let applied = ok(
        &mut song,
        serde_json::json!({"tool": "insert_time", "bar": 1, "pos": "1/8", "length": "1/4"}),
    );
    assert_eq!(
        beats(&song, 1)[..4],
        [
            "0 length 1/8 notes 5:9",
            "1/8 length 1/8 rest",
            "1/4 length 1/8 rest",
            "3/8 length 1/8 notes 4:7",
        ]
    );
    assert_eq!(beats(&song, 1).len(), 8);
    let dropped: Vec<String> = applied
        .replaced
        .iter()
        .map(|replaced| serde_json::to_value(replaced).unwrap()["at"]["pos"].to_string())
        .collect();
    assert_eq!(dropped, ["\"3/4\"", "\"7/8\""]);
    assert_eq!(
        song.tracks[0].bars[1],
        plain_sample_song().tracks[0].bars[1]
    );
}

#[test]
fn delete_time_pulls_later_beats_earlier_and_keeps_the_cut_off_rest() {
    let mut song = plain_sample_song();
    let applied = ok(
        &mut song,
        serde_json::json!({"tool": "delete_time", "bar": 2, "pos": "0", "length": "1/4"}),
    );
    assert_eq!(
        beats(&song, 2),
        [
            "0 length 1/4 rest",
            "1/4 length 1/8 notes 3:7",
            "3/8 length 1/8 notes 3:9",
            "1/2 length 1/4 notes 2:8",
        ]
    );
    assert_eq!(applied.replaced.len(), 1);
    ok(
        &mut song,
        serde_json::json!({"tool": "delete_time", "bar": 2, "pos": "1/4", "length": "1/8"}),
    );
    assert_eq!(beats(&song, 2)[1], "1/4 length 1/8 notes 3:9");
    assert_eq!(
        song.tracks[0].bars[1].voices[0].length(),
        Fraction::new(5, 8)
    );
}

#[test]
fn time_commands_need_a_beat_and_a_positive_length() {
    let mut song = plain_sample_song();
    for tool in ["insert_time", "delete_time"] {
        let error = run(
            &mut song,
            serde_json::json!({"tool": tool, "bar": 1, "pos": "1/16", "length": "1/4"}),
        )
        .unwrap_err();
        assert_eq!(error.code(), "no_beat_at", "{tool}");
        for length in ["0", "-1/4", "2", "1/9223372036854775783"] {
            let error = run(
                &mut song,
                serde_json::json!({"tool": tool, "bar": 1, "pos": "0", "length": length}),
            )
            .unwrap_err();
            assert_eq!(error.code(), "invalid_time", "{tool} {length}");
        }
    }
}

#[test]
fn a_command_on_a_document_is_one_undo_step() {
    let mut document = Document::new(plain_sample_song());
    let command: Command = serde_json::from_value(serde_json::json!(
        {"tool": "remove_tuplet", "bar": 3, "pos": "1/4"}
    ))
    .unwrap();
    document
        .apply(crate::Author::User, "Remove tuplet", &command)
        .unwrap();
    document.undo().unwrap();
    assert_eq!(document.song(), &plain_sample_song());
}

#[test]
fn make_tuplet_refuses_a_gap_that_no_note_value_writes() {
    let mut song = new_document_song();
    ok(&mut song, write("0", "1/8", Some("7:4"), 1));
    ok(&mut song, write("1/2", "1/4", None, 2));
    let gap = crate::beat_text(&song.tracks[0].bars[0].voices[0].beats[1]);
    assert!(gap.starts_with("duration "), "{gap}");
    let pos = "1/14";
    let wrap = serde_json::json!({"tool": "make_tuplet", "bar": 1, "pos": pos, "to_pos": pos, "tuplet": "3:2"});
    assert_eq!(run(&mut song, wrap).unwrap_err().code(), "invalid_tuplet");
}

#[test]
fn a_bar_that_is_too_long_keeps_its_rewritten_beats() {
    let mut song = new_document_song();
    ok(&mut song, write("0", "1/2", None, 1));
    for (pos, fret) in [("1/2", 2), ("2/3", 3), ("5/6", 4)] {
        ok(&mut song, write(pos, "1/4", Some("3:2"), fret));
    }
    let mut next = write("0", "1/2", None, 9);
    next["bar"] = 2.into();
    ok(&mut song, next);
    ok(
        &mut song,
        serde_json::json!({"tool": "set_time_signature", "bar": 1, "sig": "3/4"}),
    );
    let after = song.tracks[0].bars[1].clone();

    let applied = ok(
        &mut song,
        serde_json::json!({"tool": "remove_tuplet", "bar": 1, "pos": "1/2"}),
    );
    assert_eq!(
        beats(&song, 1),
        [
            "0 length 1/2 notes 3:1",
            "1/2 length 1/4 notes 3:2",
            "3/4 length 1/4 notes 3:3",
            "1 length 1/4 notes 3:4",
        ]
    );
    assert_eq!(song.tracks[0].bars[1], after);
    assert!(applied.replaced.is_empty(), "{:?}", applied.replaced);
}

#[test]
fn make_tuplet_refuses_a_range_that_takes_part_of_a_group() {
    let mut song = new_document_song();
    for (pos, fret) in [("0", 1), ("1/12", 2), ("1/6", 3)] {
        ok(&mut song, write(pos, "1/8", Some("3:2"), fret));
    }
    ok(&mut song, write("1/4", "1/8", None, 4));
    ok(&mut song, write("3/8", "1/8", None, 5));
    let before = song.clone();
    let error = run(
        &mut song,
        serde_json::json!({"tool": "make_tuplet", "bar": 1, "pos": "1/6", "to_pos": "3/8", "tuplet": "3:2"}),
    )
    .unwrap_err();
    assert_eq!(error.code(), "invalid_range");
    assert!(error.to_string().contains("part of the tuplet"), "{error}");
    assert_eq!(song, before);
}

#[test]
fn a_beat_split_over_bars_reports_only_what_was_there_before() {
    let mut song = new_document_song();
    let mut next = write("0", "1/4", None, 9);
    next["bar"] = 2.into();
    ok(&mut song, next);
    let mut long = write("3/4", "1/4", None, 1);
    long["dots"] = 3.into();
    let applied = ok(&mut song, long);
    assert_eq!(applied.replaced.len(), 1, "{:?}", applied.replaced);
}
