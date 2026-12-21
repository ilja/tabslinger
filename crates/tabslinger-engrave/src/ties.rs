//! Ties between notes on the same string and fret.

use std::ops::Range;

use tabslinger_core::{Address, Bar, tie_source};

use crate::draw_item::{DrawItem, Point};
use crate::notation::{HeadLayout, PreparedBar, PreparedBeat};
use crate::score_layout::BeatColumn;

/// What the ties of one system are drawn from.
pub(crate) struct Ties<'a> {
    pub(crate) bars: &'a [Bar],
    pub(crate) prepared: &'a [PreparedBar],
    pub(crate) range: Range<usize>,
    pub(crate) columns: &'a [BeatColumn],
    pub(crate) right: f64,
}

/// The tie items of one system, in bar, voice and beat order.
pub(crate) fn tie_items(system: &Ties<'_>) -> Vec<DrawItem> {
    let mut items = Vec::new();
    for bar in system.range.clone() {
        let Some(prepared) = system.prepared.get(bar) else {
            continue;
        };
        for voice in prepared.voices.iter().map(|voice| voice.voice) {
            let beats = &system.bars[bar].voices[voice].beats;
            for (beat, data) in beats.iter().enumerate() {
                for note in data.content.notes() {
                    let address = Address {
                        track: 0,
                        bar,
                        voice,
                        beat,
                        string: Some(note.string),
                    };
                    if note.tied {
                        items.extend(system.tie_into(address));
                    }
                    items.extend(system.stub_from(address));
                }
            }
        }
    }
    items
}

/// A note's beat and head.
type Found<'a> = (&'a PreparedBeat, &'a HeadLayout);

impl Ties<'_> {
    /// The tie into a tied note, either spanning in-system or as the target stub.
    fn tie_into(&self, target: Address) -> Option<DrawItem> {
        let source = tie_source(self.bars, target)?;
        let found = self.head_at(target)?;
        let c = self.centre(target, found.1)?;
        let x0 = if self.range.contains(&source.bar) {
            self.centre(source, self.head_at(source)?.1)? + 0.7
        } else {
            c - 0.7 - 3.0
        };
        Some(tie_item(x0, c - 0.7, found.1.y, side(found), target))
    }

    /// The stub in the source's system when the tied note is on a later system.
    fn stub_from(&self, source: Address) -> Option<DrawItem> {
        let target = self.next_position(source)?;
        if target.bar < self.range.end {
            return None;
        }
        let tied = self.note_at(target)?.tied;
        if !tied || tie_source(self.bars, target) != Some(source) {
            return None;
        }
        let found = self.head_at(target)?;
        let x0 = self.centre(source, self.head_at(source)?.1)? + 0.7;
        let x2 = (x0 + 3.0).min(self.right);
        Some(tie_item(x0, x2, found.1.y, side(found), target))
    }

    /// The same string in the beat right after `at` in its voice.
    fn next_position(&self, at: Address) -> Option<Address> {
        let beats = &self.bars.get(at.bar)?.voices.get(at.voice)?.beats;
        if at.beat + 1 < beats.len() {
            return Some(Address {
                beat: at.beat + 1,
                ..at
            });
        }
        let next = self.bars.get(at.bar + 1)?.voices.get(at.voice)?;
        (!next.beats.is_empty()).then_some(Address {
            bar: at.bar + 1,
            beat: 0,
            ..at
        })
    }

    fn note_at(&self, at: Address) -> Option<tabslinger_core::Note> {
        let beats = &self.bars.get(at.bar)?.voices.get(at.voice)?.beats;
        let mut notes = beats.get(at.beat)?.content.notes();
        notes.find(|note| Some(note.string) == at.string)
    }

    fn head_at(&self, at: Address) -> Option<Found<'_>> {
        let beat = self.prepared.get(at.bar)?.beat(at.voice, at.beat)?;
        let head = beat
            .heads
            .iter()
            .find(|head| Some(head.string) == at.string)?;
        Some((beat, head))
    }

    /// The x of the middle of a head.
    fn centre(&self, at: Address, head: &HeadLayout) -> Option<f64> {
        let column = self.columns.iter().find(|column| {
            (column.bar, column.voice, column.beat) == (at.bar, at.voice, at.beat)
        })?;
        Some(column.x + head.pen_x + head.glyph.glyph.ink_width / 2.0)
    }
}

