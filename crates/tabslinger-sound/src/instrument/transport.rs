//! The play position, and the short fade around a jump so it does not click.

use super::rate::Rate;
use super::voicing as v;

/// What to do with the next samples.
pub(super) struct Span {
    /// Continue from this frame first, with all sound cleared.
    pub jump: Option<u64>,
    /// How many samples run from here without another jump.
    pub len: usize,
}

pub(super) struct Transport {
    frame: u64,
    fade_length: u64,
    /// The frame a jump goes to, and the samples of fade left before it.
    leaving: Option<(u64, u64)>,
    /// Samples of fade in left.
    arriving: u64,
    started: bool,
}

impl Transport {
    pub fn new(rate: &Rate) -> Self {
        Self {
            frame: 0,
            fade_length: rate.output_samples(v::JUMP_FADE).max(1),
            leaving: None,
            arriving: 0,
            started: false,
        }
    }

    pub fn frame(&self) -> u64 {
        self.leaving.map_or(self.frame, |(target, _)| target)
    }

    /// The samples of fade out left before a jump; 0 when none waits.
    pub fn fading_out(&self) -> u64 {
        self.leaving.map_or(0, |(_, left)| left)
    }

    /// Renames the next sample, for events that moved in time while they sound.
    pub fn set_frame(&mut self, frame: u64) {
        match &mut self.leaving {
            Some((target, _)) => *target = frame,
            None => self.frame = frame,
        }
    }

    /// Goes to `frame` without a fade.
    pub fn restart(&mut self, frame: u64) {
        self.frame = frame;
        self.leaving = None;
        self.arriving = 0;
        self.started = false;
    }

    /// Asks for a jump. Before the first sample it needs no fade.
    pub fn seek(&mut self, frame: u64) -> Option<u64> {
        if !self.started {
            self.frame = frame;
            return Some(frame);
        }
        let left = self
            .leaving
            .map_or(self.fade_length - self.arriving, |(_, left)| left);
        self.leaving = Some((frame, left));
        self.arriving = 0;
        None
    }

    /// The next stretch of at most `most` samples.
    pub fn span(&mut self, most: usize) -> Span {
        self.started = true;
        let mut jump = None;
        if let Some((target, 0)) = self.leaving {
            self.frame = target;
            self.leaving = None;
            self.arriving = self.fade_length;
            jump = Some(target);
        }
        let len = self
            .leaving
            .map_or(most, |(_, left)| most.min(left as usize));
        Span { jump, len }
    }

    /// The gain of the next sample; moves the position on by one.
    #[inline]
    pub fn advance(&mut self) -> f64 {
        self.frame += 1;
        let share = |left: u64| left as f64 / self.fade_length as f64;
        if let Some((_, left)) = &mut self.leaving {
            let gain = share(*left);
            *left = left.saturating_sub(1);
            return gain;
        }
        if self.arriving > 0 {
            let gain = 1.0 - share(self.arriving);
            self.arriving -= 1;
            return gain;
        }
        1.0
    }
}
