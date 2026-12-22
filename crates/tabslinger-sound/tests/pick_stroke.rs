//! Pick strokes colour the pick a little and move nothing in time.

mod common;

use common::*;
use tabslinger_core::{Beat, Strum};

fn stroked(beat: Beat, direction: Strum) -> Beat {
    marked(beat, |marks| marks.pick_stroke = Some(direction))
}

/// `(time, string, velocity)` of every pick of one chord beat.
fn hits(beat: Beat) -> Vec<(f64, usize, f64)> {
    picks(&play(&one_bar(vec![beat])))
        .into_iter()
        .map(|(at, string, pick)| (at, string, pick.velocity))
        .collect()
}

#[test]
fn an_up_stroke_is_a_little_softer_and_no_later() {
    let chord = || beat(4, &[(1, 0), (3, 1), (6, 3)]);
    let plain = hits(chord());
    assert_eq!(hits(stroked(chord(), Strum::Down)), plain);
    let up = hits(stroked(chord(), Strum::Up));
    assert_eq!(up.len(), plain.len());
    for (up, plain) in up.iter().zip(&plain) {
        assert_eq!((up.0, up.1), (plain.0, plain.1));
        let share = up.2 / plain.2;
        assert!((0.85..1.0).contains(&share), "{share}");
    }
}

#[test]
fn an_up_stroke_beside_a_down_strum_changes_nothing() {
    let strummed = || {
        marked(beat(4, &[(1, 0), (3, 1), (6, 3)]), |marks| {
            marks.strum = Some(Strum::Down);
        })
    };
    assert_eq!(hits(stroked(strummed(), Strum::Up)), hits(strummed()));
}
