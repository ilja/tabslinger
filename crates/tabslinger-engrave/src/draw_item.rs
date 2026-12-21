//! The drawing list: what a system paints, in order.

use tabslinger_core::Address;

/// A point in a system, in staff spaces: x from the paper's left edge, y from the top of the
/// system's row, growing right and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// An axis-aligned box: top-left corner and size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub at: Point,
    pub width: f64,
    pub height: f64,
}

/// How a bar fills its meter, as its pill shows it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PillTone {
    Full,
    Short,
    Long,
}

/// What a piece of text is. A fret and a section letter are anchored at the centre of their
/// baseline, the others at the left end of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextRole {
    Fret,
    BarNumber,
    SectionLetter,
    SectionName,
    /// The "= 96" after a tempo mark's note glyph.
    Tempo,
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
    /// A tie in the notation staff: a closed polygon to fill, outer curve left to right then
    /// inner curve right to left. Address: the tied (second) note.
    Tie {
        outline: Vec<Point>,
        address: Option<Address>,
    },
    /// The time a short bar is missing: dashed boxes over both staves and a faint rest glyph
    /// for the first rest Space would write. `bar` is the zero-based bar index.
    GhostRest {
        origin: Point,
        codepoint: char,
        em: f64,
        staff: Bounds,
        tab: Bounds,
        bar: usize,
    },
    /// The outlined box around a section letter; `at` is its top left corner.
    SectionBox {
        at: Point,
        width: f64,
        height: f64,
        bar: usize,
    },
    /// The bar length pill: rounded box at `at` (top left), `width` wide, `PILL_HEIGHT` high.
    /// `label` is "4/4" (full), "−1/8" (U+2212) or "+1/16".
    BarPill {
        at: Point,
        width: f64,
        tone: PillTone,
        label: String,
        bar: usize,
    },
}