/// -1 for a tie over its heads: the voice's side, or away from the middle of the staff.
fn side((beat, head): Found<'_>) -> f64 {
    match beat.side {
        Some(side) => side.q(),
        None if head.step <= 4 => -1.0,
        None => 1.0,
    }
}

/// One filled tie outline with 26 points.
fn tie_item(x0: f64, x2: f64, y: f64, side: f64, address: Address) -> DrawItem {
    let mid = (x0 + x2) / 2.0;
    let y0 = y + 0.6 * side;
    let h = (0.12 * (x2 - x0)).clamp(0.5, 1.2);
    let outer = (mid, y0 + side * 2.0 * h);
    let inner = (mid, y0 + side * (2.0 * h - 0.4));
    let mut outline = Vec::with_capacity(26);
    for k in 0..=12 {
        outline.push(bezier(x0, y0, outer, x2, k as f64 / 12.0));
    }
    for k in (0..=12).rev() {
        outline.push(bezier(x0, y0, inner, x2, k as f64 / 12.0));
    }
    DrawItem::Polygon {
        points: outline,
        address: Some(address),
    }
}

fn bezier(x0: f64, y0: f64, control: (f64, f64), x2: f64, t: f64) -> Point {
    let u = 1.0 - t;
    Point {
        x: u * u * x0 + 2.0 * u * t * control.0 + t * t * x2,
        y: u * u * y0 + 2.0 * u * t * control.1 + t * t * y0,
    }
}

