//! The signs that steer the song, in a row over the bar number lines: Segno, Coda and the swing
//! sign at the start of a bar, To Coda, Fine, D.C. and D.S. right-aligned at its end.

use tabslinger_core::{EndSign, MasterBar, Sign, StartSign, Swing};

use crate::draw_item::{DrawItem, Point, TextRole};
use crate::repeats::BarSpan;
use crate::stacking::{Mark, MarkClass};
use crate::techniques::line;
use crate::text_width::text_width;

#[cfg(test)]
mod tests;

/// Room a sign keeps from the barline it stands at, and between two signs of one bar.
const INSET: f64 = 0.3;
const GAP: f64 = 1.0;
const WORD_SIZE: f64 = 1.5;
/// Sizes of the two target signs, and their ink at those sizes as `(width, above, below)` of
/// the pen.
const SEGNO_EM: f64 = 3.2;
const SEGNO_INK: (f64, f64, f64) = (1.76, 2.43, 0.09);
const CODA_EM: f64 = 2.8;
const CODA_INK: (f64, f64, f64) = (2.68, 2.51, 0.44);

/// Size of the little notes of the swing sign.
const NOTE_EM: f64 = 2.2;
/// The notes' stem tops above their baseline and their heads below it.
const STEM_TOP: f64 = 1.51;
const HEAD_BELOW: f64 = 0.31;
const BEAM: f64 = 0.28;
const BEAM_STEP: f64 = 0.45;
const BRACKET_LINE: f64 = 0.12;
const EQUALS_SIZE: f64 = 1.4;
const THREE_SIZE: f64 = 1.1;
/// From the baseline up to the top of the "3".
const SIGN_TOP: f64 = STEM_TOP + 1.3;
/// Width of the whole swing sign, and where its parts stand.
const SWING_WIDTH: f64 = 6.4;
const SECOND_NOTE: f64 = 1.35;
const EQUALS_AT: f64 = 2.45;
const LONG_AT: f64 = 3.75;
const SHORT_AT: f64 = 5.1;

/// The swing a bar's sign announces: where the feel differs from the bar before.
fn swing_change(masters: &[MasterBar], bar: usize) -> Option<Swing> {
    let before = bar
        .checked_sub(1)
        .map_or(Swing::Straight, |before| masters[before].swing);
    (masters[bar].swing != before).then_some(masters[bar].swing)
}

/// What stands at the start of a bar, left to right.
#[derive(Clone, Copy)]
enum Opening {
    Target(StartSign),
    Swing(Swing),
}

impl Opening {
    fn width(self) -> f64 {
        match self {
            Self::Target(StartSign::Segno) => SEGNO_INK.0,
            Self::Target(StartSign::Coda) => CODA_INK.0,
            Self::Swing(Swing::Straight) => word_width("Straight"),
            Self::Swing(_) => SWING_WIDTH,
        }
    }

    fn height(self) -> f64 {
        match self {
            Self::Target(StartSign::Segno) => SEGNO_INK.1 + SEGNO_INK.2,
            Self::Target(StartSign::Coda) => CODA_INK.1 + CODA_INK.2,
            Self::Swing(Swing::Straight) => WORD_SIZE,
            Self::Swing(_) => SIGN_TOP + HEAD_BELOW,
        }
    }

    /// Its items with the left edge at `x`, standing on `bottom`.
    fn draw(self, x: f64, bottom: f64) -> Vec<DrawItem> {
        match self {
            Self::Target(StartSign::Segno) => {
                vec![glyph('\u{E047}', x, bottom - SEGNO_INK.2, SEGNO_EM)]
            }
            Self::Target(StartSign::Coda) => {
                vec![glyph('\u{E048}', x, bottom - CODA_INK.2, CODA_EM)]
            }
            Self::Swing(Swing::Straight) => vec![words("Straight", x, bottom)],
            Self::Swing(swing) => swing_sign(swing, x, bottom - HEAD_BELOW),
        }
    }
}

fn openings(masters: &[MasterBar], bar: usize) -> Vec<Opening> {
    let target = masters[bar].start_sign.map(Opening::Target);
    let swing = swing_change(masters, bar).map(Opening::Swing);
    target.into_iter().chain(swing).collect()
}

fn opening_width(openings: &[Opening]) -> f64 {
    let gaps = GAP * openings.len().saturating_sub(1) as f64;
    openings.iter().map(|opening| opening.width()).sum::<f64>() + gaps
}

fn closing(master: &MasterBar) -> Option<String> {
    master
        .end_sign
        .map(|sign: EndSign| Sign::from(sign).to_string())
}

