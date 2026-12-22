//! Every tuning value of the sound. Times are seconds, pitches semitones, frequencies hertz,
//! levels linear. Per-sample coefficients are given at [`REFERENCE_RATE`] and converted to the
//! rate in use.

/// The oversampled rate the coefficients were tuned at.
pub(super) const REFERENCE_RATE: f64 = 176_400.0;
/// The output rate the room coefficient was tuned at.
pub(super) const REFERENCE_OUTPUT_RATE: f64 = 44_100.0;
/// Internal samples between two updates of pitch and string losses.
pub(super) const CONTROL_PERIOD: u64 = 32;
/// Shares of the way the pitch moves to its target per control period.
pub(super) const FINGER_GLIDE: f64 = 0.03;
pub(super) const BEND_GLIDE: f64 = 0.05;

/// Strings from this index on (string 4 to 6) are wound.
pub(super) const FIRST_WOUND_STRING: usize = 3;
/// Stiffness allpass stages of a wound and a plain string.
pub(super) const WOUND_STIFFNESS_STAGES: usize = 4;
pub(super) const PLAIN_STIFFNESS_STAGES: usize = 1;
/// Coefficient of one stiffness allpass at the reference rate.
pub(super) const STIFFNESS: f64 = -0.8;
/// The second polarisation is this much longer and loses energy this much sooner.
pub(super) const SECOND_DETUNE: f64 = 0.00035;
pub(super) const SECOND_DECAY: f64 = 0.45;
/// Share of the excitation and of the pick noise that each polarisation gets.
pub(super) const POLARISATION_DRIVE: [f64; 2] = [0.8, 0.45];
pub(super) const POLARISATION_NOISE: [f64; 2] = [1.0, 0.5];
/// Weight of the second polarisation in the pickup.
pub(super) const SECOND_PICKUP: f64 = 0.55;

/// Seconds to fall 60 dB, at the note and at 3 kHz.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Decay {
    pub note: f64,
    pub high: f64,
}
/// The frequency of [`Decay::high`].
pub(super) const HIGH_FREQUENCY: f64 = 3000.0;
/// While the pick rests on the string.
pub(super) const CONTACT_DECAY: Decay = Decay {
    note: 0.02,
    high: 0.008,
};
/// After the finger lets go.
pub(super) const RELEASED_DECAY: Decay = Decay {
    note: 0.11,
    high: 0.05,
};
/// A dead note.
pub(super) const DEAD_DECAY: Decay = Decay {
    note: 0.03,
    high: 0.012,
};
/// Palm mute: the decay goes exponentially from depth 0 to depth 1.
pub(super) const LIGHT_MUTE_DECAY: Decay = Decay {
    note: 1.7,
    high: 0.70,
};
pub(super) const TIGHT_MUTE_DECAY: Decay = Decay {
    note: 0.40,
    high: 0.055,
};
pub(super) const DEEPEST_MUTE: f64 = 1.3;
/// An open string rings `OPEN_RING - OPEN_RING_PER_SEMITONE * (pitch - 40)` seconds.
pub(super) const OPEN_RING: f64 = 7.5;
pub(super) const OPEN_RING_PER_SEMITONE: f64 = 0.055;
pub(super) const SHORTEST_OPEN_RING: f64 = 2.5;
pub(super) const WOUND_HIGH_RING: f64 = 1.5;
pub(super) const PLAIN_HIGH_RING: f64 = 2.1;

/// A hard pick pulls the string sharp: `(base + per_mute * mute) * velocity` semitones,
/// dying away with this time constant.
pub(super) const PICK_SHARP: f64 = 0.05;
pub(super) const PICK_SHARP_PER_MUTE: f64 = 0.10;
pub(super) const PICK_SHARP_TIME: f64 = 0.05;

/// Random spread per note, as a share of the value (`TIMING` in seconds).
pub(super) const TIMING_SPREAD: f64 = 0.003;
pub(super) const VELOCITY_SPREAD: f64 = 0.05;
pub(super) const MUTE_SPREAD: f64 = 0.10;
pub(super) const POSITION_SPREAD: f64 = 0.15;
pub(super) const SOFTNESS_SPREAD: f64 = 0.2;

