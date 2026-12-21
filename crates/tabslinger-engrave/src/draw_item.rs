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
    /// The first voice has no beats yet: only the meter shows.
    Empty,
}

/// What a piece of text is. A fret, a section letter and a label are anchored at the centre
/// of their baseline, the others at the left end of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextRole {
    Fret,
    BarNumber,
    SectionLetter,
    SectionName,
    /// The "= 96" after a tempo mark's note glyph.
    Tempo,
    /// A short bold sans letter: "H", "P", "T" or a picking finger.
    Label,
    /// Serif italic words: "sl.", "let ring", "N.H.".
    Italic,
    /// Serif bold italic words: "P.M.", the size of a bend.
    BoldItalic,
    /// Serif bold upright words: a chord name.
    Chord,
}

/// What a line is. Its end points lie on its centre line. Staff, string and ledger lines are
/// horizontal; barlines and stems are vertical.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LineRole {
    String,
    Barline,
    /// The other lines of a repeat sign, which bound no bar.
    Repeat,
    Staff,
    Ledger,
    Stem,
}

/// One piece of a stroked path, from where the piece before ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Line(Point),
    /// Control point, end.
    Quad(Point, Point),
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
    /// A filled polygon: a tie, a slur, an arrow head or a bracket. A tie's outline runs
    /// along the outer curve left to right, then back along the inner one. Address: the note
    /// the shape belongs to; a tie belongs to its second note.
    Polygon {
        points: Vec<Point>,
        address: Option<Address>,
    },
    /// An open path, stroked with round caps and joins. `dash` is the length of a dash and of
    /// the gap after it; None draws a solid line.
    Stroke {
        start: Point,
        segments: Vec<Segment>,
        thickness: f64,
        dash: Option<(f64, f64)>,
        address: Option<Address>,
    },
    /// The time a short voice is missing: a dashed box on the staff, one on the tab for a
    /// voice alone, and a faint rest glyph for the first rest Space would write. `bar` and
    /// `voice` are zero-based.
    GhostRest {
        origin: Point,
        codepoint: char,
        em: f64,
        staff: Bounds,
        tab: Option<Bounds>,
        bar: usize,
        voice: usize,
    },
    /// The whole-bar rest of a bar without beats, drawn faintly. `bar` and `voice` are
    /// zero-based.
    BarRest {
        origin: Point,
        codepoint: char,
        em: f64,
        bar: usize,
        voice: usize,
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
        voice: usize,
    },
}

impl DrawItem {
    /// The voice of the beat or note the item belongs to; None for what every voice shares.
    pub fn voice(&self) -> Option<usize> {
        match self {
            DrawItem::Glyph { address, .. }
            | DrawItem::Text { address, .. }
            | DrawItem::Line { address, .. }
            | DrawItem::Rect { address, .. }
            | DrawItem::Beam { address, .. }
            | DrawItem::Polygon { address, .. }
            | DrawItem::Stroke { address, .. } => address.map(|address| address.voice),
            DrawItem::GhostRest { voice, .. }
            | DrawItem::BarRest { voice, .. }
            | DrawItem::BarPill { voice, .. } => Some(*voice),
            DrawItem::SectionBox { .. } => None,
        }
    }

    /// Name the track the item's address is in.
    pub(crate) fn set_track(&mut self, track: usize) {
        match self {
            DrawItem::Glyph { address, .. }
            | DrawItem::Text { address, .. }
            | DrawItem::Line { address, .. }
            | DrawItem::Rect { address, .. }
            | DrawItem::Beam { address, .. }
            | DrawItem::Polygon { address, .. }
            | DrawItem::Stroke { address, .. } => {
                if let Some(address) = address {
                    address.track = track;
                }
            }
            DrawItem::GhostRest { .. }
            | DrawItem::BarRest { .. }
            | DrawItem::SectionBox { .. }
            | DrawItem::BarPill { .. } => {}
        }
    }

    /// Move everything the item paints.
    pub(crate) fn shift(&mut self, dx: f64, dy: f64) {
        let shift = |point: &mut Point| {
            point.x += dx;
            point.y += dy;
        };
        match self {
            DrawItem::Glyph { origin, .. } | DrawItem::BarRest { origin, .. } => shift(origin),
            DrawItem::Text { at, .. }
            | DrawItem::Rect { at, .. }
            | DrawItem::SectionBox { at, .. }
            | DrawItem::BarPill { at, .. } => shift(at),
            DrawItem::Line { from, to, .. } => {
                shift(from);
                shift(to);
            }
            DrawItem::Beam { corners, .. } => corners.iter_mut().for_each(shift),
            DrawItem::Polygon { points, .. } => points.iter_mut().for_each(shift),
            DrawItem::Stroke {
                start, segments, ..
            } => {
                shift(start);
                for segment in segments {
                    match segment {
                        Segment::Line(end) => shift(end),
                        Segment::Quad(control, end) => [control, end].into_iter().for_each(shift),
                    }
                }
            }
            DrawItem::GhostRest {
                origin, staff, tab, ..
            } => [
                Some(origin),
                Some(&mut staff.at),
                tab.as_mut().map(|tab| &mut tab.at),
            ]
            .into_iter()
            .flatten()
            .for_each(shift),
        }
    }
}
