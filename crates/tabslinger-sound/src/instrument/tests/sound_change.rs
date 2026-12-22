//! A track that changes its amp: the render against plain clean and plain distorted ones, the
//! join while strings ring, and the listening switch.

use super::measure::{at, decibels, largest_step, pick, track, window};
use crate::events::{Event, EventKind, Harmonic, SoundChange, TrackEvents};
use crate::instrument::amp::AmpSound::{self, Clean, Distorted};
use crate::instrument::mixer::{MixTrack, Mixer};
use crate::instrument::rate::Rate;
use crate::instrument::voice::{GuitarOptions, Voice};

const RATE: u32 = 44_100;
/// Where the plain renders and the changing one must be the same before a change.
const LEAD: f64 = 0.05;

struct Take {
    base: AmpSound,
    changes: Vec<(f64, AmpSound)>,
    events: Vec<Event>,
    rate: u32,
    seed: u64,
}

impl Take {
    fn new(base: AmpSound, changes: &[(f64, AmpSound)], events: &[Event]) -> Self {
        Self {
            base,
            changes: changes.to_vec(),
            events: events.to_vec(),
            rate: RATE,
            seed: 3,
        }
    }

    fn track(&self) -> TrackEvents {
        TrackEvents {
            sounds: self
                .changes
                .iter()
                .map(|&(at, sound)| SoundChange { at, sound })
                .collect(),
            ..track(self.events.clone())
        }
    }

    fn voice(&self) -> Voice {
        let options = GuitarOptions {
            seed: self.seed,
            ..GuitarOptions::default()
        };
        let mut voice = Voice::new(self.base, options, Rate::new(self.rate));
        voice.load(&self.track());
        voice
    }

    fn dry(&self, seconds: f64, block: usize) -> Vec<f64> {
        let mut voice = self.voice();
        let mut out = vec![0.0; (seconds * f64::from(self.rate)) as usize];
        out.chunks_mut(block).for_each(|chunk| voice.render(chunk));
        out
    }
}

/// The same events heard all in `sound`, at the same rate and seed.
fn plain(take: &Take, sound: AmpSound) -> Take {
    Take {
        base: sound,
        changes: Vec::new(),
        events: take.events.clone(),
        ..*take
    }
}

/// An open chord that rings.
fn chord(at_time: f64) -> Vec<Event> {
    [40.0, 47.0, 52.0, 56.0]
        .into_iter()
        .enumerate()
        .map(|(i, pitch)| at(at_time, 5 - i, EventKind::Pick(pick(pitch))))
        .collect()
}

fn difference(a: &[f64], b: &[f64]) -> f64 {
    let apart: Vec<f64> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    decibels(&apart) - decibels(b)
}

/// No sample jumps further around `change` than in either plain sound there, and the level
/// never falls much under the quieter of the two.
fn joins_cleanly(take: &Take, out: &[f64], change: f64, seconds: f64) {
    let plains = [Clean, Distorted].map(|sound| plain(take, sound).dry(seconds, 512));
    let around = |x: &[f64]| largest_step(window(x, take.rate, change - 0.06, change + 0.03));
    let allowed = around(&plains[0]).max(around(&plains[1])) * 1.2;
    assert!(around(out) <= allowed, "{} > {allowed}", around(out));
    for tenth in 0..12 {
        let from = change - 0.045 + 0.005 * f64::from(tenth);
        let level = |x: &[f64]| decibels(window(x, take.rate, from, from + 0.01));
        let quieter = level(&plains[0]).min(level(&plains[1]));
        assert!(
            level(out) > quieter - 6.0,
            "a gap at {from}: {}",
            level(out)
        );
    }
}