/// The narrowest bar that keeps the signs of its two ends apart.
pub(crate) fn course_room(masters: &[MasterBar], bar: usize) -> f64 {
    let openings = openings(masters, bar);
    let start = if openings.is_empty() {
        0.0
    } else {
        opening_width(&openings) + 2.0 * INSET
    };
    let end = closing(&masters[bar]).map_or(0.0, |text| word_width(&text) + 2.0 * INSET);
    start + end
}

/// The marks of the signs of the bars of one system.
pub(crate) fn marks(masters: &[MasterBar], spans: &[BarSpan]) -> Vec<Mark> {
    let mut marks = Vec::new();
    for span in spans {
        let openings = openings(masters, span.bar);
        if !openings.is_empty() {
            marks.push(opening_mark(span, openings));
        }
        if let Some(text) = closing(&masters[span.bar]) {
            marks.push(closing_mark(span, text));
        }
    }
    marks
}

fn opening_mark(span: &BarSpan, openings: Vec<Opening>) -> Mark {
    let left = span.left + INSET;
    let height = openings
        .iter()
        .map(|opening| opening.height())
        .fold(0.0, f64::max);
    Mark {
        class: MarkClass::Course,
        left,
        right: left + opening_width(&openings),
        height,
        bar: span.bar,
        beat: 0,
        draw: Box::new(move |bottom| {
            let mut x = left;
            let mut items = Vec::new();
            for opening in openings {
                items.extend(opening.draw(x, bottom));
                x += opening.width() + GAP;
            }
            items
        }),
    }
}

fn closing_mark(span: &BarSpan, text: String) -> Mark {
    let right = span.right - INSET;
    let left = right - word_width(&text);
    Mark {
        class: MarkClass::Course,
        left,
        right,
        height: WORD_SIZE,
        bar: span.bar,
        beat: 0,
        draw: Box::new(move |bottom| vec![words(&text, left, bottom)]),
    }
}

fn word_width(text: &str) -> f64 {
    text_width(TextRole::BoldItalic, text, WORD_SIZE)
}

/// Words whose box ends at `bottom`.
fn words(text: &str, x: f64, bottom: f64) -> DrawItem {
    DrawItem::Text {
        at: Point {
            x,
            y: bottom - 0.22 * WORD_SIZE,
        },
        role: TextRole::BoldItalic,
        value: text.to_string(),
        size: WORD_SIZE,
        address: None,
    }
}

fn glyph(codepoint: char, x: f64, y: f64, em: f64) -> DrawItem {
    DrawItem::Glyph {
        origin: Point { x, y },
        codepoint,
        em,
        address: None,
    }
}

/// Two equal notes on a beam, "=", and a long and a short note under a "3": eighths as quarter
/// and eighth, sixteenths as eighth and sixteenth.
fn swing_sign(swing: Swing, x: f64, baseline: f64) -> Vec<DrawItem> {
    let sixteenths = swing == Swing::Sixteenths;
    let (long, short) = if sixteenths {
        ('\u{ECA7}', '\u{ECA9}')
    } else {
        ('\u{ECA5}', '\u{ECA7}')
    };
    let top = baseline - STEM_TOP;
    let note = |codepoint, at: f64| glyph(codepoint, x + at, baseline, NOTE_EM);
    let beam = |y: f64| {
        let (from, to) = (x + 0.67, x + SECOND_NOTE + 0.73);
        DrawItem::Polygon {
            points: vec![
                Point { x: from, y },
                Point { x: to, y },
                Point { x: to, y: y + BEAM },
                Point {
                    x: from,
                    y: y + BEAM,
                },
            ],
            address: None,
        }
    };
    let text = |value: &str, at: f64, y: f64, size: f64| DrawItem::Text {
        at: Point { x: x + at, y },
        role: TextRole::Tempo,
        value: value.to_string(),
        size,
        address: None,
    };
    let mut items = vec![
        note('\u{ECA5}', 0.0),
        note('\u{ECA5}', SECOND_NOTE),
        beam(top),
    ];
    if sixteenths {
        items.push(beam(top + BEAM_STEP));
    }
    items.push(text("=", EQUALS_AT, baseline - 0.25, EQUALS_SIZE));
    items.extend([note(long, LONG_AT), note(short, SHORT_AT)]);
    // The bracket of the triplet, open around its "3".
    let bracket = top - 0.45;
    let (from, to) = (x + LONG_AT, x + SWING_WIDTH - BRACKET_LINE);
    let middle = (from + to) / 2.0;
    let point = |x, y| Point { x, y };
    for (start, end) in [
        (point(from, bracket + 0.3), point(from, bracket)),
        (point(from, bracket), point(middle - 0.55, bracket)),
        (point(middle + 0.55, bracket), point(to, bracket)),
        (point(to, bracket), point(to, bracket + 0.3)),
    ] {
        items.push(line(start, end, BRACKET_LINE, None, None));
    }
    items.push(text("3", middle - x - 0.3, bracket + 0.4, THREE_SIZE));
    items
}
