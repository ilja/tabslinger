//! The edge of the pick dragged along a wound string: it hits one ridge of the winding after
//! another. The hand slows or speeds up, so the buzz falls or rises.

use super::filter::Svf;
use super::rate::Rate;
use super::rng::Rng;
use super::voicing as v;

#[derive(Clone, Copy)]
struct Sweep {
    /// Ridges per second at the start and at the end.
    from: f64,
    to: f64,
    /// Seconds the sweep lasts.
    over: f64,
    level: f64,
}

pub(super) struct Scrape {
    sweep: Option<Sweep>,
    /// Seconds into the sweep.
    at: f64,
    /// Seconds left of the fade once the pick leaves the string.
    leaving: Option<f64>,
    /// Ridges passed since the last one was hit.
    phase: f64,
    /// How far apart this ridge and the next are, against the usual.
    spacing: f64,
    /// The body of the pick's edge, which follows the hand.
    edge: Svf,
    /// Samples until the filter follows again.
    follow: u32,
    dt: f64,
    rate: f64,
}

impl Scrape {
    pub fn new(rate: &Rate) -> Self {
        Self {
            sweep: None,
            at: 0.0,
            leaving: None,
            phase: 0.0,
            spacing: 1.0,
            edge: Svf::default(),
            follow: 0,
            dt: 1.0 / rate.internal,
            rate: rate.internal,
        }
    }

    /// Starts a sweep of `over` seconds on string `index` (0 is the highest).
    pub fn start(&mut self, index: usize, up: bool, over: f64, velocity: f64) {
        let thickness = v::SCRAPE_STRING_RATE[index.saturating_sub(v::FIRST_WOUND_STRING).min(2)];
        let (fast, slow) = (v::SCRAPE_FAST * thickness, v::SCRAPE_SLOW * thickness);
        let (from, to) = if up { (slow, fast) } else { (fast, slow) };
        self.sweep = Some(Sweep {
            from,
            to,
            over: over.max(v::SCRAPE_FADE),
            level: velocity,
        });
        self.at = 0.0;
        self.leaving = None;
        self.phase = 1.0;
        self.spacing = 1.0;
        self.follow = 0;
    }

    /// The pick leaves the string.
    pub fn release(&mut self) {
        if self.sweep.is_some() {
            self.leaving.get_or_insert(v::SCRAPE_FADE);
        }
    }

    pub fn active(&self) -> bool {
        self.sweep.is_some()
    }

    pub fn clear(&mut self) {
        self.sweep = None;
        self.edge.clear();
    }

    /// The next sample.
    #[inline]
    pub fn step(&mut self, rng: &mut Rng) -> f64 {
        let Some(sweep) = self.sweep else {
            return 0.0;
        };
        let share = (self.at / sweep.over).min(1.0);
        let ridges = sweep.from * (sweep.to / sweep.from).powf(share);
        if self.follow == 0 {
            self.follow = v::CONTROL_PERIOD as u32;
            let body =
                (ridges * v::SCRAPE_BODY).clamp(v::SCRAPE_BODY_LOWEST, v::SCRAPE_BODY_HIGHEST);
            self.edge.tune(body, v::SCRAPE_Q, self.rate);
        }
        self.follow -= 1;
        self.phase += ridges * self.dt;
        let mut hit = 0.0;
        if self.phase >= self.spacing {
            self.phase -= self.spacing;
            self.spacing = 1.0 + v::SCRAPE_UNEVEN * rng.next_signed();
            // The same energy each second, however fast the ridges come.
            let strength = (v::SCRAPE_SLOW / ridges).sqrt();
            hit = strength * (1.0 + v::SCRAPE_ROUGH * rng.next_signed());
        }
        // One sample is shorter at a higher rate.
        let body = self.edge.band(hit * (self.rate / v::REFERENCE_RATE));
        self.at += self.dt;
        let rise = (self.at / v::SCRAPE_RISE).min(1.0);
        let fall = ((sweep.over - self.at) / v::SCRAPE_FADE).clamp(0.0, 1.0);
        let left = match &mut self.leaving {
            Some(left) => {
                *left -= self.dt;
                (*left / v::SCRAPE_FADE).clamp(0.0, 1.0)
            }
            None => 1.0,
        };
        let out = body * sweep.level * rise * fall.min(left) * v::SCRAPE_LEVEL;
        if fall <= 0.0 || left <= 0.0 {
            self.sweep = None;
            self.edge.clear();
        }
        out
    }
}