#[test]
fn before_a_change_it_is_the_old_sound_and_after_it_the_new_one() {
    let mut events = chord(0.0);
    events.extend(chord(1.0));
    events.extend(chord(2.0));
    let take = Take::new(Clean, &[(1.0, Distorted), (2.0, Clean)], &events);
    let out = take.dry(3.0, 512);
    let (clean, distorted) = (plain(&take, Clean), plain(&take, Distorted));
    let (clean, distorted) = (clean.dry(3.0, 512), distorted.dry(3.0, 512));

    let until = |x: &[f64]| window(x, RATE, 0.0, 1.0 - LEAD).to_vec();
    assert_eq!(until(&out), until(&clean));
    let middle = |x: &[f64]| window(x, RATE, 1.3, 1.9).to_vec();
    let apart = difference(&middle(&out), &middle(&distorted));
    assert!(apart < -35.0, "{apart} dB from plain distorted");
    let end = |x: &[f64]| window(x, RATE, 2.6, 3.0).to_vec();
    let apart = difference(&end(&out), &end(&clean));
    assert!(apart < -35.0, "{apart} dB from plain clean");
}

#[test]
fn ringing_strings_go_through_a_change_without_a_click_or_a_gap() {
    for rate in [44_100, 48_000, 96_000] {
        for (from, to) in [(Clean, Distorted), (Distorted, Clean)] {
            let take = Take {
                rate,
                ..Take::new(from, &[(0.7, to)], &chord(0.0))
            };
            let out = take.dry(1.0, 512);
            joins_cleanly(&take, &out, 0.7, 1.0);
            for block in [1, 63, 4096] {
                assert!(take.dry(1.0, block) == out, "blocks of {block} at {rate}");
            }
        }
    }
}

#[test]
fn a_change_during_a_bend_and_under_feedback_does_not_click() {
    let mut singing = pick(57.0);
    singing.harmonic = Some(Harmonic::Feedback);
    let bend = EventKind::Bend {
        semitones: 2.0,
        over: 0.6,
    };
    let events = [
        at(0.0, 2, EventKind::Pick(pick(55.0))),
        at(0.4, 2, bend),
        at(0.0, 0, EventKind::Pick(singing)),
    ];
    for (from, to) in [(Clean, Distorted), (Distorted, Clean)] {
        let take = Take::new(from, &[(0.7, to)], &events);
        joins_cleanly(&take, &take.dry(1.2, 512), 0.7, 1.2);
    }
}

#[test]
fn a_pick_that_comes_early_is_already_in_the_new_sound() {
    for seed in 0..24 {
        let attack = [at(1.0, 0, EventKind::Pick(pick(64.0)))];
        let take = Take {
            seed,
            ..Take::new(Clean, &[(1.0, Distorted)], &attack)
        };
        let silent = plain(&take, Distorted).dry(1.1, 512);
        assert!(take.dry(1.1, 512) == silent, "seed {seed}");

        // With a string still ringing, the amp has crossed over before the pick lands.
        let mut ringing = chord(0.0);
        ringing.extend(attack);
        let take = Take {
            events: ringing,
            ..take
        };
        let long_before = Take {
            changes: vec![(0.5, Distorted)],
            events: take.events.clone(),
            ..take
        };
        let around = |x: &[f64]| window(x, RATE, 0.997, 1.05).to_vec();
        let out = around(&take.dry(1.1, 512));
        let apart = difference(&out, &around(&long_before.dry(1.1, 512)));
        assert!(apart < -30.0, "seed {seed}: {apart} dB");
    }
}

#[test]
fn a_jump_takes_the_sound_of_the_place_it_lands_on() {
    let mut events = chord(0.0);
    events.extend(chord(1.0));
    let take = Take::new(Clean, &[(1.0, Distorted)], &events);
    let distorted = plain(&take, Distorted);
    for seconds in [1.0, 0.0] {
        let expected = if seconds == 0.0 {
            plain(&take, Clean)
        } else {
            plain(&take, Distorted)
        };
        let land = |take: &Take| {
            let mut voice = take.voice();
            voice.render(&mut vec![0.0; 1000]);
            voice.jump((seconds * f64::from(RATE)) as u64);
            let mut out = vec![0.0; 4000];
            voice.render(&mut out);
            out
        };
        assert!(land(&take) == land(&expected), "jump to {seconds}");
    }
    assert!(distorted.dry(0.1, 512) != take.dry(0.1, 512));
}

