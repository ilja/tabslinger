//! Which sound a voice plays: what its track has written there, or what the user listens in.

use super::{Take, Voice};
use crate::events::EventKind;
use crate::instrument::amp::AmpSound;
use crate::instrument::rig::setup;
use crate::instrument::string::GuitarString;
use crate::instrument::voicing as v;

impl Voice {
    /// Plays in `sound` whatever is written, or as written with None. A voice that is heard
    /// changes over without a click.
    pub fn listen(&mut self, sound: Option<AmpSound>) {
        self.listening = sound;
    }

    /// The sound to play at internal sample `clock`.
    pub(super) fn sound_at(&self, clock: u64) -> AmpSound {
        self.listening.unwrap_or_else(|| {
            let before = self.turns.partition_point(|turn| turn.0 <= clock);
            before
                .checked_sub(1)
                .map_or(self.written, |last| self.turns[last].1)
        })
    }

    /// How long before its written time a change starts, so that it is over when the earliest
    /// pick there lands.
    pub(super) fn lead(&self) -> u64 {
        let seconds = v::SOUND_WARM + v::SOUND_FADE + self.options.timing_spread;
        (seconds * self.rate.internal).ceil() as u64
    }

    /// A note still to be struck by `ahead` is written where another sound than `sound` holds,
    /// as after a jump to just before a mark. The amp waits for it, then crosses over.
    pub(super) fn note_due_in_another_sound(&self, sound: AmpSound, ahead: u64) -> bool {
        self.cues[self.next_cue..]
            .iter()
            .take_while(|cue| cue.at <= ahead)
            .any(|cue| {
                matches!(cue.kind, EventKind::Pick(_) | EventKind::Scrape { .. })
                    && cue.written >= self.from
                    && self.sound_at(cue.written) != sound
            })
    }

    /// Takes on `sound`: at once while nothing is heard, else by crossing over.
    pub(super) fn follow_sound(&mut self, sound: AmpSound) {
        if sound == self.rig.sound() {
            return;
        }
        // A note struck since a jump is heard before `still` says so.
        if self.still >= self.settle && !self.strings.iter().any(GuitarString::awake) {
            self.set_amp(sound);
        } else {
            self.rig.turn_to(sound);
            self.set_feedback(sound);
        }
    }

    /// Takes on `sound` at once, which clicks if the amp is sounding.
    pub(super) fn set_amp(&mut self, sound: AmpSound) {
        self.rig.set(sound);
        self.set_feedback(sound);
    }

    fn set_feedback(&mut self, sound: AmpSound) {
        let feedback = setup(sound).feedback;
        self.strings
            .iter_mut()
            .for_each(|string| string.set_feedback(feedback));
    }

    /// The pickup stands where the sound of the pick written at `clock` has it.
    pub(super) fn place_pickup(&mut self, string: usize, clock: u64) {
        let pickup = setup(self.sound_at(clock)).pickup + take_shift(self.options.take);
        self.strings[string].move_pickup_at_next_pick(pickup);
    }
}

/// The first take of a doubled part has its pickup nearer the bridge.
pub(super) fn take_shift(take: Take) -> f64 {
    if take == Take::FirstOfTwo {
        v::FIRST_TAKE_PICKUP_SHIFT
    } else {
        0.0
    }
}
