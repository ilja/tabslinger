//! What the marks are and where each kind stacks.

use crate::draw_item::Bounds;

/// Where a mark stacks: on one side of one staff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Zone {
    AboveStaff,
    BelowStaff,
    AboveTab,
    BelowTab,
}

/// What a mark is. Within a zone, marks stack outward from their staff in this order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarkClass {
    // Above the staff, nearest first.
    Fermata,
    TupletAbove,
    Trill,
    OttavaAbove,
    Text,
    ChordName,
    Rasgueado,
    PlayCount,
    Ending,
    /// Bar numbers, pills, section and tempo marks.
    BarLine,
    /// Segno, Coda, swing and the jump words, over the bar number line.
    Course,
    // Under the staff, nearest first.
    TupletBelow,
    OttavaBelow,
    Dynamic,
    // Above the tab, nearest first.
    PickStroke,
    Attack,
    Harmonic,
    Bend,
    Whammy,
    /// The wedge of a volume swell.
    Swell,
    /// "o", "+" and "wah off".
    Wah,
    Vibrato,
    LetRing,
    PalmMute,
    /// "C VII" with its line.
    Barre,
    /// "rake" over the muted strings, up to the note.
    Rake,
    /// "clean" or "dist.", from where the amp changes.
    Sound,
    // Below the tab.
    Finger,
    // By their notes, never stacked.
    Grace,
    GraceTab,
    Articulation,
    Parentheses,
    LeftFinger,
    Tremolo,
}

impl MarkClass {
    pub(crate) fn zone(self) -> Zone {
        match self {
            MarkClass::Fermata
            | MarkClass::TupletAbove
            | MarkClass::Trill
            | MarkClass::OttavaAbove
            | MarkClass::Text
            | MarkClass::ChordName
            | MarkClass::BarLine
            | MarkClass::Course
            | MarkClass::Rasgueado
            | MarkClass::PlayCount
            | MarkClass::Ending
            | MarkClass::Grace
            | MarkClass::Articulation
            | MarkClass::Parentheses
            | MarkClass::LeftFinger
            | MarkClass::Tremolo => Zone::AboveStaff,
            MarkClass::TupletBelow | MarkClass::OttavaBelow | MarkClass::Dynamic => {
                Zone::BelowStaff
            }
            MarkClass::PickStroke
            | MarkClass::Attack
            | MarkClass::Harmonic
            | MarkClass::Bend
            | MarkClass::Whammy
            | MarkClass::Swell
            | MarkClass::Wah
            | MarkClass::Vibrato
            | MarkClass::LetRing
            | MarkClass::PalmMute
            | MarkClass::Barre
            | MarkClass::Rake
            | MarkClass::Sound
            | MarkClass::GraceTab => Zone::AboveTab,
            MarkClass::Finger => Zone::BelowTab,
        }
    }
}

impl MarkClass {
    /// Its marks of one system share a line; the others stand each next to their own notes.
    pub(super) fn is_aligned(self) -> bool {
        !matches!(
            self,
            MarkClass::Fermata | MarkClass::TupletAbove | MarkClass::TupletBelow
        )
    }
}

/// The room one mark of a system takes, for the tests and for later overlays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkBox {
    pub class: MarkClass,
    /// The bar and beat the mark starts on.
    pub bar: usize,
    pub beat: usize,
    pub bounds: Bounds,
}
