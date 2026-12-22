//! The guitar that sounds typed notes, apart from the song.

use crate::{AmpSound, EventKind, Guitar, Pick, STRINGS};

/// How long a typed note is held, and how long it may ring after.
const HELD_SECONDS: f64 = 0.45;
const RING_SECONDS: f64 = 1.5;

pub(super) struct Preview {
    guitar: Option<Box<Guitar>>,
    listening: Option<AmpSound>,
    /// Samples a note is held for, and then rings.
    hold: u64,
    ring: u64,
    /// Samples left until the note is let go, and until the guitar is silent.
    held: u64,
    ringing: u64,
}

impl Preview {
    pub fn new(sample_rate: f64) -> Self {
        let samples = |seconds: f64| (seconds * sample_rate).round() as u64;
        Self {
            guitar: None,
            listening: None,
            hold: samples(HELD_SECONDS),
            ring: samples(RING_SECONDS),
            held: 0,
            ringing: 0,
        }
    }

    pub fn is_silent(&self) -> bool {
        self.ringing == 0
    }

    pub fn listen(&mut self, sound: Option<AmpSound>) {
        self.listening = sound;
        if let Some(guitar) = &mut self.guitar {
            guitar.listen(sound);
        }
    }

    /// Sounds one note in `written`, on `guitar` if one comes with it. Returns the guitar it replaced.
    pub fn sound(
        &mut self,
        guitar: Option<Box<Guitar>>,
        written: AmpSound,
        string: usize,
        pick: Pick,
    ) -> Option<Box<Guitar>> {
        let replaced = guitar.and_then(|guitar| self.guitar.replace(guitar));
        if let Some(guitar) = &mut self.guitar {
            guitar.set_sound(written);
            guitar.listen(self.listening);
            for other in 0..STRINGS {
                guitar.play(other, EventKind::Release);
            }
            guitar.play(string, EventKind::Pick(pick));
            self.held = self.hold;
            self.ringing = self.hold + self.ring;
        }
        replaced
    }

    /// Adds the note to `out`, at most one engine block.
    pub fn add(&mut self, out: &mut [[f32; 2]]) {
        if self.ringing == 0 {
            return;
        }
        let Some(guitar) = &mut self.guitar else {
            return;
        };
        let mut note = [[0.0; 2]; super::engine::BLOCK];
        let note = &mut note[..out.len()];
        guitar.render(note);
        for (frame, note) in out.iter_mut().zip(note.iter()) {
            *frame = [frame[0] + note[0], frame[1] + note[1]];
        }
        let len = out.len() as u64;
        if self.held > 0 && self.held <= len {
            for string in 0..STRINGS {
                guitar.play(string, EventKind::Release);
            }
        }
        self.held = self.held.saturating_sub(len);
        self.ringing = self.ringing.saturating_sub(len);
    }
}
