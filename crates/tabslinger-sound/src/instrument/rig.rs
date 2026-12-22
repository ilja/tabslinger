//! Everything between the strings and the output that is clean or distorted, once for each
//! sound, and the change from one to the other while the strings ring on. The amp that comes in
//! first runs unheard until its filters and followers have settled, then the two cross over.
//! Both are built at once, so a change never allocates.

use super::amp::{Amp, AmpSound};
use super::decimator::Decimator;
use super::delay::CHUNK;
use super::guitar::room_send;
use super::pickup::Pickup;
use super::rate::Rate;
use super::voicing as v;

/// What differs between the two sounds before and inside the amp.
#[derive(Clone, Copy)]
pub(super) struct Setup {
    /// Where the pickup sits, as a share of the string.
    pub pickup: f64,
    pub feedback: f64,
}

pub(super) fn setup(sound: AmpSound) -> Setup {
    match sound {
        AmpSound::Clean => Setup {
            pickup: v::CLEAN_PICKUP,
            feedback: v::CLEAN_FEEDBACK,
        },
        AmpSound::Distorted => Setup {
            pickup: v::DISTORTED_PICKUP,
            feedback: v::DISTORTED_FEEDBACK,
        },
    }
}

struct Chain {
    pickup: Pickup,
    amp: Amp,
    decimator: Decimator,
    level: f64,
    room: f64,
}

impl Chain {
    fn new(sound: AmpSound, rate: &Rate) -> Self {
        let (lowpass, level) = match sound {
            AmpSound::Clean => (v::CLEAN_PICKUP_LOWPASS, v::CLEAN_LEVEL),
            AmpSound::Distorted => (v::DISTORTED_PICKUP_LOWPASS, v::DISTORTED_LEVEL),
        };
        Self {
            pickup: Pickup::new(lowpass, rate.internal),
            amp: Amp::new(sound, rate),
            decimator: Decimator::new(rate.internal),
            level,
            room: room_send(sound),
        }
    }

    #[inline]
    fn process(&mut self, samples: &mut [f64]) {
        self.pickup.process(samples);
        samples.iter_mut().for_each(|y| *y *= v::AMP_INPUT);
        self.amp.process(samples);
        self.decimator.process(samples);
        samples.iter_mut().for_each(|y| *y *= self.level);
    }

    fn flush(&mut self) {
        self.pickup.flush();
        self.amp.flush();
        self.decimator.flush();
    }

    fn clear(&mut self) {
        self.pickup.clear();
        self.amp.clear();
        self.decimator.clear();
    }
}

fn other(sound: AmpSound) -> AmpSound {
    match sound {
        AmpSound::Clean => AmpSound::Distorted,
        AmpSound::Distorted => AmpSound::Clean,
    }
}

pub(super) struct Rig {
    /// Clean, then distorted.
    chains: [Chain; 2],
    heard: AmpSound,
    /// Internal samples into the change to the other sound.
    turning: Option<u64>,
    warm: u64,
    fade: u64,
}

impl Rig {
    pub fn new(sound: AmpSound, rate: &Rate) -> Self {
        let samples = |seconds: f64| (seconds * rate.internal) as u64;
        Self {
            chains: [AmpSound::Clean, AmpSound::Distorted].map(|sound| Chain::new(sound, rate)),
            heard: sound,
            turning: None,
            warm: samples(v::SOUND_WARM),
            fade: samples(v::SOUND_FADE).max(1),
        }
    }

    /// The sound it plays, or is changing to.
    pub fn sound(&self) -> AmpSound {
        match self.turning {
            Some(_) => other(self.heard),
            None => self.heard,
        }
    }

    /// Changes to `sound` at once, for a rig that is not heard.
    pub fn set(&mut self, sound: AmpSound) {
        self.turning = None;
        if sound != self.heard {
            self.heard = sound;
            self.chains[sound as usize].clear();
        }
    }

    /// Changes to `sound` without a click.
    pub fn turn_to(&mut self, sound: AmpSound) {
        if sound == self.sound() {
            return;
        }
        match self.turning {
            None => {
                self.chains[sound as usize].clear();
                self.turning = Some(0);
            }
            // Not heard yet.
            Some(done) if done <= self.warm => self.turning = None,
            // Back from where the two stand.
            Some(done) => {
                self.heard = other(self.heard);
                self.turning = Some(2 * self.warm + self.fade - done);
            }
        }
    }

    /// Amplifies at most [`CHUNK`] samples in place, and writes how much of each goes into the
    /// room.
    #[inline]
    pub fn process(&mut self, samples: &mut [f64], room: &mut [f64]) {
        let [clean, distorted] = &mut self.chains;
        let (from, to) = match self.heard {
            AmpSound::Clean => (clean, distorted),
            AmpSound::Distorted => (distorted, clean),
        };
        let Some(done) = self.turning else {
            from.process(samples);
            room[..samples.len()].fill(from.room);
            return;
        };
        let mut incoming = [0.0; CHUNK];
        let incoming = &mut incoming[..samples.len()];
        incoming.copy_from_slice(samples);
        from.process(samples);
        to.process(incoming);
        for (i, ((y, &new), room)) in samples.iter_mut().zip(&*incoming).zip(room).enumerate() {
            let into = (done + i as u64).saturating_sub(self.warm);
            let share = (into as f64 / self.fade as f64).min(1.0);
            *y += (new - *y) * share;
            *room = from.room + (to.room - from.room) * share;
        }
        let done = done + samples.len() as u64;
        if done >= self.warm + self.fade {
            self.heard = other(self.heard);
            self.turning = None;
        } else {
            self.turning = Some(done);
        }
    }

    pub fn flush(&mut self) {
        self.chains.iter_mut().for_each(Chain::flush);
    }

    pub fn clear(&mut self) {
        self.turning = None;
        self.chains.iter_mut().for_each(Chain::clear);
    }
}
