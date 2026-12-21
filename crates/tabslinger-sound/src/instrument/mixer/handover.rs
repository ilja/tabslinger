//! A new mix of an edited song takes over from the one that sounds: the strings, amps and room
//! ring on, and only the events change. Never allocates.

use std::mem;

use super::{Channel, MAX_TRACKS, Mixer};

/// For each channel of the new mix, the channel of the old one that plays the same track.
pub type Carried = [Option<usize>; MAX_TRACKS];

impl Mixer {
    /// True when every channel of `old` can go on sounding in this mix.
    pub fn carries_all(&self, old: &Mixer, carried: &Carried) -> bool {
        (0..old.channels.len()).all(|before| {
            self.channels
                .iter()
                .zip(carried)
                .any(|(channel, &from)| from == Some(before) && channel.fits(&old.channels[before]))
        })
    }

    /// Takes over the sound of `old`, which was at `old`'s position, and plays this mix's events
    /// from `seconds` on. `old` is left to be dropped.
    pub fn take_over(&mut self, old: &mut Mixer, carried: &Carried, seconds: f64) {
        let frame = self.rate.output_samples(seconds);
        mem::swap(&mut self.room, &mut old.room);
        mem::swap(&mut self.transport, &mut old.transport);
        self.transport.set_frame(frame);
        for (channel, &from) in self.channels.iter_mut().zip(carried) {
            let Some(before) = from.and_then(|from| old.channels.get_mut(from)) else {
                channel.gain.set(0.0);
                continue;
            };
            if channel.fits(before) {
                channel.take_over(before, frame);
            }
        }
        for channel in &mut self.channels {
            for take in &mut channel.takes {
                if take.voice.position() != frame {
                    take.voice.jump(frame);
                }
            }
        }
        self.aim_gains();
    }
}

impl Channel {
    /// The same amp and number of takes, so the sound of one can go on in the other.
    fn fits(&self, other: &Channel) -> bool {
        self.sound == other.sound && self.takes.len() == other.takes.len()
    }

    fn take_over(&mut self, old: &mut Channel, frame: u64) {
        self.gain.set(old.gain.now());
        for (take, before) in self.takes.iter_mut().zip(&mut old.takes) {
            mem::swap(&mut take.voice, &mut before.voice);
            take.voice.take_events(&mut before.voice, frame);
        }
    }
}
