//! The drawing list: what a system paints, in order.

use tabslinger_core::Address;

/// A point in a system, in staff spaces: x from the paper's left edge, y from the top of the
/// system's row, growing right and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// What a piece of text is. A fret is anchored at the centre of its baseline, a bar number at
/// the left end of its baseline.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextRole {
    Fret,
    BarNumber,
}

/// What a line is. Its end points lie on its centre line. Staff, string and ledger lines are
/// horizontal; barlines and stems are vertical.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineRole {
    String,
    Barline,
    Staff,
    Ledger,
    Stem,
}

/// One paint operation. Items paint in list order, so a later item covers an earlier one.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawItem {
    /// A music-font symbol; `origin` is the pen position on the baseline, `em` the font size.
    Glyph {
        origin: Point,
        codepoint: char,
        em: f64,
        address: Option<Address>,
    },
    Text {
        at: Point,
        role: TextRole,
        value: String,
        size: f64,
        address: Option<Address>,
    },
    Line {
        from: Point,
        to: Point,
        role: LineRole,
        thickness: f64,
        address: Option<Address>,
    },
    /// A paper-coloured box that hides the string line behind a fret number; `at` is its top
    /// left corner.
    Rect {
        at: Point,
        width: f64,
        height: f64,
        address: Option<Address>,
    },
    /// A filled beam: upper left, upper right, lower right, lower left corner.
    Beam {
        corners: [Point; 4],
        address: Option<Address>,
    },
}