/// How the picking hand starts a note. Levels are at velocity 1.
pub(super) struct AttackShape {
    /// The pick damps the string this long before it lets go.
    pub contact: f64,
    /// Where the string is picked, as a share of its length from the bridge.
    pub position: f64,
    /// Smoothing of the pick edge at full velocity, and what a soft hit adds.
    pub softness: f64,
    pub softness_when_soft: f64,
    pub amplitude: f64,
    pub noise: f64,
    pub thump: f64,
    /// How far the hit pulls the pitch sharp, against a plain pick.
    pub bite: f64,
    /// A second click as the string hits the frets: delay after the release, and level.
    pub rattle: Option<(f64, f64)>,
}
pub(super) const PICK: AttackShape = AttackShape {
    contact: 0.004,
    position: 0.15,
    softness: 0.00005,
    softness_when_soft: 0.00016,
    amplitude: 0.9,
    noise: 0.10,
    thump: 0.0,
    bite: 1.0,
    rattle: None,
};
pub(super) const TAP: AttackShape = AttackShape {
    contact: 0.002,
    position: 0.30,
    softness: 0.0002,
    softness_when_soft: 0.0001,
    amplitude: 0.55,
    noise: 0.07,
    thump: 0.07,
    bite: 1.0,
    rattle: None,
};
pub(super) const SLAP: AttackShape = AttackShape {
    contact: 0.003,
    position: 0.28,
    softness: 0.000025,
    softness_when_soft: 0.00006,
    amplitude: 0.95,
    noise: 0.30,
    thump: 0.14,
    bite: 2.5,
    rattle: Some((0.006, 0.20)),
};
pub(super) const POP: AttackShape = AttackShape {
    contact: 0.007,
    position: 0.08,
    softness: 0.000015,
    softness_when_soft: 0.00003,
    amplitude: 1.0,
    noise: 0.14,
    thump: 0.0,
    bite: 3.0,
    rattle: Some((0.011, 0.35)),
};
/// Pick position and level change under the palm.
pub(super) const MUTED_POSITION: f64 = 0.10;
pub(super) const MUTED_AMPLITUDE: f64 = 1.25;
/// The palm thumps with this level per velocity and mute depth.
pub(super) const PALM_THUMP: f64 = 0.10;
pub(super) const THUMP_FREQUENCY: f64 = 95.0;
pub(super) const THUMP_TIME: f64 = 0.028;
/// Wound strings: softer edge, more level and more noise, as `1 + share`.
pub(super) const WOUND_SOFTNESS: f64 = 0.6;
pub(super) const WOUND_AMPLITUDE: f64 = 0.35;
pub(super) const WOUND_NOISE: f64 = 1.0;
/// Level follows velocity to this power.
pub(super) const VELOCITY_CURVE: f64 = 1.3;
pub(super) const NOISE_TIME: f64 = 0.0035;
pub(super) const NOISE_HIGHPASS: (f64, f64) = (1800.0, 0.7);
pub(super) const NOISE_LOWPASS: (f64, f64) = (6500.0, 0.7);
/// A dead note clicks louder than it rings.
pub(super) const DEAD_NOISE: f64 = 2.0;
/// Hammer-ons, pull-offs and trills: position, smoothing, level and noise.
pub(super) const HAMMER_POSITION: f64 = 0.3;
pub(super) const HAMMER_SOFTNESS: f64 = 0.0004;
pub(super) const HAMMER_AMPLITUDE: f64 = 0.30;
pub(super) const HAMMER_NOISE: f64 = 0.03;

/// Harmonics. A node this close to a simple fraction is that fraction.
pub(super) const NODE_TOLERANCE: f64 = 0.012;
pub(super) const HIGHEST_NODE_PARTIAL: u32 = 16;
/// Level of the attack of a harmonic, which keeps only a part of the string's energy.
pub(super) const TOUCHED_LEVEL: f64 = 1.1;
pub(super) const PINCH_LEVEL: f64 = 1.3;
pub(super) const SEMI_LEVEL: f64 = 1.1;
/// The thumb of a pinch harmonic touches here, this long after the pick lets go.
pub(super) const PINCH_NODE: f64 = 0.25;
pub(super) const PINCH_DELAY: f64 = 0.004;
/// A semi harmonic is a lighter touch that lifts after a few periods.
pub(super) const SEMI_TOUCH: f64 = 0.5;
pub(super) const SEMI_PERIODS: f64 = 3.0;

/// Feedback: the sustained partial, when it starts, how fast it swells and dies, and its level
/// at the pickup.
pub(super) const FEEDBACK_PARTIAL: f64 = 3.0;
pub(super) const FEEDBACK_DELAY: f64 = 0.25;
pub(super) const FEEDBACK_SWELL: f64 = 0.6;
pub(super) const FEEDBACK_FADE: f64 = 0.05;
/// Share per sample by which a singing note follows a change of amp.
pub(super) const FEEDBACK_PEAK_GLIDE: f64 = 0.0006;
pub(super) const CLEAN_FEEDBACK: f64 = 0.16;
pub(super) const DISTORTED_FEEDBACK: f64 = 0.4;

/// Pickup position as a share of the string from the bridge, and its resonance.
pub(super) const CLEAN_PICKUP: f64 = 0.22;
pub(super) const DISTORTED_PICKUP: f64 = 0.13;
/// The first take of a doubled part uses a pickup nearer the bridge.
pub(super) const FIRST_TAKE_PICKUP_SHIFT: f64 = -0.03;
pub(super) const CLEAN_PICKUP_LOWPASS: (f64, f64) = (3900.0, 1.6);
pub(super) const DISTORTED_PICKUP_LOWPASS: (f64, f64) = (4300.0, 1.3);
pub(super) const PICKUP_HIGHPASS: (f64, f64) = (45.0, 0.7);
pub(super) const PICKUP_CURVE: f64 = 0.06;
pub(super) const AMP_INPUT: f64 = 0.55;

