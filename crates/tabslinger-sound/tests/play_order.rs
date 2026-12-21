//! Repeats and endings become the order in which bars are played.

mod common;

use common::song;
use tabslinger_core::{Endings, PlayCount, Song};
use tabslinger_sound::{MAX_PLAYED_BARS, play_order};

/// Bars written as words: `|:` starts a repeat, `:|` or `:|3` ends one, digits are endings.
fn marked(bars: &[&str]) -> Song {
    let mut song = song(vec![Vec::new(); bars.len()]);
    for (master, marks) in song.bars.iter_mut().zip(bars) {
        for mark in marks.split_whitespace() {
            if mark == "|:" {
                master.repeat_start = true;
            } else if let Some(count) = mark.strip_prefix(":|") {
                master.repeat_end = PlayCount::new(count.parse().unwrap_or(2));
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
fn bars_without_marks_play_once() {
    assert_eq!(order(&["", "", ""]), [1, 2, 3]);
}

#[test]
fn a_repeat_plays_its_passage_as_often_as_its_count() {
    assert_eq!(order(&["", "|:", ":|", ""]), [1, 2, 3, 2, 3, 4]);
    assert_eq!(order(&["|:", ":|3"]), [1, 2, 1, 2, 1, 2]);
    assert_eq!(order(&["|: :|", ""]), [1, 1, 2]);
}

#[test]
fn an_end_without_a_start_goes_back_to_the_song_start_or_the_last_end() {
    assert_eq!(order(&["", ":|", ""]), [1, 2, 1, 2, 3]);
    assert_eq!(order(&["", ":|", "", ":|"]), [1, 2, 1, 2, 3, 4, 3, 4]);
}

#[test]
fn endings_play_on_their_pass() {
    assert_eq!(order(&["|:", "1 :|", "2", ""]), [1, 2, 1, 3, 4]);
    assert_eq!(order(&["|:", "12 :|3", "3"]), [1, 2, 1, 2, 1, 3]);
}

#[test]
fn a_later_ending_brings_the_repeat_round_again() {
    assert_eq!(order(&["|:", "1 :|", "2 :|", "3"]), [1, 2, 1, 3, 1, 4]);
    assert_eq!(order(&["|:", "1 :|", "2 :|", ""]), [1, 2, 1, 3, 4]);
}

#[test]
fn a_new_passage_after_endings_counts_from_the_first_pass() {
    assert_eq!(
        order(&["|:", "1 :|", "2", "", "1 :|", "2"]),
        [1, 2, 1, 3, 4, 5, 4, 6]
    );
}

#[test]
fn nested_looking_marks_repeat_the_inner_start() {
    assert_eq!(order(&["|:", "|:", ":|", ":|"]), [1, 2, 3, 2, 3, 4, 4]);
    assert_eq!(order(&["|:", "|:"]), [1, 2]);
}

#[test]
fn an_endless_looking_song_stops_at_the_cap() {
    let mut bars = vec![":|16"; 10_000];
    bars[0] = "|: :|16";
    let played = play_order(&marked(&bars)).len();
    assert!(played <= MAX_PLAYED_BARS, "{played}");
}
