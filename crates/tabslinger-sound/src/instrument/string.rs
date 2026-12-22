//! One string under both hands, as the pickup hears it.

use super::attack::Attack;
use super::delay::{CAPACITY, CHUNK, Tap};
use super::exciter::Exciter;
use super::feedback::Feedback;
use super::finger::Finger;
use super::harmonic::{snapped_node, touch};
use super::rate::Rate;
use super::rng::Rng;
use super::scrape::Scrape;
use super::timeline::Variation;
use super::voicing::{self as v, Decay};
use super::waveguide::{self, LoopShape, Waveguide};
use crate::events::{EventKind, Harmonic, Pick};

/// A loop quieter than this over its whole memory has stopped.
const QUIET: f64 = 1e-7;
/// A smaller pitch move than this share keeps the loop shapes.
const PITCH_STEP: f64 = 1e-6;

/// What the hands add to one string over a chunk.
#[derive(Clone, Copy)]
pub(super) struct Excitation {
    /// Into the two polarisations.
    drive: [[f64; 2]; CHUNK],
    /// Past the string, straight into the pickup.
    direct: [f64; CHUNK],
}

impl Excitation {
    pub const SILENT: Self = Self {
        drive: [[0.0; 2]; CHUNK],
        direct: [0.0; CHUNK],
    };
}

/// What the loops were last shaped for.
#[derive(Clone, Copy)]
struct Shaped {
    frequency: f64,
    decay: Decay,
    node: f64,
    touch: f64,
}

impl Shaped {
    /// True when shaping the loops again would not be heard.
    fn holds_for(&self, next: &Self) -> bool {
        (next.frequency - self.frequency).abs() <= self.frequency * PITCH_STEP
            && (self.decay, self.node, self.touch) == (next.decay, next.node, next.touch)
    }
}

/// What the fretting hand and the palm do to the note.
#[derive(Clone, Copy, Default)]
struct Hands {
    held: bool,
    dead: bool,
    velocity: f64,
    mute: f64,
    harmonic: Option<Harmonic>,
}

impl Hands {
    fn decay(&self, pitch: f64, wound: bool, resting: bool) -> Decay {
        if resting {
            v::CONTACT_DECAY
        } else if !self.held {
            v::RELEASED_DECAY
        } else if self.dead {
            v::DEAD_DECAY
        } else if self.mute > 0.0 {
            muted_decay(self.mute)
        } else {
            open_decay(pitch, wound)
        }
    }
}

/// A palm on the bridge takes the highs first, then the body of the note.
pub(super) fn muted_decay(mute: f64) -> Decay {
    let between = |light: f64, tight: f64| light * (tight / light).powf(mute);
    Decay {
        note: between(v::LIGHT_MUTE_DECAY.note, v::TIGHT_MUTE_DECAY.note),
        high: between(v::LIGHT_MUTE_DECAY.high, v::TIGHT_MUTE_DECAY.high),
    }
}

/// Open strings ring longest.
fn open_decay(pitch: f64, wound: bool) -> Decay {
    Decay {
        note: (v::OPEN_RING - v::OPEN_RING_PER_SEMITONE * (pitch - 40.0))
            .max(v::SHORTEST_OPEN_RING),
        high: if wound {
            v::WOUND_HIGH_RING
        } else {
            v::PLAIN_HIGH_RING
        },
    }
}

pub(super) fn frequency(pitch: f64) -> f64 {
    440.0 * 2f64.powf((pitch - 69.0) / 12.0)
}

pub(super) struct GuitarString {
    loops: [Waveguide; 2],
    pickup_taps: Tap,
    finger: Finger,
    hands: Hands,
    exciter: Exciter,
    scrape: Scrape,
    /// 0 to 5.
    index: usize,
    feedback: Feedback,
    wound: bool,
    /// Length of the loop in samples.
    period: f64,
    /// Where the pickup sits, as a share of the string.
    pickup: f64,
    /// Where it sits from the next pick on: a change of amp or take moves it then, so that a
    /// ringing note does not click.
    pickup_to_be: f64,
    shaped: Option<Shaped>,
    /// Samples in a row the loops have been quiet.
    quiet: usize,
    awake: bool,
    rate: Rate,
    glide: (f64, f64),
}

