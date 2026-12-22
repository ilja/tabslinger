//! The rake: muted picks across the strings beside the target, timed from the beat before.

mod common;

use common::*;
use tabslinger_core::{Beat, Rake, RakeStrings, Strum, Voice};
use tabslinger_sound::{
    AmpSound, Guitar, GuitarOptions, ScheduleOptions, SongPos, Speed, TrackEvents, schedule,
};

const RATE: u32 = 44_100;

fn raked(beat: Beat, direction: Strum, count: u8) -> Beat {
    marked(beat, |marks| {
        marks.rake = Some(Rake {
            direction,
            strings: RakeStrings::new(count).expect("a count"),
        });
    })
}

/// `(time, string, dead, velocity)` of every pick.
fn hits(events: &TrackEvents) -> Vec<(f64, usize, bool, f64)> {
    picks(events)
        .into_iter()
        .map(|(at, string, pick)| (at, string, pick.dead, pick.velocity))
        .collect()
}

fn rest_then_rake(direction: Strum) -> TrackEvents {
    play(&one_bar(vec![
        beat(4, &[]),
        raked(beat(4, &[(3, 5)]), direction, 3),
    ]))
}

#[test]
fn a_rake_crosses_its_strings_before_the_beat_and_the_target_lands_on_it() {
    let down = hits(&rest_then_rake(Strum::Down));
    let strings: Vec<usize> = down.iter().map(|hit| hit.1).collect();
    assert_eq!(strings, [6, 5, 4, 3]);
    assert_eq!(
        down.iter().map(|hit| hit.2).collect::<Vec<_>>(),
        [true, true, true, false]
    );
    near(down[3].0, 0.5);
    for pair in down.windows(2) {
        let gap = pair[1].0 - pair[0].0;
        assert!((0.020..=0.035).contains(&gap), "{gap}");
    }
    assert!(
        down.windows(2).all(|pair| pair[0].3 < pair[1].3),
        "{down:?}"
    );
    // The target is as strong as without a rake.
    let plain = hits(&play(&one_bar(vec![beat(4, &[]), beat(4, &[(3, 5)])])));
    assert_eq!(down[3].3, plain[0].3);

    let up = hits(&rest_then_rake(Strum::Up));
    assert_eq!(up.iter().map(|hit| hit.1).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn a_rake_takes_at_most_half_the_beat_before() {
    let events = play(&one_bar(vec![
        beat(64, &[(1, 3)]),
        raked(beat(4, &[(3, 5)]), Strum::Down, 3),
    ]));
    let hits = hits(&events);
    // A 64th lasts 31 ms here: its own note still sounds, then the three hits follow.
    near(hits[0].0, 0.0);
    near(hits[1].0, 0.03125 / 2.0);
    near(hits[4].0, 0.03125);
    assert!(hits.windows(2).all(|pair| pair[0].0 < pair[1].0));
}

#[test]
fn a_rake_with_no_time_before_it_is_left_out() {
    let song = one_bar(vec![
        raked(beat(4, &[(3, 5)]), Strum::Down, 3),
        beat(4, &[]),
    ]);
    assert_eq!(hits(&play(&song)).len(), 1);

    // Play from the target's beat: the target sounds, without a late rake.
    let song = one_bar(vec![
        beat(4, &[(1, 0)]),
        raked(beat(4, &[(3, 5)]), Strum::Down, 3),
    ]);
    let options = ScheduleOptions {
        from: SongPos {
            bar: 0,
            pos: tabslinger_core::Fraction::new(1, 4),
        },
        ..ScheduleOptions::default()
    };
    let hits = hits(&schedule(&song, 0, &options));
    assert_eq!(hits.len(), 1);
    near(hits[0].0, 0.0);
}

#[test]
fn a_slower_speed_keeps_the_hits_and_moves_them_with_the_beat() {
    let song = one_bar(vec![
        beat(4, &[]),
        raked(beat(4, &[(3, 5)]), Strum::Down, 2),
    ]);
    let options = ScheduleOptions {
        speed: Speed::new(0.5).expect("a speed"),
        ..ScheduleOptions::default()
    };
    let hits = hits(&schedule(&song, 0, &options));
    near(hits[2].0, 1.0);
    near(hits[1].0 - hits[0].0, 0.028);
}

fn render(events: &TrackEvents, sound: AmpSound, seconds: f64) -> Vec<f32> {
    let options = GuitarOptions {
        seed: 7,
        ..GuitarOptions::default()
    };
    let mut guitar = Guitar::new(sound, options, RATE);
    guitar.load(events);
    let mut out = vec![[0.0; 2]; (seconds * f64::from(RATE)) as usize];
    guitar.render(&mut out);
    out.iter().map(|frame| frame[0]).collect()
}

fn part(samples: &[f32], from: f64, to: f64) -> &[f32] {
    let at = |seconds: f64| (seconds * f64::from(RATE)) as usize;
    &samples[at(from)..at(to)]
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// How much of `samples` swings at `hertz`.
fn strength_at(samples: &[f32], hertz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (index, &sample) in samples.iter().enumerate() {
        let turn = std::f64::consts::TAU * hertz * index as f64 / f64::from(RATE);
        re += f64::from(sample) * turn.cos();
        im += f64::from(sample) * turn.sin();
    }
    (re * re + im * im).sqrt() / samples.len() as f64
}

/// A4 = 440 Hz at MIDI 69.
fn hertz(midi: f64) -> f64 {
    440.0 * 2.0_f64.powf((midi - 69.0) / 12.0)
}

#[test]
fn the_hits_are_heard_below_the_target_which_keeps_its_pitch_and_level() {
    let plain = play(&one_bar(vec![beat(4, &[]), beat(4, &[(3, 9)])]));
    let song = one_bar(vec![
        beat(4, &[]),
        raked(beat(4, &[(3, 9)]), Strum::Down, 3),
    ]);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        let out = render(&play(&song), sound, 1.0);
        let without = render(&plain, sound, 1.0);
        let hits = peak(part(&out, 0.41, 0.495));
        let target = peak(part(&out, 0.5, 0.7));
        assert!(
            hits > 0.02 * target,
            "{sound:?}: hits {hits}, target {target}"
        );
        assert!(
            hits < 0.8 * target,
            "{sound:?}: hits {hits}, target {target}"
        );
        assert_eq!(peak(part(&out, 0.0, 0.40)), 0.0);
        let level = peak(part(&without, 0.5, 0.7));
        assert!(
            (0.8..1.25).contains(&(target / level)),
            "{sound:?}: {target} {level}"
        );
        // E4 on string 3 fret 9, a clear tone at its own pitch.
        let held = part(&out, 0.6, 0.9);
        let at_pitch = strength_at(held, hertz(64.0));
        assert!(at_pitch > 4.0 * strength_at(held, hertz(65.0)), "{sound:?}");
    }
}

#[test]
fn the_pick_damps_a_string_that_still_rings_and_leaves_the_others() {
    // A second voice holds G2 on string 6 and F#4 on string 1 over the target's beat.
    let ringing = |rake: bool| {
        let target = beat(4, &[(4, 7)]);
        let target = if rake {
            raked(target, Strum::Down, 2)
        } else {
            target
        };
        let mut song = one_bar(vec![beat(2, &[]), target]);
        let held = vec![beat(1, &[(1, 2), (6, 3)])];
        song.tracks[0].bars[0].voices.push(Voice { beats: held });
        render(&play(&song), AmpSound::Clean, 1.4)
    };
    let (raked, plain) = (ringing(true), ringing(false));
    let after = |out: &[f32], midi| strength_at(part(out, 1.1, 1.3), hertz(midi));
    assert!(after(&raked, 43.0) < 0.4 * after(&plain, 43.0));
    assert!(after(&raked, 66.0) > 0.7 * after(&plain, 66.0));
}

#[test]
fn a_rake_makes_no_click_and_the_same_seed_the_same_samples() {
    let song = one_bar(vec![
        beat(4, &[]),
        raked(beat(4, &[(1, 5)]), Strum::Down, 5),
    ]);
    let events = play(&song);
    let out = render(&events, AmpSound::Clean, 1.2);
    assert_eq!(out, render(&events, AmpSound::Clean, 1.2));
    let jump = out.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    let plain = play(&one_bar(vec![beat(4, &[]), beat(4, &[(1, 5)])]));
    let plain = render(&plain, AmpSound::Clean, 1.2);
    let usual = plain.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    let largest = |steps: &mut dyn Iterator<Item = f32>| steps.fold(0.0, f32::max);
    assert!(largest(&mut { jump }) <= 1.2 * largest(&mut { usual }));
}
