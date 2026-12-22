//! Signs and jumps become the order in which bars are played.

mod common;

use common::{beat, near, picks, play, song};
use proptest::prelude::*;
use tabslinger_core::Fraction;
use tabslinger_core::PlacedSign;
use tabslinger_core::{
    Author, Command, Endings, InsertBars, OpenDocument, PlayCount, Sign, Song, Swing, TimeSignature,
};
use tabslinger_sound::play_order;
use tabslinger_sound::{ScheduleOptions, SongPos, Speed, TimeMap, Timeline, relocate, schedule};

/// Bars written as words: `|:` and `:|` or `:|3` repeat, digits are endings, and signs go by
/// their command names.
fn marked(bars: &[&str]) -> Song {
    let mut song = song(vec![Vec::new(); bars.len()]);
    for (master, marks) in song.bars.iter_mut().zip(bars) {
        for mark in marks.split_whitespace() {
            if mark == "|:" {
                master.repeat_start = true;
            } else if let Some(count) = mark.strip_prefix(":|") {
                master.repeat_end = PlayCount::new(count.parse().unwrap_or(2));
            } else if let Ok(sign) =
                serde_json::from_value::<Sign>(serde_json::Value::String(mark.into()))
            {
                match sign.placed() {
                    PlacedSign::Start(sign) => master.start_sign = Some(sign),
                    PlacedSign::End(sign) => master.end_sign = Some(sign),
                }
            } else {
                let numbers = mark.bytes().map(|digit| digit - b'0');
                master.ending = Endings::new(numbers).expect("ending numbers");
            }
        }
    }
    song
}

/// The played bars, numbered from 1.
fn order(bars: &[&str]) -> Vec<usize> {
    play_order(&marked(bars))
        .iter()
        .map(|played| played.bar + 1)
        .collect()
}

#[test]
fn da_capo_goes_to_the_start_once() {
    assert_eq!(order(&["", "dc", ""]), [1, 2, 1, 2, 3]);
}

#[test]
fn al_fine_stops_after_the_fine_bar_which_does_nothing_before_the_jump() {
    assert_eq!(order(&["", "fine", "dc_al_fine", ""]), [1, 2, 3, 1, 2]);
    assert_eq!(order(&["", "fine", ""]), [1, 2, 3]);
}

#[test]
fn a_plain_jump_passes_fine_and_to_coda() {
    assert_eq!(
        order(&["", "fine", "to_coda", "dc", "coda"]),
        [1, 2, 3, 4, 1, 2, 3, 4, 5]
    );
}

#[test]
fn al_coda_goes_from_to_coda_to_the_coda_after_the_jump_only() {
    assert_eq!(
        order(&["segno", "to_coda", "", "ds_al_coda", "coda"]),
        [1, 2, 3, 4, 1, 2, 5]
    );
}

#[test]
fn dal_segno_goes_to_the_last_segno_at_or_before_it() {
    assert_eq!(order(&["segno", "segno", "ds", ""]), [1, 2, 3, 2, 3, 4]);
    assert_eq!(order(&["", "segno ds"]), [1, 2, 2]);
}

#[test]
fn a_missing_target_plays_on() {
    assert_eq!(order(&["", "ds", "segno"]), [1, 2, 3]);
    assert_eq!(order(&["", "dc_al_fine"]), [1, 2, 1, 2]);
    assert_eq!(order(&["to_coda", "dc_al_coda", ""]), [1, 2, 1, 2, 3]);
    assert_eq!(
        order(&["coda", "to_coda", "dc_al_coda"]),
        [1, 2, 3, 1, 2, 3]
    );
}

#[test]
fn repeats_are_not_taken_again_after_a_jump() {
    assert_eq!(order(&["|:", ":|", "dc"]), [1, 2, 1, 2, 3, 1, 2, 3]);
}

#[test]
fn after_a_jump_only_the_last_ending_plays() {
    assert_eq!(order(&["|:", "1 :|", "2", "dc"]), [1, 2, 1, 3, 4, 1, 3, 4]);
    assert_eq!(
        order(&["|:", "12 :|3", "3", "dc"]),
        [1, 2, 1, 2, 1, 3, 4, 1, 3, 4]
    );
    assert_eq!(
        order(&["|:", "1", "1 :|", "2", "dc"]),
        [1, 2, 3, 1, 4, 5, 1, 4, 5]
    );
}

#[test]
fn a_jump_on_a_repeat_end_waits_for_the_last_pass() {
    assert_eq!(order(&["|:", ":| dc", ""]), [1, 2, 1, 2, 1, 2, 3]);
}

#[test]
fn a_jump_under_a_later_ending_is_taken_on_that_pass() {
    assert_eq!(order(&["|: segno", "1 :|", "2 ds"]), [1, 2, 1, 3, 1, 3]);
}

#[test]
fn a_second_jump_is_not_taken() {
    assert_eq!(order(&["segno", "ds", "dc"]), [1, 2, 1, 2, 3]);
}

