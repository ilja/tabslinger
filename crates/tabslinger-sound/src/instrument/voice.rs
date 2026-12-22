//! The dry guitar: six strings through one pickup and amp, playing its track's events.

use super::amp::{Amp, AmpSound};
use super::decimator::Decimator;
use super::delay::CHUNK;
use super::pickup::Pickup;
use super::rate::Rate;
use super::rng::Rng;
use super::string::{Excitation, GuitarString};
use super::timeline::{Cue, Variation, cues, playable};
use super::voicing as v;
use crate::events::{EventKind, Harmonic, STRINGS, TrackEvents};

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
    /// The internal sample play last jumped to. Cues written before it are not played.
    from: u64,
    /// Internal samples played since the start of the track.
    clock: u64,
    /// Internal samples since a string last moved.
    still: u64,
    settle: u64,
    live_notes: u64,
    /// The first cue not played, while time passes without rendering.
    skipped_from: Option<usize>,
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
            from: 0,
            clock: 0,
            still: settle,
            settle,
            live_notes: 0,
            skipped_from: None,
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
        // An output frame is rounded from its time, so a place written there may lie just
        // before the clock. A pick written there may also come early by the timing spread.
        self.from = self.clock.saturating_sub(self.rate.oversample - 1);
        let early = (self.options.timing_spread * self.rate.internal).ceil() as u64;
        let first = self.from.saturating_sub(early);
        self.next_cue = self.cues.partition_point(|cue| cue.at < first);
        self.strings.iter_mut().for_each(GuitarString::clear);
        self.pickup.clear();
        self.amp.clear();
        self.decimator.clear();
        self.noise = Rng::new(self.options.seed, NOISE_SALT);
        self.still = self.settle;
        self.live_notes = 0;
        self.skipped_from = None;
        self.press_palm();
    }

    /// Lays the palm as deep as the track has it before the next cue.
    fn press_palm(&mut self) {
        if let Some(last) = self.cues[..self.next_cue].last() {
            for (string, &mute) in self.strings.iter_mut().zip(&last.mutes) {
                string.set_mute(mute);
            }
        }
    }

    /// Lets `samples` of output pass without rendering them, at no cost. The cues passed are
    /// not played.
    pub fn skip(&mut self, samples: usize) {
        self.skipped_from.get_or_insert(self.next_cue);
        self.clock += samples as u64 * self.rate.oversample;
        self.still = self.settle;
    }

    /// After a skip, a string still rings when the track left it alone meanwhile. The others
    /// and the amp start from silence.
    fn resume(&mut self) {
        let Some(from) = self.skipped_from.take() else {
            return;
        };
        self.next_cue = self.cues.partition_point(|cue| cue.at < self.clock);
        if let Some(last) = self.cues[..self.next_cue].last() {
            for (string, &played) in self.strings.iter_mut().zip(&last.played) {
                if played > from {
                    string.clear();
                }
            }
        }
        self.pickup.clear();
        self.amp.clear();
        self.decimator.clear();
        self.press_palm();
    }

    /// Keeps the sounding strings and amp, and plays the events of `fresh` from output sample
    /// `frame` on, as the take `fresh` is; `fresh` gets the old events. A string whose note the
    /// new events do not hold there stops. Never allocates.
    pub fn take_events(&mut self, fresh: &mut Voice, frame: u64) {
        let clock = frame * self.rate.oversample;
        let next = fresh.cues.partition_point(|cue| cue.at < clock);
        match self.skipped_from {
            Some(from) => {
                self.silence_changed(&fresh.cues[..next], from);
                self.skipped_from = Some(next);
            }
            None => self.release_changed(&fresh.cues[..next]),
        }
        std::mem::swap(&mut self.cues, &mut fresh.cues);
        self.next_cue = next;
        self.from = 0;
        self.clock = clock;
        self.options = fresh.options;
        for (string, fresh) in self.strings.iter_mut().zip(&fresh.strings) {
            string.move_pickup_at_next_pick(fresh.pickup_to_be());
        }
    }

    /// Lets go of the strings whose note is not in `new`, which leads up to now.
    fn release_changed(&mut self, new: &[Cue]) {
        for (index, string) in self.strings.iter_mut().enumerate() {
            let held = held_note(&self.cues[..self.next_cue], index);
            if held.is_some() && held != held_note(new, index) {
                string.apply(EventKind::Release, &Variation::default());
            }
        }
    }

    /// While skipped the strings stand as they were before cue `from`. Those the track has
    /// played since, or holds another note in `new`, are no longer right; nothing hears them
    /// stop.
    fn silence_changed(&mut self, new: &[Cue], from: usize) {
        let passed = self.cues.partition_point(|cue| cue.at < self.clock);
        for (index, string) in self.strings.iter_mut().enumerate() {
            let played = self.cues[..passed]
                .last()
                .is_some_and(|last| last.played[index] > from);
            if played || held_note(&self.cues[..from], index) != held_note(new, index) {
                string.clear();
            }
        }
    }

    /// Plays an event now, outside the track.
    pub fn trigger(&mut self, string: usize, kind: EventKind) {
        let Some((string, mut kind)) = playable(string, kind) else {
            return;
        };
        // Feedback sings until it is let go, which a note played on its own may never be.
        if let EventKind::Pick(pick) = &mut kind {
            pick.harmonic = pick.harmonic.filter(|&h| h != Harmonic::Feedback);
        }
        self.resume();
        self.live_notes += 1;
        let variation = Variation::new(self.options.seed, LIVE_SALT + self.live_notes);
        self.strings[string].apply(kind, &variation);
    }

    /// The next output sample, counted from the start of the track.
    pub fn position(&self) -> u64 {
        self.clock / self.rate.oversample
    }

    /// True once the strings and the amp have stopped.
    pub fn is_silent(&self) -> bool {
        self.still >= self.settle
    }

    pub fn render(&mut self, out: &mut [f64]) {
        self.resume();
        let oversample = self.rate.oversample as usize;
        let mut left = out.len() * oversample;
        let mut out = out.iter_mut();
        while left > 0 {
            let len = self.begin_chunk(left);
            let mut internal = [0.0; CHUNK];
            let internal = &mut internal[..len];
            self.play_chunk(internal);
            let first = self.clock - len as u64;
            for (clock, &y) in (first..).zip(internal.iter()) {
                if clock.is_multiple_of(self.rate.oversample)
                    && let Some(sample) = out.next()
                {
                    *sample = y * self.level;
                }
            }
            left -= len;
        }
    }

    /// Plays the cues due now and returns how many samples, at most `most`, run until the
    /// next cue or control period.
    fn begin_chunk(&mut self, most: usize) -> usize {
        while let Some(cue) = self.cues.get(self.next_cue)
            && cue.at <= self.clock
        {
            if cue.written >= self.from {
                self.strings[cue.string].apply(cue.kind, &cue.variation);
            }
            self.next_cue += 1;
        }
        if self.clock.is_multiple_of(v::CONTROL_PERIOD) {
            self.control();
        }
        let period = v::CONTROL_PERIOD - self.clock % v::CONTROL_PERIOD;
        let cue = self.cues.get(self.next_cue);
        let until = cue.map_or(period, |cue| period.min(cue.at - self.clock));
        most.min(until as usize)
    }

    #[inline]
    fn play_chunk(&mut self, out: &mut [f64]) {
        let len = out.len();
        self.clock += len as u64;
        let awake = self.strings.each_ref().map(GuitarString::awake);
        if awake.contains(&true) {
            self.still = 0;
        } else {
            // The amp settles on silence for a while, then it rests too.
            let settling = self.settle.saturating_sub(self.still + 1).min(len as u64);
            self.still += len as u64;
            self.amplify(&mut out[..settling as usize]);
            return;
        }

        let mut excitations = [Excitation::SILENT; STRINGS];
        let excited: [bool; STRINGS] =
            std::array::from_fn(|i| awake[i] && self.strings[i].excited(len));
        for sample in 0..len {
            for (i, string) in self.strings.iter_mut().enumerate() {
                if excited[i] {
                    string.excite(sample, &mut self.noise, &mut excitations[i]);
                }
            }
        }
        for (i, string) in self.strings.iter_mut().enumerate() {
            if awake[i] {
                string.sound(&excitations[i], out);
            }
        }
        self.amplify(out);
    }

    /// Puts what the pickup hears through the amp, in place.
    #[inline]
    fn amplify(&mut self, samples: &mut [f64]) {
        self.pickup.process(samples);
        samples.iter_mut().for_each(|y| *y *= v::AMP_INPUT);
        self.amp.process(samples);
        self.decimator.process(samples);
    }

    fn control(&mut self) {
        self.strings.iter_mut().for_each(GuitarString::control);
        self.pickup.flush();
        self.amp.flush();
        self.decimator.flush();
    }
}

/// The note a string holds after `cues`: its pick and the pitch the hand has moved it to.
fn held_note(cues: &[Cue], string: usize) -> Option<(f64, Option<Harmonic>, bool)> {
    // Back from the last cue that played the string, not through the whole song.
    let played = cues.last()?.played[string];
    let mut moved = None;
    for cue in cues[..played].iter().rev() {
        if cue.string != string {
            continue;
        }
        match cue.kind {
            EventKind::Pick(pick) => {
                return Some((moved.unwrap_or(pick.pitch), pick.harmonic, pick.dead));
            }
            EventKind::Hammer { pitch, .. } | EventKind::Slide { pitch, .. } => {
                moved = moved.or(Some(pitch));
            }
            EventKind::Release => return None,
            EventKind::Bend { .. } | EventKind::Mute { .. } => {}
        }
    }
    None
}
