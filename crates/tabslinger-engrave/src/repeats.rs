//! Repeat barlines with their dots, the play count and the ending brackets.

use tabslinger_core::{Address, Endings, MasterBar};

use crate::draw_item::{DrawItem, LineRole, Point, TextRole};
use crate::metrics::{BAR_THICKNESS, BOTTOM, STAFF_BOTTOM, T, TAB_STEP, TOP, string_y};
use crate::stacking::{Mark, MarkClass};
use crate::techniques::line;
use crate::text_width::text_width;

#[cfg(test)]
mod tests;

const THICK: f64 = 0.5;
/// Room between the thick and the thin line, and between the thin line and the dots.
const LINE_GAP: f64 = 0.4;
const DOT_GAP: f64 = 0.16;
const DOT: char = '\u{E044}';
const DOT_WIDTH: f64 = 0.4;
/// From the middle of the thick line to the middle of the thin one.
const THIN_OFFSET: f64 = THICK / 2.0 + LINE_GAP + BAR_THICKNESS / 2.0;
/// From the middle of the thick line to the far edge of the dots.
const REACH: f64 = THIN_OFFSET + BAR_THICKNESS / 2.0 + DOT_GAP + DOT_WIDTH;
/// Room a repeat takes before the columns of its first bar, and after those of its last.
pub(crate) const START_ROOM: f64 = REACH + THICK;
pub(crate) const END_ROOM: f64 = REACH + THICK_SHIFT;
/// How far a repeat's thick line stands left of where a thin barline would.
pub(crate) const THICK_SHIFT: f64 = (THICK - BAR_THICKNESS) / 2.0;

const BRACKET_HEIGHT: f64 = 1.8;
const BRACKET_THICKNESS: f64 = 0.16;
/// Room between a bracket and the barlines beside it.
const BRACKET_INSET: f64 = 0.3;
const NUMBER_SIZE: f64 = 1.3;
const COUNT_SIZE: f64 = 1.4;

/// What a repeat sign paints: its lines, and its dots on each stave.
#[derive(Default)]
pub(crate) struct Sign {
    pub(crate) lines: Vec<DrawItem>,
    pub(crate) staff_dots: Vec<DrawItem>,
    pub(crate) tab_dots: Vec<DrawItem>,
}

/// The barline at `x` between two bars, one of which repeats: `ends` the bar before it,
/// `starts` the bar after it. The thick line stands for the barline.
pub(crate) fn barline(x: f64, ends: bool, starts: bool, address: Option<Address>) -> Sign {
    let mut sign = Sign::default();
    sign.stroke(x, THICK, LineRole::Barline, address);
    if ends {
        sign.side(x, -1.0, address);
    }
    if starts {
        sign.side(x, 1.0, address);
    }
    sign
}

/// A repeat start that stands after a clef, key or meter, its left edge at `left`.
pub(crate) fn start_after_prefix(left: f64, address: Option<Address>) -> Sign {
    let mut sign = Sign::default();
    let x = left + THICK / 2.0;
    sign.stroke(x, THICK, LineRole::Repeat, address);
    sign.side(x, 1.0, address);
    sign
}

impl Sign {
    /// A line over each stave.
    fn stroke(&mut self, x: f64, thickness: f64, role: LineRole, address: Option<Address>) {
        for (top, bottom) in [(T, STAFF_BOTTOM), (TOP, BOTTOM)] {
            self.lines.push(DrawItem::Line {
                from: Point { x, y: top },
                to: Point { x, y: bottom },
                role,
                thickness,
                address,
            });
        }
    }

    /// The thin line and the dots on one side of a thick line at `x`: -1 left, 1 right.
    fn side(&mut self, x: f64, side: f64, address: Option<Address>) {
        self.stroke(
            x + side * THIN_OFFSET,
            BAR_THICKNESS,
            LineRole::Repeat,
            address,
        );
        let far = x + side * REACH;
        let left = far.min(far - side * DOT_WIDTH);
        let dot = |y| DrawItem::Glyph {
            origin: Point { x: left, y },
            codepoint: DOT,
            em: crate::bravura::EM,
            address: None,
        };
        self.staff_dots.extend([T + 1.5, T + 2.5].map(dot));
        self.tab_dots
            .extend([2, 4].map(|string| dot(string_y(string) + TAB_STEP / 2.0)));
    }
}