impl GuitarString {
    pub fn new(index: usize, pickup: f64, feedback: f64, rate: Rate) -> Self {
        let wound = index >= v::FIRST_WOUND_STRING;
        let stages = if wound {
            v::WOUND_STIFFNESS_STAGES
        } else {
            v::PLAIN_STIFFNESS_STAGES
        };
        Self {
            loops: [
                Waveguide::new(stages, rate.internal),
                Waveguide::new(stages, rate.internal),
            ],
            pickup_taps: Tap::new(100.0),
            finger: Finger::at(60.0),
            hands: Hands::default(),
            exciter: Exciter::new(&rate),
            scrape: Scrape::new(&rate),
            index,
            feedback: Feedback::new(feedback, &rate),
            wound,
            period: 400.0,
            pickup,
            pickup_to_be: pickup,
            shaped: None,
            quiet: 0,
            awake: false,
            rate,
            glide: (
                rate.smoothing(v::FINGER_GLIDE),
                rate.smoothing(v::BEND_GLIDE),
            ),
        }
    }

    pub fn set_feedback(&mut self, peak: f64) {
        self.feedback.set_peak(peak);
    }

    pub fn move_pickup_at_next_pick(&mut self, pickup: f64) {
        self.pickup_to_be = pickup;
    }

    pub fn apply(&mut self, kind: EventKind, variation: &Variation) {
        match kind {
            EventKind::Pick(pick) => self.pick(&pick, variation),
            EventKind::Hammer { pitch, velocity } => self.hammer(pitch, velocity),
            EventKind::Slide { pitch, over } => self.finger.slide(pitch, self.periods(over)),
            EventKind::Bend { semitones, over } => {
                self.finger.bend(semitones, self.periods(over));
            }
            EventKind::Mute { depth } => self.hands.mute = depth,
            EventKind::Release => {
                self.hands.held = false;
                self.scrape.release();
            }
            EventKind::Damp => return self.clear(),
            EventKind::Scrape {
                up,
                over,
                velocity,
                pitch,
            } => self.scrape(up, over, velocity, pitch),
        }
        self.shape();
    }

    fn periods(&self, seconds: f64) -> u64 {
        (seconds * self.rate.internal / v::CONTROL_PERIOD as f64).round() as u64
    }

    fn pick(&mut self, pick: &Pick, variation: &Variation) {
        let velocity = pick.velocity * (1.0 + v::VELOCITY_SPREAD * variation.velocity);
        let mute = (pick.mute * (1.0 + v::MUTE_SPREAD * variation.mute)).min(v::DEEPEST_MUTE);
        self.pickup = self.pickup_to_be;
        self.finger = Finger::at(pick.pitch);
        self.hands = Hands {
            held: true,
            dead: pick.dead,
            velocity,
            mute,
            harmonic: pick.harmonic.map(snapped),
        };
        self.scrape.release();
        self.exciter
            .start(Attack::picked(pick, velocity, mute, self.wound, variation));
        self.wake();
    }

    /// The fretting hand lies across the strings while the pick runs along this one.
    fn scrape(&mut self, up: bool, over: f64, velocity: f64, pitch: f64) {
        self.finger = Finger::at(pitch);
        self.hands = Hands {
            held: true,
            dead: true,
            velocity: 0.0,
            mute: 0.0,
            harmonic: None,
        };
        self.pickup = self.pickup_to_be;
        self.scrape.start(self.index, up, over, velocity);
        self.wake();
    }