#[test]
fn passes_after_a_jump_are_told_apart() {
    let played = play_order(&marked(&["", "dc"]));
    let after: Vec<bool> = played.iter().map(|bar| bar.after_jump).collect();
    assert_eq!(after, [false, false, true, true]);
}

fn bar_words() -> impl Strategy<Value = String> {
    let repeat_start = prop::option::of(Just("|:"));
    let repeat_end = prop::option::weighted(0.3, prop::sample::select(vec![":|", ":|3", ":|16"]));
    let ending = prop::option::weighted(0.3, prop::sample::select(vec!["1", "2", "12", "3"]));
    let start = prop::option::weighted(0.3, prop::sample::select(vec!["segno", "coda"]));
    let end = prop::option::weighted(
        0.4,
        prop::sample::select(vec![
            "to_coda",
            "fine",
            "dc",
            "dc_al_fine",
            "dc_al_coda",
            "ds",
            "ds_al_fine",
            "ds_al_coda",
        ]),
    );
    (repeat_start, repeat_end, ending, start, end).prop_map(|(a, b, c, d, e)| {
        [a, b, c, d, e]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    /// A passage is played at most 16 times before the one jump, and every bar once after it.
    #[test]
    fn every_course_ends(bars in prop::collection::vec(bar_words(), 1..24)) {
        let words: Vec<&str> = bars.iter().map(String::as_str).collect();
        let song = marked(&words);
        let played = play_order(&song);
        let before = played.iter().filter(|bar| !bar.after_jump).count();
        let after = played.len() - before;
        prop_assert!(before <= 16 * words.len(), "{before}");
        prop_assert!(after <= words.len(), "{after}");
        let mut seen = std::collections::HashSet::new();
        for bar in &played {
            prop_assert!(seen.insert((bar.bar, bar.pass, bar.after_jump)));
        }
    }
}

#[test]
fn a_span_and_the_times_follow_the_jumps() {
    let mut song = marked(&["segno", "to_coda", "", "ds_al_coda", "coda"]);
    for (index, bar) in song.tracks[0].bars.iter_mut().enumerate() {
        bar.voices[0].beats = vec![beat(1, &[(1, u8::try_from(index).unwrap())])];
    }
    let map = TimeMap::new(&song, Speed::default());
    near(map.total(), 7.0 * 2.0);
    assert_eq!(map.first_played(4), Some(6));
    assert_eq!(map.at(9.0).map(|place| place.bar), Some(0));
    let from = SongPos {
        bar: 4,
        pos: Fraction::ZERO,
    };
    let coda = schedule(
        &song,
        0,
        &ScheduleOptions {
            from,
            ..Default::default()
        },
    );
    let played: Vec<f64> = picks(&play(&song))
        .iter()
        .map(|pick| pick.2.pitch)
        .collect();
    let fret = |pitch: f64| (pitch - 64.0) as usize + 1;
    let bars: Vec<usize> = played.into_iter().map(fret).collect();
    assert_eq!(bars, [1, 2, 3, 4, 1, 2, 5]);
    assert_eq!(picks(&coda).len(), 1);
    near(coda.end, 2.0);
}

#[test]
fn an_edit_during_play_keeps_the_place_on_the_same_side_of_the_jump() {
    let mut open = OpenDocument::new(marked(&["segno", "", "ds", ""]));
    let ids = |open: &OpenDocument| {
        let document = open.document();
        (0..document.song().bars.len())
            .filter_map(|bar| document.bar_id(bar))
            .collect::<Vec<_>>()
    };
    let timeline =
        |open: &OpenDocument| Timeline::new(open.document().song(), ids(open), Speed::default());
    let old = timeline(&open);
    // Bar 2 again, after the jump: played bars are 1 2 3 1 2 3 4.
    let edit = Command::InsertBars(InsertBars { bar: 4, count: 1 });
    open.session_mut()
        .edit_document(|document| document.apply(Author::User, "insert", &edit))
        .expect("a bar goes in");
    let new = timeline(&open);
    near(relocate(&old, &new, 9.0).expect("still there"), 9.0);
}

#[test]
fn the_metronome_clicks_with_the_swung_notes() {
    let mut song = marked(&[""]);
    song.bars[0].meter = TimeSignature::new(5, 8).expect("a meter");
    song.bars[0].swing = Swing::Eighths;
    let ids = vec![
        OpenDocument::new(song.clone())
            .document()
            .bar_id(0)
            .unwrap(),
    ];
    let timeline = Timeline::new(&song, ids, Speed::default());
    let clicks: Vec<f64> = timeline.clicks().iter().map(|click| click.at).collect();
    let third = 0.5 / 3.0;
    let expected = [0.0, 2.0 * third, 3.0 * third, 5.0 * third, 1.0];
    assert_eq!(clicks.len(), expected.len(), "{clicks:?}");
    clicks.iter().zip(expected).for_each(|(&at, e)| near(at, e));
}
