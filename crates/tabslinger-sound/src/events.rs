//! What the hands do to the strings of one guitar, in seconds from the start of play. The
//! schedule writes these; the instrument plays them.

use crate::AmpSound;

/// Strings of the guitar. String index 0 is the highest string, string 1 in the tab.
pub const STRINGS: usize = 6;

/// The events of one track in time order. Events at the same time keep their order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrackEvents {
    pub events: Vec<Event>,
    /// When the last note is let go. The strings and the room ring on after it.
    pub end: f64,
    /// Where the guitar changes its amp, in time order. Before the first it is the sound the
    /// track is mixed with.
    pub sounds: Vec<SoundChange>,
    /// The guitar's volume knob in time order, 0 silent to 1 full; full without points.
    pub volume: Vec<ControlPoint>,
    /// The wah pedal in time order, 0 heel down to 1 toe down, None switched off; off without
    /// points.
    pub wah: Vec<ControlPoint>,
}

/// Where a control stands at one time. Between two points that have a value it moves in a
/// straight line, else it holds the value of the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlPoint {
    pub at: f64,
    pub value: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundChange {
    pub at: f64,
    pub sound: AmpSound,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub at: f64,
    /// 0 to 5.
    pub string: usize,
    pub kind: EventKind,
}

/// Pitches are MIDI note numbers with fractions: 69.0 is A4, 440 Hz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    /// A new attack. It stops what the string did before, and ends any bend.
    Pick(Pick),
    /// A hammer-on, pull-off or trill note: the sounding string changes pitch without a pick.
    Hammer { pitch: f64, velocity: f64 },
    /// The fretting finger moves along the sounding string to `pitch`, taking `over` seconds.
    Slide { pitch: f64, over: f64 },
    /// The string is pulled to `semitones` away from its fretted pitch in a straight line that
    /// takes `over` seconds. Bends, whammy and vibrato are chains of these.
    Bend { semitones: f64, over: f64 },
    /// How hard the palm presses from now on, 0 to 1.
    Mute { depth: f64 },
    /// The finger lets go: the note stops in about a tenth of a second.
    Release,
    /// The hand lies on the string: it is silent at once.
    Damp,
    /// The edge of the pick is dragged along the winding for `over` seconds, falling in pitch,
    /// or rising with `up`. `pitch` is that of the open string under the pick.
    Scrape {
        up: bool,
        over: f64,
        velocity: f64,
        pitch: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pick {
    pub pitch: f64,
    /// 0 to 1. A plain note at mezzo-forte is 0.75.
    pub velocity: f64,
    /// Palm mute depth: 0 is open, 0.75 a usual palm mute, 1 the tightest.
    pub mute: f64,
    pub style: PickStyle,
    /// A dead note: the fretting hand rests on the string, so it clicks without a clear pitch.
    pub dead: bool,
    pub harmonic: Option<Harmonic>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PickStyle {
    #[default]
    Pick,
    /// The picking hand hammers the fretboard.
    Tap,
    /// The thumb hits the string against the frets.
    Slap,
    /// A finger pulls the string away and lets it snap back.
    Pop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Harmonic {
    /// A finger touches the string at `node`, a fraction of its sounding length from the
    /// bridge (natural, artificial and tapped harmonics). `pitch` stays the fretted pitch.
    Touched { node: f64 },
    /// The thumb brushes the string just after the pick; the high partials sing.
    Pinch,
    /// A pinch that leaves half of the plain note.
    Semi,
    /// The amp makes the note swell into a sustained overtone.
    Feedback,
}