    fn hammer(&mut self, pitch: f64, velocity: f64) {
        self.finger.move_to(pitch);
        self.hands.velocity = velocity;
        self.hands.held = true;
        self.hands.dead = false;
        self.hands.harmonic = None;
        self.exciter.start(Attack::hammered(velocity));
        self.wake();
    }

    fn wake(&mut self) {
        self.awake = true;
        self.quiet = 0;
        self.shaped = None;
    }

    pub fn awake(&self) -> bool {
        self.awake
    }

    /// Runs every control period: the pitch moves and the loops follow it.
    pub fn control(&mut self) {
        self.finger.advance(self.glide.0, self.glide.1);
        if self.awake {
            self.shape();
        }
    }

    fn shape(&mut self) {
        let since = self.exciter.since();
        let sharp = (v::PICK_SHARP + v::PICK_SHARP_PER_MUTE * self.hands.mute)
            * self.exciter.bite()
            * self.hands.velocity
            * (-since / v::PICK_SHARP_TIME).exp();
        let frequency = frequency(self.finger.pitch() + sharp);
        let decay = self
            .hands
            .decay(self.finger.fretted(), self.wound, self.exciter.resting());
        let touched_for = if self.exciter.resting() { 0.0 } else { since };
        let (node, touch) = touch(self.hands.harmonic, touched_for, frequency);
        let next = Shaped {
            frequency,
            decay,
            node,
            touch,
        };
        if self.shaped.is_some_and(|shaped| shaped.holds_for(&next)) {
            return;
        }
        self.shaped = Some(next);
        self.period = self.rate.internal / frequency;
        let lengths = [(1.0, 1.0), (1.0 + v::SECOND_DETUNE, v::SECOND_DECAY)];
        let shapes = lengths.map(|(length, share)| LoopShape {
            frequency,
            decay: Decay {
                note: decay.note * share,
                high: decay.high * share,
            },
            period: self.period * length,
            node,
            touch,
        });
        waveguide::shape(&mut self.loops, shapes, self.rate.internal);
        self.pickup_taps = Tap::new(self.period * self.pickup);
        self.feedback.follow(frequency);
    }

    /// Moves the hands for the next `len` samples and writes what they do to the string. The
    /// strings share `rng`, so they are excited sample by sample, one string after the other.
    #[inline]
    pub fn excite(&mut self, sample: usize, rng: &mut Rng, into: &mut Excitation) {
        let singing = self.singing();
        let (drive, click, thump) = self.exciter.step(self.period, rng);
        let scraped = self.scrape.step(rng);
        let drive = drive + scraped * v::SCRAPE_DRIVE;
        into.drive[sample] = std::array::from_fn(|i| {
            drive * v::POLARISATION_DRIVE[i] + click * v::POLARISATION_NOISE[i]
        });
        into.direct[sample] = thump
            + scraped * (1.0 - v::SCRAPE_DRIVE)
            + self.feedback.step(singing, self.exciter.since());
    }

    /// True when the next chunk of `len` samples needs [`GuitarString::excite`]. Otherwise
    /// its time passes here.
    pub fn excited(&mut self, len: usize) -> bool {
        let excited =
            self.exciter.active() || self.scrape.active() || !self.feedback.idle(self.singing());
        if !excited {
            self.exciter.idle(len);
        }
        excited
    }

    fn singing(&self) -> bool {
        self.hands.held && matches!(self.hands.harmonic, Some(Harmonic::Feedback))
    }

