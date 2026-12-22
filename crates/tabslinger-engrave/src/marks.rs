//! The marks on the bar number line: section starts and tempo changes.

use tabslinger_core::MasterBar;

use crate::bravura;
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::metrics::{BAR_NUMBER_Y, NUMBER_SIZE};
use crate::text_width::text_width;

/// Side of the box around a section letter.
const BOX_SIZE: f64 = 2.25;
/// Top of the box; the bar pill has the same top.
const BOX_TOP: f64 = -0.125;
const LETTER_SIZE: f64 = 1.4375;
const NAME_SIZE: f64 = 1.625;
/// Room between the box and the name.
const NAME_GAP: f64 = 0.75;
/// Estimated width of one character of a name, in staff spaces.
const NAME_CHAR_WIDTH: f64 = 0.8;
/// Room between the name and the bar number.
const NUMBER_GAP: f64 = 1.25;
/// A longer name is cut to this many characters.
const NAME_CHARS: usize = 24;
/// Size of the metronome note, and the room up to the text after it.
const NOTE_EM: f64 = 2.5;
const NOTE_ADVANCE: f64 = 1.25;

/// One section start as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SectionMark {
    letter: String,
    name: String,
}

impl SectionMark {
    /// The width it takes in front of the bar number.
    pub(crate) fn width(&self) -> f64 {
        let counted = NAME_CHAR_WIDTH * self.name.chars().count() as f64;
        let wide = text_width(TextRole::SectionName, &self.name, NAME_SIZE);
        BOX_SIZE + NAME_GAP + counted.max(wide) + NUMBER_GAP
    }

    /// The boxed letter and the name, with the box's left edge at `x`.
    pub(crate) fn draw(&self, bar: usize, x: f64) -> [DrawItem; 3] {
        let text = |x: f64, role, value: &str, size| DrawItem::Text {
            at: Point { x, y: BAR_NUMBER_Y },
            role,
            value: value.to_string(),
            size,
            address: None,
        };
        [
            DrawItem::SectionBox {
                at: Point { x, y: BOX_TOP },
                width: BOX_SIZE,
                height: BOX_SIZE,
                bar,
            },
            text(
                x + BOX_SIZE / 2.0,
                TextRole::SectionLetter,
                &self.letter,
                LETTER_SIZE,
            ),
            text(
                x + BOX_SIZE + NAME_GAP,
                TextRole::SectionName,
                &self.name,
                NAME_SIZE,
            ),
        ]
    }
}

/// Every bar's section mark: the sections are lettered A, B, C ... in order.
pub(crate) fn section_marks(bars: &[MasterBar]) -> Vec<Option<SectionMark>> {
    let mut count = 0;
    bars.iter()
        .map(|bar| {
            let name = bar.section.as_ref()?;
            let mark = SectionMark {
                letter: letter(count),
                name: shortened(name),
            };
            count += 1;
            Some(mark)
        })
        .collect()
}

/// "A" to "Z", then "AA", "AB" and so on.
fn letter(index: usize) -> String {
    let last = char::from(b'A' + (index % 26) as u8);
    match (index / 26).checked_sub(1) {
        Some(before) => format!("{}{last}", letter(before)),
        None => last.to_string(),
    }
}

fn shortened(name: &str) -> String {
    if name.chars().count() <= NAME_CHARS {
        return name.to_string();
    }
    let start: String = name.chars().take(NAME_CHARS - 1).collect();
    format!("{start}\u{2026}")
}

/// The tempo of bar `bar` when it differs from the bar before. Bar 1's is in the title block.
pub(crate) fn tempo_change(bars: &[MasterBar], bar: usize) -> Option<u16> {
    let before = bars.get(bar.checked_sub(1)?)?.tempo_bpm;
    let tempo = bars[bar].tempo_bpm;
    (tempo != before).then_some(tempo)
}

/// A quarter note and "= bpm", with the note's left edge at `x`.
pub(crate) fn tempo_mark(x: f64, bpm: u16) -> [DrawItem; 2] {
    [
        DrawItem::Glyph {
            origin: Point { x, y: BAR_NUMBER_Y },
            codepoint: bravura::METRONOME_QUARTER,
            em: NOTE_EM,
            address: None,
        },
        DrawItem::Text {
            at: Point {
                x: x + NOTE_ADVANCE,
                y: BAR_NUMBER_Y,
            },
            role: TextRole::Tempo,
            value: format!("= {bpm}"),
            size: NUMBER_SIZE,
            address: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use tabslinger_core::{Key, TimeSignature};

    use super::*;

    fn bar(tempo_bpm: u16, section: Option<&str>) -> MasterBar {
        MasterBar {
            meter: TimeSignature::COMMON,
            key: Key::C_MAJOR,
            tempo_bpm,
            section: section.map(String::from),
            repeat_start: false,
            repeat_end: None,
            ending: Default::default(),
            swing: Default::default(),
            start_sign: None,
            end_sign: None,
        }
    }

    #[test]
    fn sections_are_lettered_in_order() {
        let bars = [
            bar(96, Some("Intro")),
            bar(96, None),
            bar(96, Some("A name much longer than the line has room for")),
        ];
        let marks = section_marks(&bars);
        assert_eq!(marks[1], None);
        let second = marks[2].as_ref().unwrap();
        assert_eq!(second.letter, "B");
        assert_eq!(second.name, "A name much longer than\u{2026}");
        assert_eq!([letter(25), letter(26), letter(51)], ["Z", "AA", "AZ"]);
    }

    #[test]
    fn a_tempo_is_marked_only_where_it_changes_after_bar_one() {
        let bars = [bar(96, None), bar(96, None), bar(112, None), bar(112, None)];
        let marked: Vec<Option<u16>> = (0..4).map(|index| tempo_change(&bars, index)).collect();
        assert_eq!(marked, [None, None, Some(112), None]);
    }
}
