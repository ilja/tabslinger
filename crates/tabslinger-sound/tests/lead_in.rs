//! What leads into a beat (a rake, grace notes) as the engine plays it: from where play starts,
//! round a loop, and never past the end of a range.

mod common;
mod player_songs;

use common::{beat, marked, one_bar, song};
use player_songs::{RATE, play, source};
use tabslinger_core::{Beat, Fraction, OpenDocument, Rake, RakeStrings, Song, Strum};
use tabslinger_sound::{Command, Engine, Playback, Remote, SongPos, link};

/// Seconds a three-string rake takes.
const LEAD: f64 = 3.0 * 0.028;

fn raked(beat: Beat) -> Beat {
    marked(beat, |marks| {
        marks.rake = Some(Rake {
            direction: Strum::Down,
            strings: RakeStrings::new(3).expect("a count"),
        });
    })
}

fn at(bar: usize, quarter: i64) -> SongPos {
    SongPos {
        bar,
        pos: Fraction::new(quarter, 4),
    }
}

fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)).round() as usize
}

fn loaded(song: &Song, range: Option<(SongPos, Option<SongPos>)>) -> (Remote, Engine) {
    let open = OpenDocument::new(song.clone());
    let mut source = source(&open, song);
    source.range = range;
    let (mut remote, engine) = link(RATE);
    remote.send(Command::Load(Playback::new(source, RATE)));
    (remote, engine)
}

fn render(engine: &mut Engine, seconds: f64) -> Vec<f32> {
    let mut out = vec![[0.0; 2]; frames(seconds)];
    engine.render(&mut out);
    out.iter().map(|frame| frame[0]).collect()
}

fn peak(samples: &[f32], from: f64, to: f64) -> f32 {
    samples[frames(from)..frames(to)]
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

#[test]
fn a_range_that_ends_before_a_raked_beat_plays_none_of_its_rake() {
    let grace = |mut beat: Beat| {
        let marks = r#"{"grace":[{"string":1,"fret":2,"length":"1/32"}]}"#;
        beat.marks = serde_json::from_str(marks).expect("beat marks");
        beat
    };
    let quarters = |third: Beat| {
        let quarter = || beat(4, &[(2, 1)]);
        one_bar(vec![quarter(), quarter(), third, quarter()])
    };
    let plain = quarters(beat(4, &[(3, 5)]));
    for target in [raked(beat(4, &[(3, 5)])), grace(beat(4, &[(3, 5)]))] {
        for looping in [false, true] {
            let outputs = [&quarters(target.clone()), &plain].map(|song| {
                let (mut remote, mut engine) = loaded(song, Some((at(0, 0), Some(at(0, 2)))));
                remote.send(Command::Loop(looping));
                remote.send(play(0.0));
                render(&mut engine, 2.5)
            });
            assert!(outputs[0] == outputs[1], "loop {looping}");
        }
    }
}

/// A rest, then a bar that starts on a raked note.
fn raked_second_bar() -> Song {
    song(vec![
        vec![beat(1, &[])],
        vec![raked(beat(4, &[(3, 9)])), beat(4, &[]), beat(2, &[])],
    ])
}

#[test]
fn play_from_a_raked_beat_sounds_the_rake_and_shows_the_beat() {
    let song = raked_second_bar();
    let (mut remote, mut engine) = loaded(&song, None);
    remote.send(play(2.0));
    let start = render(&mut engine, 0.01);
    assert_eq!(remote.status().frame, frames(2.0) as u64);

    let (mut remote, mut early) = loaded(&song, None);
    remote.send(play(2.0 - LEAD));
    assert_eq!(start, render(&mut early, 0.01));
}

#[test]
fn every_pass_of_a_loop_has_the_rake_of_its_first_beat() {
    let song = raked_second_bar();
    let (mut remote, mut engine) = loaded(&song, Some((at(1, 0), Some(at(1, 4)))));
    remote.send(Command::Loop(true));
    remote.send(play(2.0));
    let out = render(&mut engine, 4.5);
    for pass in [0.0, 2.0] {
        let hits = peak(&out, pass + 0.006, pass + LEAD - 0.006);
        let target = peak(&out, pass + LEAD, pass + LEAD + 0.2);
        assert!(
            hits > 0.02 * target && hits < 0.8 * target,
            "{hits} {target}"
        );
    }
}

#[test]
fn after_a_count_in_the_rake_leads_onto_the_downbeat() {
    let song = raked_second_bar();
    let (mut remote, mut engine) = loaded(&song, None);
    remote.send(Command::Play {
        from: 2.0,
        count_in: true,
    });
    let out = render(&mut engine, 2.5);
    // Four clicks half a second apart, then the note on the fifth beat.
    assert_eq!(peak(&out, 1.7, 2.0 - LEAD - 0.01), 0.0);
    let hits = peak(&out, 2.0 - LEAD + 0.006, 1.99);
    let target = peak(&out, 2.0, 2.2);
    assert!(
        hits > 0.02 * target && hits < 0.8 * target,
        "{hits} {target}"
    );
}