#[cfg(test)]
mod tests {
    use crate::{DrawItem, LayoutOptions, LineRole, layout_score};
    use tabslinger_core::{Address, Bar, Beat, BeatContent, Duration, Fret, Note, Song, Voice};

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn song_with_bars(bars: Vec<Bar>) -> Song {
        crate::test_song::song(bars)
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            voices: vec![Voice { beats }],
        }
    }

    fn note_beat(denominator: i64, string: u8, fret: u8, tied: bool) -> Beat {
        let mut note = Note::new(string, Fret::Number(fret));
        note.tied = tied;
        Beat {
            duration: Duration::plain(denominator),
            content: BeatContent::Notes {
                first: note,
                others: Vec::new(),
            },
            marks: Default::default(),
        }
    }

    fn rest_beat(denominator: i64) -> Beat {
        Beat {
            duration: Duration::plain(denominator),
            content: BeatContent::Rest,
            marks: Default::default(),
        }
    }

    fn target_address(bar: usize, beat: usize, string: u8) -> Address {
        Address {
            track: 0,
            bar,
            voice: 0,
            beat,
            string: Some(string),
        }
    }

    fn ties(items: &[DrawItem]) -> Vec<(&[crate::Point], Address)> {
        items
            .iter()
            .filter_map(|item| match item {
                DrawItem::Polygon {
                    points: outline,
                    address,
                } => Some((outline.as_slice(), (*address).expect("tie has an address"))),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_tied_repeated_note_draws_one_curve_above_a_high_head() {
        let song = song_with_bars(vec![bar(vec![
            note_beat(4, 3, 9, false),
            note_beat(4, 3, 9, true),
            rest_beat(2),
        ])]);
        let layout = layout_score(&song, LayoutOptions::default());
        let system = &layout.systems[0];
        let found = ties(&system.items);
        assert_eq!(found.len(), 1);
        let (outline, address) = found[0];
        assert_eq!(address, target_address(0, 1, 3));
        assert_eq!(outline.len(), 26);
        // Sounding E4 on string 3 fret 9 is written E5, step 1 above the staff.
        assert_close(outline[0].y, 5.75 + 0.5 - 0.6);
        assert_close(outline[12].y, 5.75 + 0.5 - 0.6);
        assert!(outline[6].y < outline[0].y);
        let outer = (outline[6].y - outline[0].y).abs();
        assert!((0.5..=1.2).contains(&outer), "{outer}");

        let last_stem = system
            .items
            .iter()
            .rposition(|item| {
                matches!(
                    item,
                    DrawItem::Line {
                        role: LineRole::Stem,
                        ..
                    }
                )
            })
            .unwrap();
        let first_rect = system
            .items
            .iter()
            .position(|item| matches!(item, DrawItem::Rect { .. }))
            .unwrap();
        let tie_index = system
            .items
            .iter()
            .position(|item| matches!(item, DrawItem::Polygon { .. }))
            .unwrap();
        assert!(last_stem < tie_index);
        assert!(tie_index < first_rect);
    }

    #[test]
    fn a_tied_low_written_head_draws_below_the_staff() {
        // String 6 fret 12 sounds E3 and is written E4, step 8, y 9.75.
        let song = song_with_bars(vec![bar(vec![
            note_beat(4, 6, 12, false),
            note_beat(4, 6, 12, true),
            rest_beat(2),
        ])]);
        let layout = layout_score(&song, LayoutOptions::default());
        let found = ties(&layout.systems[0].items);
        assert_eq!(found.len(), 1);
        let (outline, address) = found[0];
        assert_eq!(address, target_address(0, 1, 6));
        assert_eq!(outline.len(), 26);
        assert_close(outline[0].y, 9.75 + 0.6);
        assert_close(outline[12].y, 9.75 + 0.6);
        assert!(outline[6].y > outline[0].y);
    }

    #[test]
    fn untied_or_fret_differing_pairs_draw_no_tie() {
        let untied = song_with_bars(vec![bar(vec![
            note_beat(4, 3, 9, false),
            note_beat(4, 3, 9, false),
            rest_beat(2),
        ])]);
        let layout = layout_score(&untied, LayoutOptions::default());
        assert!(ties(&layout.systems[0].items).is_empty());

        let different_fret = song_with_bars(vec![bar(vec![
            note_beat(4, 3, 9, false),
            note_beat(4, 3, 10, true),
            rest_beat(2),
        ])]);
        let layout = layout_score(&different_fret, LayoutOptions::default());
        assert!(ties(&layout.systems[0].items).is_empty());

        let first_beat = song_with_bars(vec![bar(vec![note_beat(4, 3, 9, true)])]);
        let layout = layout_score(&first_beat, LayoutOptions::default());
        assert!(ties(&layout.systems[0].items).is_empty());
    }

    #[test]
    fn a_tie_across_systems_draws_one_stub_per_system() {
        let song = song_with_bars(vec![
            bar(vec![note_beat(4, 3, 9, false)]),
            bar(vec![note_beat(4, 3, 9, true)]),
        ]);
        let options = LayoutOptions {
            page_width: 20.0,
            ..LayoutOptions::default()
        };
        let layout = layout_score(&song, options);
        assert_eq!(layout.systems.len(), 2);
        let target = target_address(1, 0, 3);
        let source_stubs = ties(&layout.systems[0].items);
        let target_stubs = ties(&layout.systems[1].items);
        assert_eq!(source_stubs.len(), 1);
        assert_eq!(target_stubs.len(), 1);
        assert_eq!(source_stubs[0].1, target);
        assert_eq!(target_stubs[0].1, target);
        assert_eq!(source_stubs[0].0.len(), 26);
        assert_eq!(target_stubs[0].0.len(), 26);
        // The target side runs three spaces leftward from just before the head.
        let target_outline = target_stubs[0].0;
        assert_close(target_outline[12].x - target_outline[0].x, 3.0);
        // The source stub never passes the system's right edge.
        let source_outline = source_stubs[0].0;
        assert!(source_outline[12].x <= 4.0 + layout.systems[0].width + 1e-9);
    }
}
