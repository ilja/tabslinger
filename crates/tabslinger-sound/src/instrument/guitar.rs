//! One guitar in its room, playing one track.

use super::amp::AmpSound;
use super::limiter::limited;
use super::rate::Rate;
use super::room::Room;
use super::transport::Transport;
use super::voice::{GuitarOptions, Voice};
use super::voicing as v;
use crate::events::{EventKind, TrackEvents};

/// Samples rendered at a time.
pub(super) const BLOCK: usize = 256;

pub struct Guitar {
    voice: Box<Voice>,
    room: Room,
    transport: Transport,
    rate: Rate,
}

impl Guitar {
    /// Allocates everything [`Guitar::render`] needs. Sample rates from 22.05 to 192 kHz.
    pub fn new(sound: AmpSound, options: GuitarOptions, sample_rate: u32) -> Self {
        let rate = Rate::new(sample_rate);
        Self {
            voice: Box::new(Voice::new(sound, options, rate)),
            room: Room::new(&rate),
            transport: Transport::new(&rate),
            rate,
        }
    }

    /// Changes the sound of a guitar that plays no track.
    pub fn set_sound(&mut self, sound: AmpSound) {
        self.voice.set_written(sound);
    }

    /// Plays in `sound` whatever is written, or as written with None.
    pub fn listen(&mut self, sound: Option<AmpSound>) {
        self.voice.listen(sound);
    }

    /// Takes the events to play; their times count from the start of the track. Allocates.
    pub fn load(&mut self, events: &TrackEvents) {
        self.voice.load(events);
    }

    /// Plays an event at the next sample, outside the loaded events.
    pub fn play(&mut self, string: usize, kind: EventKind) {
        self.voice.trigger(string, kind);
    }

    /// Continues at `seconds` after a short fade.
    pub fn seek(&mut self, seconds: f64) {
        let frame = self.rate.output_samples(seconds);
        if let Some(frame) = self.transport.seek(frame) {
            self.voice.jump(frame);
            self.room.clear();
        }
    }

    pub fn reset(&mut self) {
        self.seek(0.0);
    }

    /// Writes the next samples. Never allocates, locks or panics.
    pub fn render(&mut self, mut out: &mut [[f32; 2]]) {
        let mut dry = [0.0; BLOCK];
        let mut sends = [0.0; BLOCK];
        while !out.is_empty() {
            let span = self.transport.span(out.len().min(BLOCK));
            if let Some(frame) = span.jump {
                self.voice.jump(frame);
                self.room.clear();
            }
            let (now, later) = out.split_at_mut(span.len);
            let dry = &mut dry[..span.len];
            let sends = &mut sends[..span.len];
            self.voice.render_with_room(dry, sends);
            for (frame, (&y, &send)) in now.iter_mut().zip(dry.iter().zip(sends.iter())) {
                let [left, right] = self.room.process(y);
                let gain = self.transport.advance();
                *frame = [
                    limited((y + send * left) * gain),
                    limited((y + send * right) * gain),
                ];
            }
            out = later;
        }
    }
}

pub(super) fn room_send(sound: AmpSound) -> f64 {
    match sound {
        AmpSound::Clean => v::CLEAN_ROOM,
        AmpSound::Distorted => v::DISTORTED_ROOM,
    }
}
