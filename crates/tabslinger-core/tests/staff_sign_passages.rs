//! No time edit cuts a hole in a barre or octave passage, or a swell in two.

use proptest::prelude::*;
use serde_json::{Value, json};
use tabslinger_core::{Beat, Command, Song, beat_text, execute, sample_song};

/// The sample song with no marks, and one passage from `first` through `last` (beats of the
/// song in order).
fn passage(mark: &Value, first: usize, last: usize) -> Song {
    let mut song = sample_song();
    for bar in &mut song.tracks[0].bars {
        for beat in bar.voices.iter_mut().flat_map(|voice| &mut voice.beats) {
            beat.marks = Default::default();
        }
    }
    let places = places(&song);
    let (from, to) = (&places[first], &places[last.min(places.len() - 1)]);
    let command = json!({"tool": "set_mark", "bar": from.0, "pos": from.1,
                         "to": {"bar": to.0, "pos": to.1}, "mark": mark});
    run(&mut song, command);
    assert!(beats(&song).any(signed), "no passage was made: {mark}");
    song
}

fn signed(beat: &Beat) -> bool {
    let marks = &beat.marks;
    marks.barre.is_some() || marks.octave.is_some() || marks.swell.is_some()
}

/// `(bar number, position)` of every beat of the first voice.
fn places(song: &Song) -> Vec<(usize, String)> {
    let bars = song.tracks[0].bars.iter().enumerate();
    bars.flat_map(|(bar, data)| {
        let starts = data.voices[0].starts();
        starts
            .into_iter()
            .map(move |pos| (bar + 1, json!(pos).as_str().expect("text").into()))
    })
    .collect()
}

fn beats(song: &Song) -> impl Iterator<Item = &Beat> {
    let bars = song.tracks[0].bars.iter();
    bars.flat_map(|bar| &bar.voices[0].beats)
}

/// Runs `command` if the song takes it.
fn run(song: &mut Song, command: Value) {
    let command: Command = serde_json::from_value(command).expect("a command");
    let mut next = song.clone();
    if execute(&mut next, &command).is_ok() {
        *song = next;
    }
}

fn hole(song: &Song) -> bool {
    let marked: Vec<bool> = beats(song).map(signed).collect();
    let first = marked.iter().position(|&on| on);
    let last = marked.iter().rposition(|&on| on);
    first
        .zip(last)
        .is_some_and(|(first, last)| marked[first..last].contains(&false))
}

/// True when a beat of a swell does not join the one before it, so it starts a swell of its
/// own.
fn cut(song: &Song) -> bool {
    let swells = beats(song).skip_while(|beat| beat.marks.swell.is_none());
    swells
        .skip(1)
        .any(|beat| beat.marks.swell.is_some() && !beat.marks.swell_joined)
}

#[derive(Clone, Debug)]
struct Edit {
    kind: u8,
    beat: usize,
    other: usize,
    length: u8,
    past_end: bool,
}

fn edit() -> impl Strategy<Value = Edit> {
    (0u8..7, 0usize..24, 0usize..6, 0u8..5, any::<bool>()).prop_map(
        |(kind, beat, other, length, past_end)| Edit {
            kind,
            beat,
            other,
            length,
            past_end,
        },
    )
}

/// The edit as a command on a beat that `song` has now.
fn command(song: &Song, edit: &Edit) -> Value {
    let places = places(song);
    let at = edit.beat % places.len();
    let (bar, pos) = &places[at];
    let length = ["1", "1/2", "1/4", "1/8", "1/16"][usize::from(edit.length)];
    let note = json!([{"string": 1, "fret": 7}]);
    match edit.kind {
        0 => {
            let to = &places[(at + edit.other).min(places.len() - 1)];
            json!({"tool": "make_tuplet", "bar": bar, "pos": pos, "to_pos": to.1,
                   "tuplet": if edit.length.is_multiple_of(2) { "3:2" }
                             else { "5:4" }})
        }
        1 => json!({"tool": "remove_tuplet", "bar": bar, "pos": pos}),
        2 => json!({"tool": "insert_time", "bar": bar, "pos": pos, "length": length}),
        3 => json!({"tool": "delete_time", "bar": bar, "pos": pos, "length": length}),
        4 => json!({"tool": "set_duration", "bar": bar, "pos": pos, "length": length}),
        5 => json!({"tool": "delete_beat", "bar": bar, "pos": pos}),
        _ if edit.past_end => {
            let late = ["1/2", "3/4", "7/8", "15/16", "5/8"][usize::from(edit.length)];
            json!({"tool": "write_beat", "bar": bar, "pos": late, "length": "1/16",
                   "notes": note})
        }
        _ => json!({"tool": "write_beat", "bar": bar, "pos": pos, "length": length,
                    "notes": note}),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4000))]

    #[test]
    fn time_edits_leave_no_hole_in_a_passage(
        sign in 0u8..3,
        first in 0usize..20,
        span in 1usize..16,
        edits in prop::collection::vec(edit(), 1..8),
    ) {
        let mark = match sign {
            0 => json!({"type": "octave", "shift": "8va"}),
            1 => json!({"type": "barre", "fret": 7}),
            _ => json!({"type": "swell", "shape": "out"}),
        };
        let mut song = passage(&mark, first, first + span);
        for edit in &edits {
            let command = command(&song, edit);
            run(&mut song, command.clone());
            let texts: Vec<String> = beats(&song).map(beat_text).collect();
            prop_assert!(!hole(&song), "after {command}: {texts:?}");
            prop_assert!(!cut(&song), "after {command}: {texts:?}");
        }
    }
}