/// "×3" over the end of a passage that is played more than twice.
pub(crate) fn play_count(bar: usize, end: f64, plays: u8) -> Mark {
    let words = format!("\u{d7}{plays}");
    let width = text_width(TextRole::Tempo, &words, COUNT_SIZE);
    let left = end - width;
    Mark {
        class: MarkClass::PlayCount,
        left,
        right: end,
        height: COUNT_SIZE,
        bar,
        beat: 0,
        draw: Box::new(move |bottom| {
            vec![DrawItem::Text {
                at: Point {
                    x: left,
                    y: bottom - 0.25,
                },
                role: TextRole::Tempo,
                value: words,
                size: COUNT_SIZE,
                address: None,
            }]
        }),
    }
}

/// Where one bar of a system stands: from its left edge to its closing barline.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarSpan {
    pub(crate) bar: usize,
    pub(crate) left: f64,
    pub(crate) right: f64,
}

/// The brackets over the bars of one system: one for each run of bars with the same numbers.
/// A run that goes on over a system break has no hook there, and its numbers in parentheses
/// on the later systems.
pub(crate) fn endings(masters: &[MasterBar], spans: &[BarSpan]) -> Vec<Mark> {
    spans
        .chunk_by(|a, b| masters[a.bar].ending == masters[b.bar].ending)
        .filter(|run| !masters[run[0].bar].ending.is_empty())
        .map(|run| {
            let (first, last) = (run[0], run[run.len() - 1]);
            let numbers = masters[first.bar].ending;
            let same = |bar: Option<usize>| {
                bar.and_then(|bar| masters.get(bar))
                    .is_some_and(|master| master.ending == numbers)
            };
            let goes_on = same(last.bar.checked_add(1));
            bracket(
                first.bar,
                (first.left + BRACKET_INSET, last.right - BRACKET_INSET),
                label(numbers),
                Ends {
                    from_before: same(first.bar.checked_sub(1)),
                    closed: !goes_on && masters[last.bar].repeat_end.is_some(),
                },
            )
        })
        .collect()
}

/// How a bracket begins and ends.
#[derive(Clone, Copy)]
struct Ends {
    from_before: bool,
    closed: bool,
}

fn bracket(bar: usize, (left, right): (f64, f64), label: String, ends: Ends) -> Mark {
    let label = if ends.from_before {
        format!("({label})")
    } else {
        label
    };
    Mark {
        class: MarkClass::Ending,
        left,
        right,
        height: BRACKET_HEIGHT,
        bar,
        beat: 0,
        draw: Box::new(move |bottom| {
            let top = bottom - BRACKET_HEIGHT;
            let stroke = |from, to| line(from, to, BRACKET_THICKNESS, None, None);
            let at = |x, y| Point { x, y };
            let mut items = vec![stroke(at(left, top), at(right, top))];
            if !ends.from_before {
                items.push(stroke(at(left, top), at(left, bottom)));
            }
            if ends.closed {
                items.push(stroke(at(right, top), at(right, bottom)));
            }
            items.push(DrawItem::Text {
                at: at(left + 0.5, top + 1.4),
                role: TextRole::Tempo,
                value: label,
                size: NUMBER_SIZE,
                address: None,
            });
            items
        }),
    }
}

/// "1.", "1.–3." for numbers in a row, or "1., 3.".
fn label(numbers: Endings) -> String {
    let numbers: Vec<u8> = numbers.numbers().collect();
    let runs: Vec<String> = numbers
        .chunk_by(|a, b| a + 1 == *b)
        .map(|run| match run {
            [first, _, .., last] => format!("{first}.\u{2013}{last}."),
            _ => run
                .iter()
                .map(|number| format!("{number}."))
                .collect::<Vec<_>>()
                .join(", "),
        })
        .collect();
    runs.join(", ")
}
