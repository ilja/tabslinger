//! How the schedule turns written marks into playing: its tuning values, in one table.

use tabslinger_core::Dynamic;

/// Seconds between the strings of a strummed chord.
pub const STRUM_STEP_S: f64 = 0.018;
/// Longest part of its beat that an arpeggio may take to reach its last string.
pub const ARPEGGIO_MAX_SHARE: f64 = 0.75;
/// The least time between the strings of an arpeggio, well over a strum's.
pub const ARPEGGIO_LEAST_STEP_S: f64 = 0.028;
/// Seconds before its place that the volume knob or the wah pedal jumps, so that it has
/// arrived when the earliest pick there lands.
pub const PEDAL_LEAD_S: f64 = 0.012;
/// How long before the end of a fade out the strings are damped: ahead of the knob's jump back,
/// which takes a control period more than its lead, while the knob is all but shut.
pub const DAMP_LEAD_S: f64 = PEDAL_LEAD_S + 0.002;
/// Seconds between the strings of one rasgueado stroke, a fast flick of one finger.
pub const RASGUEADO_STEP_S: f64 = 0.008;
/// Longest part of a note's time that a strum may take to reach its last string.
pub const STRUM_MAX_SHARE: f64 = 0.5;
/// Longest part of a beat that its grace notes may take.
pub const GRACE_MAX_SHARE: f64 = 0.5;
/// Times its written length that a beat with a fermata lasts.
pub const FERMATA_STRETCH: f64 = 1.75;
/// Velocity of each dynamic, ppp to fff. A plain note is mf.
pub const DYNAMIC_VELOCITY: [(Dynamic, f64); 8] = [
    (Dynamic::Ppp, 0.2),
    (Dynamic::Pp, 0.32),
    (Dynamic::P, 0.45),
    (Dynamic::Mp, 0.6),
    (Dynamic::Mf, 0.75),
    (Dynamic::F, 0.85),
    (Dynamic::Ff, 0.93),
    (Dynamic::Fff, 1.0),
];
/// Dynamic steps a hairpin moves when no dynamic ends it.
pub const HAIRPIN_STEPS: f64 = 2.0;
/// Velocity an accent adds.
pub const ACCENT_BOOST: f64 = 0.12;
/// Velocity a heavy accent adds.
pub const HEAVY_ACCENT_BOOST: f64 = 0.22;
/// Velocity of a ghost note, as a part of a plain one.
pub const GHOST_SCALE: f64 = 0.55;
/// Velocity of a hammered or pulled note, as a part of a picked one.
pub const HAMMER_SCALE: f64 = 0.9;
/// Velocity of an up stroke, as a part of a down stroke or an unmarked pick.
pub const UP_STROKE_SCALE: f64 = 0.92;
/// Velocity of the hammers of a trill, as a part of the picked note.
pub const TRILL_SCALE: f64 = 0.85;
/// Velocity of a grace note, as a part of its beat.
pub const GRACE_SCALE: f64 = 0.9;
/// Seconds between the strings of a rake.
pub const RAKE_STEP_S: f64 = 0.028;
/// Longest part of the beat before that a rake may take.
pub const RAKE_MAX_SHARE: f64 = 0.5;
/// Velocity of the first and the last muted pick of a rake, as parts of the note's.
pub const RAKE_FIRST_SCALE: f64 = 0.25;
pub const RAKE_LAST_SCALE: f64 = 0.45;
/// Palm mute depth, 0 (open) to 1 (tightest).
pub const PALM_MUTE_DEPTH: f64 = 0.75;
/// Part of its length that a staccato note sounds.
pub const STACCATO_SHARE: f64 = 0.5;
/// Seconds of the glide of a shift or legato slide.
pub const SLIDE_GLIDE_S: f64 = 0.12;
/// Seconds of a slide into a note.
pub const SLIDE_IN_S: f64 = 0.08;
/// Seconds of a slide out of a note.
pub const SLIDE_OUT_S: f64 = 0.15;
/// Longest part of a note that a slide may take.
pub const SLIDE_MAX_SHARE: f64 = 0.5;
/// Frets a slide into a note starts from.
pub const SLIDE_IN_FRETS: u8 = 3;
/// Frets a slide out of a note travels.
pub const SLIDE_OUT_FRETS: u8 = 5;
/// Vibrato cycles per second.
pub const VIBRATO_HZ: f64 = 5.2;
/// Semitones above the note at the top of a slight vibrato.
pub const VIBRATO_SLIGHT: f64 = 0.3;
/// Semitones above the note at the top of a wide vibrato.
pub const VIBRATO_WIDE: f64 = 1.0;
/// Seconds from the start of a note to the start of its vibrato.
pub const VIBRATO_DELAY_S: f64 = 0.12;
/// Longest part of a note before its vibrato starts.
pub const VIBRATO_DELAY_SHARE: f64 = 0.2;
/// Seconds in which a vibrato grows to its full depth.
pub const VIBRATO_FADE_S: f64 = 0.12;
/// Straight bend segments per vibrato cycle.
pub const VIBRATO_STEPS: f64 = 8.0;