    /// Adds the samples at the pickup to `heard`, at most [`CHUNK`] of them.
    #[inline]
    pub fn sound(&mut self, excitation: &Excitation, heard: &mut [f64]) {
        let len = heard.len();
        let mut passing = [[0.0; 2]; CHUNK];
        let passing = &mut passing[..len];
        waveguide::run(&mut self.loops, &excitation.drive[..len], passing);
        // The pickup sits part way along the string and hears its movement there.
        let mut reflected = [[0.0; CHUNK]; 2];
        for (waveguide, reflected) in self.loops.iter().zip(&mut reflected) {
            waveguide.heard(&self.pickup_taps, &mut reflected[..len]);
        }
        for (i, (heard, &[first, second])) in heard.iter_mut().zip(passing.iter()).enumerate() {
            let pickup =
                0.0 + first + second - reflected[0][i] - v::SECOND_PICKUP * reflected[1][i];
            *heard += pickup + excitation.direct[i];
        }
        let loud = passing
            .iter()
            .flatten()
            .any(|passing| passing.abs() >= QUIET);
        self.quiet = if loud { 0 } else { self.quiet + len };
        if self.quiet > CAPACITY
            && !self.exciter.active()
            && !self.scrape.active()
            && !self.feedback.sounding()
            && !self.singing()
        {
            self.awake = false;
        }
    }

    pub fn clear(&mut self) {
        self.loops.iter_mut().for_each(Waveguide::clear);
        self.finger = Finger::at(60.0);
        self.hands = Hands::default();
        self.exciter.clear();
        self.scrape.clear();
        self.feedback.clear();
        self.shaped = None;
        self.quiet = 0;
        self.awake = false;
    }

    pub fn set_mute(&mut self, depth: f64) {
        self.hands.mute = depth;
    }
}

fn snapped(harmonic: Harmonic) -> Harmonic {
    match harmonic {
        Harmonic::Touched { node } => Harmonic::Touched {
            node: snapped_node(node),
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::PickStyle;

    const RATE: u32 = 44_100;

    /// Seconds the fundamental of the open A string takes to fall 60 dB, measured in its loop.
    fn seconds_to_silence(mute: f64) -> f64 {
        let rate = Rate::new(RATE);
        let mut string = GuitarString::new(4, v::CLEAN_PICKUP, 0.0, rate);
        let pick = Pick {
            pitch: 45.0,
            velocity: 0.75,
            mute,
            style: PickStyle::Pick,
            dead: false,
            harmonic: None,
        };
        string.apply(EventKind::Pick(pick), &Variation::default());
        let mut rng = Rng::new(0, 0);
        let newest = Tap::new(4.0);
        let samples: Vec<f64> = (0..(rate.internal * 0.45) as u64)
            .map(|clock| {
                if clock.is_multiple_of(v::CONTROL_PERIOD) {
                    string.control();
                }
                let mut excitation = Excitation::SILENT;
                if string.excited(1) {
                    string.excite(0, &mut rng, &mut excitation);
                }
                string.sound(&excitation, &mut [0.0]);
                let mut sample = [0.0];
                string.loops[0].heard(&newest, &mut sample);
                sample[0]
            })
            .collect();
        let level = |from: f64| {
            let start = (from * rate.internal) as usize;
            let window = &samples[start..start + (0.1 * rate.internal) as usize];
            let step = std::f64::consts::TAU * frequency(45.0) / rate.internal;
            let (re, im) = window
                .iter()
                .enumerate()
                .fold((0.0, 0.0), |(re, im), (i, x)| {
                    let hann =
                        0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / window.len() as f64).cos();
                    let (sin, cos) = (step * i as f64).sin_cos();
                    (re + x * hann * cos, im + x * hann * sin)
                });
            20.0 * re.hypot(im).log10()
        };
        60.0 * (0.3 - 0.1) / (level(0.1) - level(0.3))
    }

    #[test]
    fn the_string_decays_in_the_time_its_mute_depth_asks_for() {
        // Open A rings 7.225 s; the muted times are 1.7 * (0.40 / 1.7)^depth.
        let table = [
            (0.0, 7.225),
            (0.25, 1.184),
            (0.5, 0.825),
            (0.75, 0.574),
            (1.0, 0.40),
        ];
        for (mute, expected) in table {
            let seconds = seconds_to_silence(mute);
            assert!(
                (seconds / expected - 1.0).abs() < 0.08,
                "mute {mute}: {seconds} s, not {expected} s"
            );
        }
    }
}