#[test]
fn a_change_written_while_a_chord_rings_comes_in_without_a_click() {
    let written = Take::new(Clean, &[], &chord(0.0));
    let edited = Take::new(Clean, &[(0.2, Distorted)], &chord(0.0));
    let mut voice = written.voice();
    let mut out = vec![0.0; (1.0 * f64::from(RATE)) as usize];
    let edit_at = RATE as usize / 2;
    let (before, after) = out.split_at_mut(edit_at);
    voice.render(before);
    voice.take_events(&mut edited.voice(), edit_at as u64);
    voice.render(after);

    // The edit is heard from where the song stands.
    joins_cleanly(&Take::new(Clean, &[], &chord(0.0)), &out, 0.53, 1.0);
    // The chord was picked in the clean sound, so its pickup stays where it was.
    let apart = difference(
        window(&out, RATE, 0.8, 1.0),
        window(&edited.dry(1.0, 512), RATE, 0.8, 1.0),
    );
    assert!(apart < -30.0, "{apart}");
}

fn mix(take: &Take, double_take: bool) -> Vec<[f32; 2]> {
    let events = take.track();
    let tracks = [MixTrack {
        events: &events,
        sound: take.base,
        double_take,
        volume: 80,
        mute: false,
        solo: false,
    }];
    let mut mixer = Mixer::new(&tracks, take.seed, take.rate);
    let mut out = vec![[0.0; 2]; (1.2 * f64::from(take.rate)) as usize];
    out.chunks_mut(256).for_each(|chunk| mixer.render(chunk));
    out
}

#[test]
fn single_and_double_takes_change_in_the_mix_without_a_click() {
    for double_take in [false, true] {
        for (from, to) in [(Clean, Distorted), (Distorted, Clean)] {
            let take = Take::new(from, &[(0.7, to)], &chord(0.0));
            let out = mix(&take, double_take);
            assert!(out == mix(&take, double_take), "the same seed");
            let side = |out: &[[f32; 2]], side: usize| -> Vec<f64> {
                out.iter().map(|frame| f64::from(frame[side])).collect()
            };
            let plains = [Clean, Distorted].map(|s| mix(&plain(&take, s), double_take));
            for channel in [0, 1] {
                let around =
                    |out: &[[f32; 2]]| largest_step(window(&side(out, channel), RATE, 0.64, 0.73));
                let allowed = around(&plains[0]).max(around(&plains[1])) * 1.2;
                assert!(around(&out) <= allowed, "{} > {allowed}", around(&out));
            }
            let start = |out: &[[f32; 2]]| out[..(0.65 * f64::from(RATE)) as usize].to_vec();
            let old = if from == Clean { 0 } else { 1 };
            assert!(start(&out) == start(&plains[old]), "before the change");
        }
    }
}

#[test]
fn listening_in_one_sound_plays_what_a_track_of_that_sound_would() {
    let mut events = chord(0.0);
    events.extend(chord(0.5));
    let take = Take::new(Clean, &[(0.5, Distorted)], &events);
    for sound in [Clean, Distorted] {
        let mut voice = take.voice();
        voice.listen(Some(sound));
        voice.jump(0);
        let mut out = vec![0.0; RATE as usize];
        voice.render(&mut out);
        assert!(out == plain(&take, sound).dry(1.0, 512), "{sound:?}");
    }
}

#[test]
fn switching_the_listening_sound_while_a_chord_rings_does_not_click() {
    let take = Take::new(Clean, &[], &chord(0.0));
    let mut voice = take.voice();
    let mut out = vec![0.0; RATE as usize];
    let (before, after) = out.split_at_mut((0.67 * f64::from(RATE)) as usize);
    voice.render(before);
    voice.listen(Some(Distorted));
    voice.render(after);

    joins_cleanly(&take, &out, 0.7, 1.0);
    assert!(
        difference(
            window(&out, RATE, 0.9, 1.0),
            window(&take.dry(1.0, 512), RATE, 0.9, 1.0)
        ) > -10.0
    );
}
