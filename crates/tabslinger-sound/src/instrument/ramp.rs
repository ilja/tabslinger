/// A gain that moves to its target in a straight line.
pub(crate) struct Ramp {
    now: f64,
    target: f64,
    step: f64,
    length: f64,
}

impl Ramp {
    pub fn new(gain: f64, length: u64) -> Self {
        Self {
            now: gain,
            target: gain,
            step: 0.0,
            length: length.max(1) as f64,
        }
    }

    pub fn head_for(&mut self, target: f64) {
        self.target = target;
        self.step = (target - self.now) / self.length;
    }

    /// True when it stays at no gain.
    pub fn is_silent(&self) -> bool {
        self.now == 0.0 && self.target == 0.0
    }

    pub fn now(&self) -> f64 {
        self.now
    }

    pub fn target(&self) -> f64 {
        self.target
    }

    /// Goes to `gain` at once.
    pub fn set(&mut self, gain: f64) {
        self.now = gain;
        self.target = gain;
    }

    #[inline]
    pub fn next(&mut self) -> f64 {
        if self.now != self.target {
            let next = self.now + self.step;
            let passed = (self.step >= 0.0) == (next >= self.target);
            self.now = if passed { self.target } else { next };
        }
        self.now
    }
}
