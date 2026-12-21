//! Ties between notes on the same string and fret.

use std::ops::Range;

use tabslinger_core::{Address, Bar, tie_source};

use crate::draw_item::{DrawItem, Point};
use crate::notation::{HeadLayout, PreparedBar};
use crate::score_layout::BeatColumn;

/// The tie items of one system, in bar and beat order.
pub(crate) fn tie_items(
    bars: &[Bar],
    prepared: &[PreparedBar],
    range: Range<usize>,
    columns: &[BeatColumn],
    right: f64,
) -> Vec<DrawItem> {
    let mut items = Vec::new();
    for bar_index in range.clone() {
        let Some(voice) = bars.get(bar_index).and_then(|bar| bar.voices.first()) else {
            continue;
        };
        for (beat_index, beat) in voice.beats.iter().enumerate() {
            for note in beat.content.notes() {
                if note.tied
                    && let Some(item) = target_tie(
                        bars,
                        prepared,
                        &range,
                        columns,
                        bar_index,
                        beat_index,
                        note.string,
                    )
                {
                    items.push(item);
                }
                if let Some(item) = source_stub(
                    bars,
                    prepared,
                    &range,
                    columns,
                    right,
                    bar_index,
                    beat_index,
                    note.string,
                ) {
                    items.push(item);
                }
            }
        }
    }
    items
}

/// The tie into a tied note, either spanning in-system or as the target stub.
fn target_tie(
    bars: &[Bar],
    prepared: &[PreparedBar],
    range: &Range<usize>,
    columns: &[BeatColumn],
    bar: usize,
    beat: usize,
    string: u8,
) -> Option<DrawItem> {
    let target = Address {
        track: 0,
        bar,
        voice: 0,
        beat,
        string: Some(string),
    };
    let source = tie_source(bars, target)?;
    let target_head = head_at(prepared, bar, beat, string)?;
    let target_x = column_x(columns, bar, beat)?;
    let c = target_x + target_head.pen_x + target_head.glyph.glyph.ink_width / 2.0;
    let side = if target_head.step <= 4 { -1.0 } else { 1.0 };
    let (x0, x2) = if range.contains(&source.bar) {
        let source_head = head_at(prepared, source.bar, source.beat, source.string?)?;
        let source_x = column_x(columns, source.bar, source.beat)?;
        let c_src = source_x + source_head.pen_x + source_head.glyph.glyph.ink_width / 2.0;
        (c_src + 0.7, c - 0.7)
    } else {
        let x2 = c - 0.7;
        (x2 - 3.0, x2)
    };
    Some(tie_item(x0, x2, target_head.y, side, target))
}

/// The stub in the source's system when the tied note is on a later system.
#[expect(
    clippy::too_many_arguments,
    reason = "a stub needs the track bars, layout data, system range and source position"
)]
fn source_stub(
    bars: &[Bar],
    prepared: &[PreparedBar],
    range: &Range<usize>,
    columns: &[BeatColumn],
    right: f64,
    bar: usize,
    beat: usize,
    string: u8,
) -> Option<DrawItem> {
    let source = Address {
        track: 0,
        bar,
        voice: 0,
        beat,
        string: Some(string),
    };
    let voice = bars.get(bar)?.voices.first()?;
    let (target_bar, target_beat) = next_position(bars, bar, beat, voice)?;
    if target_bar < range.end {
        return None;
    }
    let target = Address {
        bar: target_bar,
        beat: target_beat,
        ..source
    };
    let target_note = bars
        .get(target_bar)?
        .voices
        .get(source.voice)?
        .beats
        .get(target_beat)?
        .content
        .notes()
        .find(|note| note.string == string)?;
    if !target_note.tied {
        return None;
    }
    if tie_source(bars, target) != Some(source) {
        return None;
    }
    let target_head = head_at(prepared, target_bar, target_beat, string)?;
    let source_head = head_at(prepared, bar, beat, string)?;
    let source_x = column_x(columns, bar, beat)?;
    let c_src = source_x + source_head.pen_x + source_head.glyph.glyph.ink_width / 2.0;
    let x0 = c_src + 0.7;
    let x2 = (x0 + 3.0).min(right);
    let side = if target_head.step <= 4 { -1.0 } else { 1.0 };
    Some(tie_item(x0, x2, target_head.y, side, target))
}

/// The bar and beat right after `(bar, beat)` in the same voice.
fn next_position(
    bars: &[Bar],
    bar: usize,
    beat: usize,
    voice: &tabslinger_core::Voice,
) -> Option<(usize, usize)> {
    if beat + 1 < voice.beats.len() {
        return Some((bar, beat + 1));
    }
    let next_bar = bar + 1;
    let next_voice = bars.get(next_bar)?.voices.first()?;
    if next_voice.beats.is_empty() {
        return None;
    }
    Some((next_bar, 0))
}

fn head_at(prepared: &[PreparedBar], bar: usize, beat: usize, string: u8) -> Option<&HeadLayout> {
    prepared
        .get(bar)?
        .beats
        .get(beat)?
        .heads
        .iter()
        .find(|head| head.string == string)
}

fn column_x(columns: &[BeatColumn], bar: usize, beat: usize) -> Option<f64> {
    columns
        .iter()
        .find(|column| column.bar == bar && column.beat == beat)
        .map(|column| column.x)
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
    DrawItem::Tie {
        outline,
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
    use tabslinger_core::{
        Address, Bar, Beat, BeatContent, Duration, Fret, Key, Note, Song, TimeSignature, Track,
        Tuning, Voice,
    };

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn song_with_bars(bars: Vec<Bar>) -> Song {
        Song {
            title: "Test".to_string(),
            subtitle: String::new(),
            tempo_bpm: 96,
            key: Key::E_MINOR,
            tracks: vec![Track {
                name: "Guitar".to_string(),
                tuning: Tuning::STANDARD,
                bars,
            }],
        }
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            meter: TimeSignature::COMMON,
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
        }
    }

    fn rest_beat(denominator: i64) -> Beat {
        Beat {
            duration: Duration::plain(denominator),
            content: BeatContent::Rest,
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
                DrawItem::Tie { outline, address } => {
                    Some((outline.as_slice(), (*address).expect("tie has an address")))
                }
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
            .position(|item| matches!(item, DrawItem::Tie { .. }))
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
