//! Scheduling takes time in line with the length of the song.

mod common;

use std::time::Instant;

use common::*;

#[test]
fn ten_thousand_bars_of_ringing_whammy_and_hairpins_schedule_quickly() {
    let bar = |index: usize| {
        (0..8)
            .map(|eighth| {
                let string = 1 + u8::try_from(eighth % 6).expect("a string");
                let ringing = note_marks(beat(8, &[(string, 3)]), r#"{"let_ring":true}"#);
                let hairpin = if (index + eighth / 2).is_multiple_of(2) {
                    "crescendo"
                } else {
                    "diminuendo"
                };
                let marks = format!(
                    r#"{{"hairpin":"{hairpin}","whammy":[{{"time":0,"quarter_tones":0}},{{"time":12,"quarter_tones":-4}}]}}"#
                );
                beat_marks(ringing, &marks)
            })
            .collect()
    };
    let song = song((0..10_000).map(bar).collect());

    // Another job on the machine can spoil a try; a slower schedule misses the limit in all.
    let quick = (0..3).any(|_| {
        let started = Instant::now();
        let events = play(&song);
        let took = started.elapsed().as_secs_f64();
        assert!(events.events.len() > 80_000);
        println!("{took} s");
        took < 10.0
    });

    assert!(quick);
}
