//! The fretting hand: the pitch of a string over time, with slides and bends.

/// A straight line from one value to another over a number of control periods.
#[derive(Clone, Copy, Default)]
struct Line {
    from: f64,
    to: f64,
    done: u64,
    length: u64,
}

impl Line {
    fn still(value: f64) -> Self {
        Self {
            to: value,
            ..Self::default()
        }
    }

    fn towards(self, to: f64, length: u64) -> Self {
        Self {
            from: self.value(),
            to,
            done: 0,
            length,
        }
    }

    fn value(&self) -> f64 {
        if self.done >= self.length {
            return self.to;
        }
        self.from + (self.to - self.from) * self.done as f64 / self.length as f64
    }

    fn advance(&mut self) {
        self.done = self.done.saturating_add(1).min(self.length);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Finger {
    fret: Line,
    bend: Line,
    /// The pitch and bend the string has reached; they trail the lines a little.
    reached_fret: f64,
    reached_bend: f64,
}

impl Finger {
    pub fn at(pitch: f64) -> Self {
        Self {
            fret: Line::still(pitch),
            bend: Line::still(0.0),
            reached_fret: pitch,
            reached_bend: 0.0,
        }
    }

    /// A finger hammers or lifts to another fret; a bend stays.
    pub fn move_to(&mut self, pitch: f64) {
        self.fret = Line::still(pitch);
    }

    pub fn slide(&mut self, pitch: f64, periods: u64) {
        self.fret = self.fret.towards(pitch, periods);
    }

    pub fn bend(&mut self, semitones: f64, periods: u64) {
        self.bend = self.bend.towards(semitones, periods);
    }

    /// One control period passes; `fret_glide` and `bend_glide` are the shares of the way the
    /// pitch moves towards its target.
    pub fn advance(&mut self, fret_glide: f64, bend_glide: f64) {
        self.fret.advance();
        self.bend.advance();
        self.reached_fret += (self.fret.value() - self.reached_fret) * fret_glide;
        self.reached_bend += (self.bend.value() - self.reached_bend) * bend_glide;
    }

    pub fn fretted(&self) -> f64 {
        self.reached_fret
    }

    pub fn pitch(&self) -> f64 {
        self.reached_fret + self.reached_bend
    }
}
