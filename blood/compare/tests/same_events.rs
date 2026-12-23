//! The Blood schedule gives the events of the Rust one, number by number.

#[path = "../../oracle/src/random_song.rs"]
mod random_song;

use blood_compare::{BloodSong, EventRows, event_rows};
use random_song::random_song;
use tabslinger_core::{Fraction, Song, decode_song, long_sample_song, sample_song, technique_song};
use tabslinger_sound::{ScheduleOptions, SongPos, Speed, schedule};

const RANDOM_SONGS: u64 = 1_000;

/// The whole song, then parts of it at other speeds, which follow from the seed.
fn options(seed: u64) -> [(ScheduleOptions, f64); 4] {
    let part = |from: u64, to: Option<u64>, speed: f64| {
        let place = |at: u64| SongPos {
            bar: (at / 16 % 8) as usize,
            pos: Fraction::new((at % 16) as i64, 16),
        };
        let options = ScheduleOptions {
            from: place(from),
            to: to.map(place),
            speed: Speed::new(speed).expect("a speed"),
        };
        (options, speed)
    };
    [
        part(0, None, 1.0),
        part(seed * 7, None, 0.5),
        part(seed * 5, Some(seed * 11), 1.3),
        part(0, Some(seed * 3), 4.0),
    ]
}

/// The first number that differs by more than `most`, in words.
fn difference(rust: &EventRows, blood: &EventRows, most: f64) -> Option<String> {
    if rust.counts != blood.counts {
        return Some(format!("counts {:?}, not {:?}", blood.counts, rust.counts));
    }
    let pairs = rust.rows.iter().zip(&blood.rows).enumerate();
    pairs
        .filter(|(_, (a, b))| (*a - *b).abs() > most || a.is_nan() != b.is_nan())
        .map(|(at, (a, b))| format!("number {at} is {b:?}, not {a:?}"))
        .next()
}

fn check(
    name: &str,
    song: &Song,
    seed: u64,
    wrong: &mut Vec<String>,
    inexact: &mut usize,
    numbers: &mut usize,
) {
    let blood = BloodSong::new(song);
    for track in 0..song.tracks.len() {
        for (number, (options, speed)) in options(seed).into_iter().enumerate() {
            let expected = event_rows(&schedule(song, track, &options));
            *numbers += expected.rows.len();
            let actual = blood.schedule(track, options, speed);
            if let Some(difference) = difference(&expected, &actual, 1e-9) {
                wrong.push(format!(
                    "{name}, track {track}, part {number}: {difference}"
                ));
            } else if let Some(difference) = difference(&expected, &actual, 0.0) {
                *inexact += 1;
                if *inexact < 5 {
                    println!("{name}, part {number}, last bits: {difference}");
                }
            }
        }
    }
}

#[test]
fn every_song_gives_the_same_events() {
    let (mut wrong, mut inexact, mut numbers) = (Vec::new(), 0, 0);
    check(
        "sample",
        &sample_song(),
        3,
        &mut wrong,
        &mut inexact,
        &mut numbers,
    );
    check(
        "long",
        &long_sample_song(300),
        5,
        &mut wrong,
        &mut inexact,
        &mut numbers,
    );
    check(
        "technique",
        &technique_song(),
        7,
        &mut wrong,
        &mut inexact,
        &mut numbers,
    );
    for seed in 0..RANDOM_SONGS {
        let song = decode_song(&random_song(seed).to_string()).expect("a song");
        check(
            &format!("random {seed}"),
            &song,
            seed,
            &mut wrong,
            &mut inexact,
            &mut numbers,
        );
    }
    println!("{numbers} numbers, {inexact} schedules differ in the last bits only");
    let shown = &wrong[..wrong.len().min(20)];
    assert!(wrong.is_empty(), "{} differ: {shown:#?}", wrong.len());
}
