//! set_mark, clear_mark, set_repeat and set_ending.

use serde_json::{Value, json};

use super::*;
use crate::{bars_text, bars_view, decode_song, encode_song, plain_sample_song};

fn run(song: &mut Song, command: Value) -> Result<Applied, CommandError> {
    let command: Command = serde_json::from_value(command).expect("a command");
    execute(song, &command)
}

fn ok(song: &mut Song, command: Value) {
    run(song, command).expect("command succeeds");
}

/// The get_bars lines of bar `bar`: the bar line, the voice line and the beats.
fn lines(song: &Song, bar: u32) -> Vec<String> {
    let view = bars_view(song, 1, bar, Some(bar)).unwrap();
    bars_text(&view)
        .lines()
        .skip(1)
        .map(str::to_string)
        .collect()
}

fn set(pos: &str, mark: Value) -> Value {
    json!({"tool": "set_mark", "bar": 8, "pos": pos, "mark": mark})
}

#[test]
fn every_mark_prints_after_the_beat_and_clears_again() {
    let cases = [
        (json!({"type": "dynamic", "level": "mf"}), "dynamic", "mf"),
        (
            json!({"type": "hairpin", "direction": "crescendo"}),
            "hairpin",
            "cresc",
        ),
        (
            json!({"type": "hairpin", "direction": "diminuendo"}),
            "hairpin",
            "dim",
        ),
        (json!({"type": "fermata"}), "fermata", "fermata"),
        (
            json!({"type": "chord_name", "name": " Em "}),
            "chord_name",
            "chord \"Em\"",
        ),
        (
            json!({"type": "text", "text": "a \"}\" b"}),
            "text",
            "text \"a \\\"}\\\" b\"",
        ),
    ];
    for (mark, kind, printed) in cases {
        let mut song = plain_sample_song();
        let before = song.clone();
        ok(&mut song, set("0", mark));
        assert_eq!(
            lines(&song, 8)[2],
            format!("pos 0 length 1 notes 3:9 4:9 5:7 beat{{{printed}}}")
        );
        assert_eq!(decode_song(&encode_song(&song)), Ok(song.clone()));
        ok(
            &mut song,
            json!({"tool": "clear_mark", "bar": 8, "pos": "0", "type": kind}),
        );
        assert_eq!(song, before, "{kind}");
    }
}

#[test]
fn a_hairpin_takes_a_range_and_other_marks_do_not() {
    let mut song = plain_sample_song();
    let hairpin = json!({"tool": "set_mark", "bar": 1, "pos": "3/4",
        "to": {"bar": 2, "pos": "1/2"}, "mark": {"type": "hairpin", "direction": "crescendo"}});
    ok(&mut song, hairpin);
    let marked = |song: &Song, bar: u32| {
        lines(song, bar)
            .iter()
            .filter(|line| line.ends_with("beat{cresc}"))
            .count()
    };
    assert_eq!((marked(&song, 1), marked(&song, 2)), (2, 2));
    let fermata = json!({"tool": "set_mark", "bar": 1, "pos": "0",
        "to": {"bar": 1, "pos": "1/8"}, "mark": {"type": "fermata"}});
    assert_eq!(
        run(&mut song, fermata).unwrap_err().code(),
        "range_not_allowed"
    );
}

#[test]
fn delete_beat_leaves_the_score_marks_on_the_rest() {
    let mut song = plain_sample_song();
    ok(&mut song, set("0", json!({"type": "fermata"})));
    ok(
        &mut song,
        json!({"tool": "set_technique", "bar": 8, "pos": "0",
            "technique": {"type": "strum", "direction": "down"}}),
    );
    ok(
        &mut song,
        json!({"tool": "delete_beat", "bar": 8, "pos": "0"}),
    );
    assert_eq!(lines(&song, 8)[2], "pos 0 length 1 rest beat{fermata}");
}

