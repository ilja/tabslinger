//! The open-string pitches of a six-string guitar.

/// Open-string MIDI pitches, from string 1 (the highest, drawn on top) to string 6.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tuning {
    pub open_midi: [u8; 6],
}

impl Tuning {
    /// E A D G B E, listed here from the high e down.
    pub const STANDARD: Self = Self {
        open_midi: [64, 59, 55, 50, 45, 40],
    };
}