/// Output level of each amp, so clean and distorted tracks are about as loud.
pub(super) const CLEAN_LEVEL: f64 = 1.0;
pub(super) const DISTORTED_LEVEL: f64 = 0.27;
/// When a track changes its sound, the amp that comes in runs unheard this long, so that it
/// has settled, and then the two cross over this long.
pub(super) const SOUND_WARM: f64 = 0.025;
pub(super) const SOUND_FADE: f64 = 0.008;
/// How much of each amp's output goes into the room.
pub(super) const CLEAN_ROOM: f64 = 0.55;
pub(super) const DISTORTED_ROOM: f64 = 0.45;
pub(super) const DOUBLED_ROOM: f64 = 0.18;
/// How much of a take also reaches the other side.
pub(super) const TAKE_BLEED: f64 = 0.17;

pub(super) const DECIMATOR_CUTOFF: f64 = 17_000.0;
/// The four sections of an 8th order Butterworth lowpass.
pub(super) const DECIMATOR_Q: [f64; 4] = [0.51, 0.6, 0.9, 2.56];

/// Delay line lengths of the room in samples at 44.1 kHz.
pub(super) const ROOM_LINES: [usize; 8] = [1423, 1777, 2137, 2503, 2903, 3319, 3733, 4129];
pub(super) const ROOM_FEEDBACK: f64 = 0.86;
pub(super) const ROOM_DAMPING: f64 = 0.35;
pub(super) const ROOM_HIGHPASS: (f64, f64) = (42.5, 0.7);
pub(super) const ROOM_INPUT: f64 = 0.25;

/// Mixer: volume 80 is unity gain, gain follows the square of the volume.
pub(super) const UNITY_VOLUME: f64 = 80.0;
/// Time of a gain ramp, and of the fade around a jump in time.
pub(super) const GAIN_RAMP: f64 = 0.01;
pub(super) const JUMP_FADE: f64 = 0.005;
/// The limiter is linear below the knee and never exceeds the ceiling.
pub(super) const LIMITER_KNEE: f64 = 0.85;
pub(super) const LIMITER_CEILING: f64 = 0.98;

/// Pick scrape: ridges of the winding per second at the fast and the slow end of a sweep, and
/// how much faster they come on strings 4, 5 and 6.
pub(super) const SCRAPE_FAST: f64 = 1300.0;
pub(super) const SCRAPE_SLOW: f64 = 140.0;
pub(super) const SCRAPE_STRING_RATE: [f64; 3] = [1.2, 1.0, 0.83];
/// How unevenly the ridges are spaced, and how unevenly hard each is hit, as shares.
pub(super) const SCRAPE_UNEVEN: f64 = 0.07;
pub(super) const SCRAPE_ROUGH: f64 = 0.3;
/// The pick's edge resonates this many times above the ridge rate, within these limits.
pub(super) const SCRAPE_BODY: f64 = 3.0;
pub(super) const SCRAPE_BODY_LOWEST: f64 = 450.0;
pub(super) const SCRAPE_BODY_HIGHEST: f64 = 4200.0;
pub(super) const SCRAPE_Q: f64 = 3.0;
pub(super) const SCRAPE_LEVEL: f64 = 4.0;
/// Seconds the pick takes to bite, and to leave the string.
pub(super) const SCRAPE_RISE: f64 = 0.006;
pub(super) const SCRAPE_FADE: f64 = 0.025;
/// Share of the scrape that shakes the string; the rest reaches the pickup at once.
pub(super) const SCRAPE_DRIVE: f64 = 0.35;

/// Seconds the volume knob takes from full to silent when a mark jumps.
pub(super) const KNOB_TRAVEL: f64 = 0.005;
/// Seconds the wah pedal takes from heel to toe when a mark jumps, and the pedal to switch.
pub(super) const PEDAL_TRAVEL: f64 = 0.03;
pub(super) const WAH_SWITCH: f64 = 0.01;
/// The wah's peak with the heel down and with the toe down, its sharpness, its gain at the
/// peak and the share of the plain signal left in.
pub(super) const WAH_HEEL: f64 = 400.0;
pub(super) const WAH_TOE: f64 = 2000.0;
pub(super) const WAH_Q: f64 = 4.5;
pub(super) const WAH_GAIN: f64 = 2.6;
pub(super) const WAH_DRY: f64 = 0.04;
/// Above this many times its peak the pedal also takes the highs.
pub(super) const WAH_TOP: f64 = 1.5;
/// The open strings in standard tuning, which a scraped string rings with.
pub(super) const SCRAPE_STRING_PITCH: [f64; 6] = [64.0, 59.0, 55.0, 50.0, 45.0, 40.0];
