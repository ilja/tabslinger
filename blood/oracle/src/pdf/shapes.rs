//! Text as `rustybuzz` and `unicode-bidi` see it, one case on a line, for `blood/pdf-check`.

use std::fmt::Write;
use std::ops::Range;

use rustybuzz::{Direction, Face, UnicodeBuffer};
use unicode_bidi::BidiInfo;

/// What the glyphs of a line are: `glyph advance x y from to`, in units of the font.
pub fn glyphs(face: &Face, text: &str, backwards: bool) -> String {
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.set_direction(if backwards {
        Direction::RightToLeft
    } else {
        Direction::LeftToRight
    });
    let shaped = rustybuzz::shape(face, &[], buffer);
    let infos = shaped.glyph_infos();
    let end = |start: u32| {
        let later = infos.iter().map(|info| info.cluster);
        let next = later.filter(|&other| other > start).min();
        next.unwrap_or(text.len() as u32)
    };
    let mut line = String::new();
    for (info, place) in infos.iter().zip(shaped.glyph_positions()) {
        if !line.is_empty() {
            line.push(';');
        }
        let (start, end) = (info.cluster, end(info.cluster));
        let (advance, x, y) = (place.x_advance, place.x_offset, place.y_offset);
        write!(line, "{} {advance} {x} {y} {start} {end}", info.glyph_id).expect("a string");
    }
    line
}

/// The runs of a line from left to right: `from to backwards`.
pub fn visual_runs(text: &str) -> String {
    let bidi = BidiInfo::new(text, None);
    let Some(line) = bidi.paragraphs.first() else {
        return String::new();
    };
    let (levels, runs) = bidi.visual_runs(line, line.range.clone());
    let run = |run: &Range<usize>| {
        let backwards = u8::from(levels[run.start].is_rtl());
        format!("{} {} {backwards}", run.start, run.end)
    };
    runs.iter().map(run).collect::<Vec<_>>().join(";")
}

/// Random numbers that are the same on every run.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn below(&mut self, limit: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 33) as usize) % limit
    }

    pub fn text(&mut self, letters: &[char], longest: usize) -> String {
        let length = 1 + self.below(longest);
        (0..length)
            .map(|_| letters[self.below(letters.len())])
            .collect()
    }
}