#[test]
fn repeat_signs_and_endings_print_on_the_bar_line() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        json!({"tool": "set_repeat", "bar": 2, "start": true}),
    );
    ok(
        &mut song,
        json!({"tool": "set_repeat", "bar": 4, "end": true}),
    );
    assert_eq!(
        lines(&song, 2)[0],
        "bar 2 meter 4/4 key E minor tempo 96 repeat-start"
    );
    assert_eq!(
        lines(&song, 4)[0],
        "bar 4 meter 4/4 key E minor tempo 96 repeat-end x2"
    );
    ok(
        &mut song,
        json!({"tool": "set_repeat", "bar": 4, "count": 3}),
    );
    ok(
        &mut song,
        json!({"tool": "set_ending", "bar": 3, "last_bar": 4, "numbers": [2, 1]}),
    );
    assert_eq!(
        lines(&song, 4)[0],
        "bar 4 meter 4/4 key E minor tempo 96 repeat-end x3 ending 1,2"
    );
    assert_eq!(decode_song(&encode_song(&song)), Ok(song.clone()));

    // A new bar takes over no repeat signs.
    ok(
        &mut song,
        json!({"tool": "insert_bars", "bar": 5, "count": 1}),
    );
    assert_eq!(song.bars[4].repeat_end, None);
    assert!(song.bars[4].ending.is_empty());

    ok(
        &mut song,
        json!({"tool": "set_repeat", "bar": 4, "end": null}),
    );
    ok(
        &mut song,
        json!({"tool": "set_repeat", "bar": 2, "start": false}),
    );
    ok(
        &mut song,
        json!({"tool": "set_ending", "bar": 3, "last_bar": 4, "numbers": []}),
    );
    ok(
        &mut song,
        json!({"tool": "delete_bars", "bar": 5, "count": 1}),
    );
    assert_eq!(song, plain_sample_song());
}

#[test]
fn repeats_and_endings_check_their_bars_and_numbers() {
    let mut song = plain_sample_song();
    for command in [
        json!({"tool": "set_repeat", "bar": 9, "start": true}),
        json!({"tool": "set_ending", "bar": 0, "numbers": [1]}),
        json!({"tool": "set_ending", "bar": 5, "last_bar": 4, "numbers": [1]}),
    ] {
        assert!(run(&mut song, command.clone()).is_err(), "{command}");
    }
    for command in [
        json!({"tool": "set_repeat", "bar": 1, "count": 1}),
        json!({"tool": "set_repeat", "bar": 1, "count": 17}),
        json!({"tool": "set_ending", "bar": 1, "numbers": [9]}),
        json!({"tool": "set_mark", "bar": 1, "pos": "0", "mark": {"type": "text", "text": " "}}),
    ] {
        assert!(
            serde_json::from_value::<Command>(command.clone()).is_err(),
            "{command}"
        );
    }
}

fn voices_on_bar_8() -> Song {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        json!({"tool": "set_voices_enabled", "enabled": true}),
    );
    ok(
        &mut song,
        json!({"tool": "write_beat", "bar": 8, "voice": 2, "pos": "0", "length": "1/2", "rest": true}),
    );
    song
}

fn sound(voice: u32, sound: &str) -> Value {
    json!({"tool": "set_mark", "bar": 8, "voice": voice, "pos": "0",
        "mark": {"type": "sound", "sound": sound}})
}

fn voice_sounds(song: &Song) -> Vec<Option<crate::TrackSound>> {
    song.tracks[0].bars[7]
        .voices
        .iter()
        .map(|voice| voice.beats[0].marks.sound)
        .collect()
}

#[test]
fn setting_a_sound_takes_away_a_different_one_of_another_voice() {
    use crate::TrackSound::Distorted;
    let mut song = voices_on_bar_8();
    ok(&mut song, sound(2, "clean"));

    ok(&mut song, sound(1, "distorted"));
    assert_eq!(voice_sounds(&song), [Some(Distorted), None]);

    ok(&mut song, sound(2, "distorted"));
    assert_eq!(voice_sounds(&song), [Some(Distorted), Some(Distorted)]);

    ok(
        &mut song,
        json!({"tool": "clear_mark", "bar": 8, "voice": 1, "pos": "0", "type": "sound"}),
    );
    assert_eq!(voice_sounds(&song), [None, None]);
}

#[test]
fn a_song_with_sounds_that_disagree_loads_and_the_lowest_voice_wins() {
    let mut song = voices_on_bar_8();
    for (voice, sound) in [
        (0, crate::TrackSound::Distorted),
        (1, crate::TrackSound::Clean),
    ] {
        song.tracks[0].bars[7].voices[voice].beats[0].marks.sound = Some(sound);
    }

    let loaded = decode_song(&encode_song(&song)).unwrap();

    assert_eq!(loaded, song);
    let held = loaded.tracks[0].sounds().at(7, crate::Fraction::ZERO);
    assert_eq!(held, crate::TrackSound::Distorted);
}

#[test]
fn a_sound_mark_stays_when_its_beat_turns_into_a_rest_and_is_read_back() {
    let mut song = plain_sample_song();
    ok(
        &mut song,
        set("0", json!({"type": "sound", "sound": "distorted"})),
    );
    for string in [3, 4, 5] {
        ok(
            &mut song,
            json!({"tool": "delete_note", "bar": 8, "pos": "0", "string": string}),
        );
    }

    assert!(
        lines(&song, 8)[2].ends_with("beat{sound distorted}"),
        "{:?}",
        lines(&song, 8)
    );
}
