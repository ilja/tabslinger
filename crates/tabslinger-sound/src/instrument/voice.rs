//! The dry guitar: six strings through one pickup and amp, playing its track's events.

use super::amp::{Amp, AmpSound};
use super::decimator::Decimator;
use super::pickup::Pickup;
use super::rate::Rate;
use super::rng::Rng;
use super::string::GuitarString;
use super::timeline::{Cue, Variation, cues, playable};
use super::voicing as v;
use crate::events::{EventKind, STRINGS, TrackEvents};

/// The amp chain keeps running this long after the strings stop, so it settles.
const SETTLE_SECONDS: f64 = 2.0;
const NOISE_SALT: u64 = u64::MAX;
/// Salts of notes played outside the track, far from the track's own note numbers.
const LIVE_SALT: u64 = 1 << 48;

/// Which take of a part this is. A doubled part is played twice, a little differently.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Take {
    #[default]
    Only,
    FirstOfTwo,
    SecondOfTwo,
}

#[derive(Clone, Copy, Debug)]
pub struct GuitarOptions {
    /// The same seed gives the same samples.
    pub seed: u64,
    pub take: Take,
    /// Picks land early or late by up to this many seconds.
    pub timing_spread: f64,
}

impl Default for GuitarOptions {
    fn default() -> Self {
        Self {
            seed: 0,
            take: Take::Only,
            timing_spread: v::TIMING_SPREAD,
        }
    }
}

pub(super) struct Voice {
    rate: Rate,
    options: GuitarOptions,
    strings: [GuitarString; STRINGS],
    pickup: Pickup,
    amp: Amp,
    decimator: Decimator,
    level: f64,
    noise: Rng,
    cues: Vec<Cue>,
    next_cue: usize,
    /// Internal samples played since the start of the track.
    clock: u64,
    /// Internal samples since a string last moved.
    still: u64,
    settle: u64,
    live_notes: u64,
}

impl Voice {
    pub fn new(sound: AmpSound, options: GuitarOptions, rate: Rate) -> Self {
        let (mut pickup, lowpass, feedback, level) = match sound {
            AmpSound::Clean => (
                v::CLEAN_PICKUP,
                v::CLEAN_PICKUP_LOWPASS,
                v::CLEAN_FEEDBACK,
                v::CLEAN_LEVEL,
            ),
            AmpSound::Distorted => (
                v::DISTORTED_PICKUP,
                v::DISTORTED_PICKUP_LOWPASS,
                v::DISTORTED_FEEDBACK,
                v::DISTORTED_LEVEL,
            ),
        };
        if options.take == Take::FirstOfTwo {
            pickup += v::FIRST_TAKE_PICKUP_SHIFT;
        }
        let settle = (SETTLE_SECONDS * rate.internal) as u64;
        Self {
            rate,
            options,
            strings: std::array::from_fn(|i| GuitarString::new(i, pickup, feedback, rate)),
            pickup: Pickup::new(lowpass, rate.internal),
            amp: Amp::new(sound, &rate),
            decimator: Decimator::new(rate.internal),
            level,
            noise: Rng::new(options.seed, NOISE_SALT),
            cues: Vec::new(),
            next_cue: 0,
            clock: 0,
            still: settle,
            settle,
            live_notes: 0,
        }
    }

    /// Takes the events to play. Allocates.
    pub fn load(&mut self, events: &TrackEvents) {
        self.cues = cues(
            events,
            self.options.seed,
            self.options.timing_spread,
            self.rate.internal,
        );
        self.jump(self.clock / self.rate.oversample);
    }

    /// Stops all sound and continues at output sample `frame`. The palm stays as deep as the
    /// track had it there.
    pub fn jump(&mut self, frame: u64) {
        self.clock = frame * self.rate.oversample;
        self.next_cue = self.cues.partition_point(|cue| cue.at < self.clock);
        self.strings.iter_mut().for_each(GuitarString::clear);
        self.pickup.clear();
        self.amp.clear();
        self.decimator.clear();
        self.noise = Rng::new(self.options.seed, NOISE_SALT);
        self.still = self.settle;
        self.live_notes = 0;
        for cue in &self.cues[..self.next_cue] {
            match cue.kind {
                EventKind::Pick(pick) => self.strings[cue.string].set_mute(pick.mute),
                EventKind::Mute { depth } => self.strings[cue.string].set_mute(depth),
                _ => {}
            }
        }
    }

    /// Plays an event now, outside the track.
    pub fn trigger(&mut self, string: usize, kind: EventKind) {
        let Some((string, kind)) = playable(string, kind) else {
            return;
        };
        self.live_notes += 1;
        let variation = Variation::new(self.options.seed, LIVE_SALT + self.live_notes);
        self.strings[string].apply(kind, &variation);
    }

    /// True once the strings and the amp have stopped.
    pub fn is_silent(&self) -> bool {
        self.still >= self.settle
    }

    pub fn render(&mut self, out: &mut [f64]) {
        for sample in out {
            *sample = self.step_internal() * self.level;
            for _ in 1..self.rate.oversample {
                self.step_internal();
            }
        }
    }

    #[inline]
    fn step_internal(&mut self) -> f64 {
        while let Some(cue) = self.cues.get(self.next_cue)
            && cue.at <= self.clock
        {
            self.strings[cue.string].apply(cue.kind, &cue.variation);
            self.next_cue += 1;
        }
        if self.clock.is_multiple_of(v::CONTROL_PERIOD) {
            self.control();
        }
        self.clock += 1;

        let mut heard = 0.0;
        let mut moving = false;
        for string in self.strings.iter_mut().filter(|string| string.awake()) {
            heard += string.step(&mut self.noise);
            moving = true;
        }
        self.still = if moving { 0 } else { self.still + 1 };
        if self.still >= self.settle {
            return 0.0;
        }
        let y = self.pickup.process(heard);
        let y = self.amp.process(y * v::AMP_INPUT);
        self.decimator.process(y)
    }

    fn control(&mut self) {
        self.strings.iter_mut().for_each(GuitarString::control);
        self.pickup.flush();
        self.amp.flush();
        self.decimator.flush();
    }
}
