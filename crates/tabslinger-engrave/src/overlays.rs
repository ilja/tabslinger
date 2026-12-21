//! Bar length pills and ghost rests for short bars.

use tabslinger_core::{Bar, BarFill, fill_durations};

use crate::bravura;
use crate::draw_item::{Bounds, DrawItem, PillTone, Point};
use crate::notation::graphics_index;
use crate::tab_system::{M, T, TOP};

/// The pill of one bar, or None when the bar has no first voice.
pub(crate) fn pill(bar_index: usize, number_x: f64, bar: &Bar) -> Option<DrawItem> {
    bar.voices.first()?;
    let (tone, label) = match bar.fill(0) {
        BarFill::Full => (
            PillTone::Full,
            format!("{}/{}", bar.meter.numerator, bar.meter.denominator),
        ),
        BarFill::Short(missing) => (PillTone::Short, format!("\u{2212}{missing}")),
        BarFill::Long(extra) => (PillTone::Long, format!("+{extra}")),
    };
    let digit_count = (bar_index + 1).to_string().len();
    let n = label.chars().count() as f64;
    let width = match tone {
        PillTone::Full => 3.175 + 0.7875 * n,
        PillTone::Short => 10.275 + 0.7875 * n,
        PillTone::Long => 2.0 + 0.7875 * n,
    };
    let at = Point {
        x: number_x + 2.0 + 0.875 * (digit_count as f64 - 1.0),
        y: -0.125,
    };
    Some(DrawItem::BarPill {
        at,
        width,
        tone,
        label,
        bar: bar_index,
    })
}

/// The ghost rest of a short first voice, or None otherwise.
pub(crate) fn ghost_rest(bar_index: usize, bar: &Bar, fill_x: f64) -> Option<DrawItem> {
    let voice = bar.voices.first()?;
    let BarFill::Short(missing) = bar.fill(0) else {
        return None;
    };
    let first = *fill_durations(voice.length(), missing).first()?;
    let index = graphics_index(first.base);
    let rest = bravura::RESTS[index];
    let staff = Bounds {
        at: Point {
            x: fill_x - 1.25,
            y: T - 0.5,
        },
        width: 2.5,
        height: 5.0,
    };
    let tab = Bounds {
        at: Point {
            x: fill_x - 1.0,
            y: TOP - 0.625,
        },
        width: 2.0,
        height: 8.125,
    };
    let origin = Point {
        x: fill_x - rest.ink_centre,
        y: if index == 0 { T + 1.0 } else { M },
    };
    Some(DrawItem::GhostRest {
        origin,
        codepoint: rest.codepoint,
        em: bravura::EM,
        staff,
        tab,
        bar: bar_index,
    })
}

#[cfg(test)]
mod tests {
    use crate::{DrawItem, LayoutOptions, PillTone, layout_score};
    use tabslinger_core::{
        Bar, Beat, BeatContent, Duration, Fret, Key, Note, Song, TimeSignature, Track, Tuning,
        Voice,
    };

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn song_with_bar(bar: Bar) -> Song {
        Song {
            title: "Test".to_string(),
            subtitle: String::new(),
            tempo_bpm: 96,
            key: Key::E_MINOR,
            tracks: vec![Track {
                name: "Guitar".to_string(),
                tuning: Tuning::STANDARD,
                bars: vec![bar],
            }],
        }
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            meter: TimeSignature::COMMON,
            voices: vec![Voice { beats }],
        }
    }

    fn quarter(fret: u8) -> Beat {
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: Note::new(1, Fret::Number(fret)),
                others: Vec::new(),
            },
        }
    }

    #[test]
    fn empty_bar_gets_whole_ghost_and_short_pill() {
        let layout = layout_score(&song_with_bar(bar(Vec::new())), LayoutOptions::default());
        let system = &layout.systems[0];
        let ghosts: Vec<&DrawItem> = system
            .items
            .iter()
            .filter(|item| matches!(item, DrawItem::GhostRest { .. }))
            .collect();
        assert_eq!(ghosts.len(), 1);
        let DrawItem::GhostRest {
            origin,
            codepoint,
            em,
            staff,
            tab,
            bar: ghost_bar,
        } = ghosts[0]
        else {
            panic!("expected a ghost rest");
        };
        assert_eq!(*ghost_bar, 0);
        assert_eq!(*codepoint, '\u{E4E3}');
        assert_eq!(*em, 4.0);
        let x = system.columns[0].x;
        assert_eq!(system.columns[0].beat, 0);
        assert_close(staff.at.x, x - 1.25);
        assert_close(staff.at.y, 5.25);
        assert_close(staff.width, 2.5);
        assert_close(staff.height, 5.0);
        assert_close(tab.at.x, x - 1.0);
        assert_close(tab.at.y, 16.625);
        assert_close(tab.width, 2.0);
        assert_close(tab.height, 8.125);
        assert_close(origin.x, x - 0.564);
        assert_close(origin.y, 5.75 + 1.0);

        let pills: Vec<&DrawItem> = system
            .items
            .iter()
            .filter(|item| matches!(item, DrawItem::BarPill { .. }))
            .collect();
        assert_eq!(pills.len(), 1);
        let DrawItem::BarPill {
            at,
            width,
            tone,
            label,
            bar: pill_bar,
        } = pills[0]
        else {
            panic!("expected a bar pill");
        };
        assert_eq!(*pill_bar, 0);
        assert_eq!(*tone, PillTone::Short);
        assert_eq!(label, "\u{2212}1");
        assert_close(*width, 10.275 + 0.7875 * 2.0);
        assert_close(at.x, 6.375);
        assert_close(at.y, -0.125);
    }

    #[test]
    fn overfull_bar_gets_long_pill_and_no_ghost() {
        let layout = layout_score(
            &song_with_bar(bar((0..5).map(quarter).collect())),
            LayoutOptions::default(),
        );
        let system = &layout.systems[0];
        assert!(
            !system
                .items
                .iter()
                .any(|item| matches!(item, DrawItem::GhostRest { .. }))
        );
        let pill = system
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::BarPill {
                    at,
                    width,
                    tone,
                    label,
                    bar,
                } => Some((at, *width, *tone, label, *bar)),
                _ => None,
            })
            .expect("expected a bar pill");
        assert_eq!(pill.2, PillTone::Long);
        assert_eq!(pill.3, "+1/4");
        assert_eq!(pill.4, 0);
        assert_close(pill.1, 2.0 + 0.7875 * 4.0);
        assert_close(pill.0.x, 6.375);
        assert_close(pill.0.y, -0.125);
        assert_eq!(system.columns.len(), 5);
        assert!(system.columns.iter().all(|column| column.beat < 5));
    }
}
