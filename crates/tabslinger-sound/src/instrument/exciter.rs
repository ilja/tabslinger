//! The running excitation of a string: the pick on the string, the released pulse, the click of
//! the pick and the thump of the palm.

use std::f64::consts::PI;

use super::attack::Attack;
use super::filter::{Biquad, cascade};
use super::rate::Rate;
use super::rng::Rng;
use super::voicing::{self as v, REFERENCE_RATE};

const INAUDIBLE: f64 = 1e-5;
/// Samples the noise filter rings after the noise has died.
const NOISE_TAIL: u32 = 2048;
/// The pulse is over after this many periods.
const PULSE_PERIODS: f64 = 1.6;

pub(super) struct Exciter {
    attack: Attack,
    /// Seconds left of the pick resting on the string.
    contact: f64,
    /// Seconds since the string was let go.
    since: f64,
    pulsing: bool,
    edge: f64,
    edge_share: f64,
    noise: f64,
    noise_tail: u32,
    noise_filter: [Biquad; 2],
    noise_fall: f64,
    noise_scale: f64,
    thump: f64,
    thump_time: f64,
    thump_fall: f64,
    rattle: Option<(f64, f64)>,
    rate: f64,
}

impl Exciter {
    pub fn new(rate: &Rate) -> Self {
        Self {
            attack: Attack::default(),
            contact: 0.0,
            since: 9.0,
            pulsing: false,
            edge: 0.0,
            edge_share: 1.0,
            noise: 0.0,
            noise_tail: 0,
            noise_filter: [
                Biquad::highpass(v::NOISE_HIGHPASS, rate.internal),
                Biquad::lowpass(v::NOISE_LOWPASS, rate.internal),
            ],
            noise_fall: rate.fall(v::NOISE_TIME),
            // White noise spreads over a wider band at a higher rate.
            noise_scale: (rate.internal / REFERENCE_RATE).sqrt(),
            thump: 0.0,
            thump_time: 0.0,
            thump_fall: rate.fall(v::THUMP_TIME),
            rattle: None,
            rate: rate.internal,
        }
    }

    pub fn start(&mut self, attack: Attack) {
        self.attack = attack;
        self.contact = attack.contact;
        self.edge_share = 1.0 - (-1.0 / (attack.softness * self.rate)).exp();
        self.noise = attack.noise;
        self.thump = attack.thump;
        self.thump_time = 0.0;
        self.rattle = attack.rattle;
        if attack.contact <= 0.0 {
            self.let_go();
        }
    }

    fn let_go(&mut self) {
        self.since = 0.0;
        self.pulsing = true;
    }

    pub fn resting(&self) -> bool {
        self.contact > 0.0
    }

    pub fn since(&self) -> f64 {
        self.since
    }

    pub fn bite(&self) -> f64 {
        self.attack.bite
    }

    pub fn active(&self) -> bool {
        self.contact > 0.0
            || self.pulsing
            || self.noise > 0.0
            || self.noise_tail > 0
            || self.thump > 0.0
            || self.rattle.is_some()
    }

    /// Time passes for a string that nothing excites.
    #[inline]
    pub fn idle(&mut self, samples: usize) {
        let dt = 1.0 / self.rate;
        for _ in 0..samples {
            self.since += dt;
        }
    }

    /// The next sample: what drives the string, the click, and the thump at the pickup.
    /// `period` is the length of the string's loop in samples.
    #[inline]
    pub fn step(&mut self, period: f64, rng: &mut Rng) -> (f64, f64, f64) {
        let dt = 1.0 / self.rate;
        self.since += dt;
        if self.contact > 0.0 {
            self.contact -= dt;
            if self.contact <= 0.0 {
                self.let_go();
            }
        }
        (self.pulse(period), self.click(rng), self.thud(dt))
    }

    /// A released string is a triangle, so its velocity wave is a pulse as wide as the pick
    /// position.
    #[inline]
    fn pulse(&mut self, period: f64) -> f64 {
        if !self.pulsing {
            return 0.0;
        }
        let periods = self.since * self.rate / period;
        let position = self.attack.position;
        let target = if periods < position {
            1.0 - position
        } else if periods < 1.0 {
            -position
        } else {
            0.0
        };
        self.edge += (target - self.edge) * self.edge_share;
        let out = self.edge * self.attack.amplitude;
        if periods > PULSE_PERIODS {
            self.pulsing = false;
            self.edge = 0.0;
        }
        out
    }

    #[inline]
    fn click(&mut self, rng: &mut Rng) -> f64 {
        if let Some((delay, level)) = self.rattle
            && self.contact <= 0.0
            && self.since >= delay
        {
            self.noise += level;
            self.rattle = None;
        }
        if self.noise > 0.0 {
            self.noise *= self.noise_fall;
            if self.noise < INAUDIBLE {
                self.noise = 0.0;
            }
            self.noise_tail = NOISE_TAIL;
            let white = rng.next_signed() * self.noise * self.noise_scale;
            return cascade(&mut self.noise_filter, white);
        }
        if self.noise_tail == 0 {
            return 0.0;
        }
        self.noise_tail -= 1;
        if self.noise_tail == 0 {
            self.noise_filter.iter_mut().for_each(Biquad::clear);
            return 0.0;
        }
        cascade(&mut self.noise_filter, 0.0)
    }

    #[inline]
    fn thud(&mut self, dt: f64) -> f64 {
        if self.thump <= 0.0 {
            return 0.0;
        }
        self.thump *= self.thump_fall;
        if self.thump < INAUDIBLE {
            self.thump = 0.0;
        }
        self.thump_time += dt;
        self.thump * (2.0 * PI * v::THUMP_FREQUENCY * self.thump_time).sin()
    }

    pub fn clear(&mut self) {
        self.contact = 0.0;
        self.since = 9.0;
        self.pulsing = false;
        self.edge = 0.0;
        self.noise = 0.0;
        self.noise_tail = 0;
        self.noise_filter.iter_mut().for_each(Biquad::clear);
        self.thump = 0.0;
        self.rattle = None;
    }
}
