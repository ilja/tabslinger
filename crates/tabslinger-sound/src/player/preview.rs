//! The guitars that sound typed notes, apart from the song.

use crate::{AmpSound, EventKind, Guitar, GuitarOptions, Pick, STRINGS};

/// How long a typed note is held, and how long it may ring after.
const HELD_SECONDS: f64 = 0.45;
const RING_SECONDS: f64 = 1.5;

/// A guitar for each sound. None ever changes its amp, so a note starts in its own sound while
/// the one before rings out in another.
pub struct PreviewGuitars {
    clean: Guitar,
    distorted: Guitar,
}

impl PreviewGuitars {
    /// Allocates everything the preview needs.
    pub fn new(sample_rate: u32) -> Self {
        let guitar = |sound| Guitar::new(sound, GuitarOptions::default(), sample_rate);
        Self {
            clean: guitar(AmpSound::Clean),
            distorted: guitar(AmpSound::Distorted),
        }
    }

    fn of(&mut self, sound: AmpSound) -> &mut Guitar {
        match sound {
            AmpSound::Clean => &mut self.clean,
            AmpSound::Distorted => &mut self.distorted,
        }
    }

    fn both(&mut self) -> [&mut Guitar; 2] {
        [&mut self.clean, &mut self.distorted]
    }
}

fn release(guitar: &mut Guitar) {
    for string in 0..STRINGS {
        guitar.play(string, EventKind::Release);
    }
}

pub(super) struct Preview {
    guitars: Option<Box<PreviewGuitars>>,
    listening: Option<AmpSound>,
    /// Samples a note is held for, and then rings.
    hold: u64,
    ring: u64,
    /// Samples left until the note is let go, and until the guitars are silent.
    held: u64,
    ringing: u64,
}

impl Preview {
    pub fn new(sample_rate: f64) -> Self {
        let samples = |seconds: f64| (seconds * sample_rate).round() as u64;
        Self {
            guitars: None,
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

    /// Takes effect from the next note.
    pub fn listen(&mut self, sound: Option<AmpSound>) {
        self.listening = sound;
    }

    /// Sounds one note in `written`, on `guitars` if they come with it. Returns the ones they
    /// replaced.
    pub fn sound(
        &mut self,
        guitars: Option<Box<PreviewGuitars>>,
        written: AmpSound,
        string: usize,
        pick: Pick,
    ) -> Option<Box<PreviewGuitars>> {
        let replaced = guitars.and_then(|guitars| self.guitars.replace(guitars));
        if let Some(guitars) = &mut self.guitars {
            guitars.both().into_iter().for_each(release);
            let sound = self.listening.unwrap_or(written);
            guitars.of(sound).play(string, EventKind::Pick(pick));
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
        let Some(guitars) = &mut self.guitars else {
            return;
        };
        let len = out.len() as u64;
        let let_go = self.held > 0 && self.held <= len;
        for guitar in guitars.both() {
            let mut note = [[0.0; 2]; super::engine::BLOCK];
            let note = &mut note[..out.len()];
            guitar.render(note);
            for (frame, note) in out.iter_mut().zip(note.iter()) {
                *frame = [frame[0] + note[0], frame[1] + note[1]];
            }
            if let_go {
                release(guitar);
            }
        }
        self.held = self.held.saturating_sub(len);
        self.ringing = self.ringing.saturating_sub(len);
    }
}
