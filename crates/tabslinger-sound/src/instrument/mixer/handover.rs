//! A new mix of an edited song takes over from the one that sounds: the strings, amps and room
//! ring on, and only the events change. Never allocates.

use std::mem;

use super::{Channel, MAX_TRACKS, Mixer};

/// For each channel of the new mix, the channel of the old one that plays the same track.
pub type Carried = [Option<usize>; MAX_TRACKS];

impl Mixer {
    /// True when this mix can take over from `old` without a fade: every channel of `old` that
    /// is heard goes on with the same amp and takes. A change of takes moves a take from one
    /// side to both or back, which would click.
    pub fn is_seamless_after(&self, old: &Mixer, carried: &Carried) -> bool {
        old.channels.iter().enumerate().all(|(before, old)| {
            old.gain.is_silent()
                || self.channels.iter().zip(carried).any(|(channel, &from)| {
                    from == Some(before)
                        && channel.sound == old.sound
                        && channel.takes.len() == old.takes.len()
                })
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
            let before = from
                .and_then(|from| old.channels.get_mut(from))
                .filter(|before| before.sound == channel.sound);
            match before {
                Some(before) => channel.take_over(before, frame),
                // It comes in from silence.
                None => channel.gain.set(0.0),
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
    /// Goes on from `old`'s sound. A take that only one of the two has starts or ends.
    fn take_over(&mut self, old: &mut Channel, frame: u64) {
        self.gain.set(old.gain.now());
        for (take, before) in self.takes.iter_mut().zip(&mut old.takes) {
            mem::swap(&mut take.voice, &mut before.voice);
            take.voice.take_events(&mut before.voice, frame);
        }
    }
}
