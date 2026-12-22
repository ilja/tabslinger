//! Which sound a voice plays: what its track has written there, or what the user listens in.

use super::{Take, Voice};
use crate::instrument::amp::AmpSound;
use crate::instrument::rig::setup;
use crate::instrument::voicing as v;

impl Voice {
    /// Plays in `sound` whatever is written, or as written with None. A voice that is heard
    /// changes over without a click.
    pub fn listen(&mut self, sound: Option<AmpSound>) {
        self.listening = sound;
    }

    /// The sound of a voice without marks, such as the one for typed notes.
    pub fn set_written(&mut self, sound: AmpSound) {
        self.written = sound;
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

    /// Takes on `sound`: at once while nothing is heard, else by crossing over.
    pub(super) fn follow_sound(&mut self, sound: AmpSound) {
        if sound == self.rig.sound() {
            return;
        }
        if self.still >= self.settle {
            self.rig.set(sound);
        } else {
            self.rig.turn_to(sound);
        }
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
