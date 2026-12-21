//! The page: a song's bars wrapped into systems, top to bottom.

use tabslinger_core::Song;

use crate::DrawItem;
use crate::beat_spacing::{BarSpacing, space_bar};
use crate::system_breaks::{justify, split_systems};
use crate::tab_system::{BODY, emit_system};

/// Page measures, in staff spaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutOptions {
    pub page_width: f64,
    /// Left and right page margin.
    pub margin: f64,
    /// Room above the first system for the title block, which the UI draws.
    pub header_height: f64,
    /// Room between two systems.
    pub system_gap: f64,
    pub bottom_margin: f64,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            page_width: 142.5,
            margin: 4.0,
            header_height: 10.0,
            system_gap: 5.0,
            bottom_margin: 4.0,
        }
    }
}

/// A laid-out score: one continuous page.
#[derive(Clone, Debug, PartialEq)]
pub struct ScoreLayout {
    pub options: LayoutOptions,
    /// Page height: header, systems and bottom margin.
    pub height: f64,
    pub systems: Vec<SystemLayout>,
}

/// One system: a row of bars and its drawing list.
#[derive(Clone, Debug, PartialEq)]
pub struct SystemLayout {
    /// The bars on this system, as indices into the track.
    pub bars: std::ops::Range<usize>,
    /// Top of the row, from the top of the page.
    pub y: f64,
    /// Row height, including the gap below it; the last system has no gap.
    pub height: f64,
    /// Staff width, from the left margin to the last barline.
    pub width: f64,
    /// True when a single bar is wider than the page allows.
    pub overfull: bool,
    pub items: Vec<DrawItem>,
}

/// Lay out the first voice of the first track. A song without bars gives a page with only the
/// header and the bottom margin.
pub fn layout_score(song: &Song, options: LayoutOptions) -> ScoreLayout {
    validate(options);
    let content_width = options.page_width - 2.0 * options.margin;
    let Some(track) = song.tracks.first() else {
        return empty_layout(options);
    };
    if track.bars.is_empty() {
        return empty_layout(options);
    }
    let spacings: Vec<BarSpacing> = track.bars.iter().map(space_bar).collect();
    let naturals: Vec<f64> = spacings.iter().map(BarSpacing::natural).collect();
    let ranges = split_systems(&naturals, content_width);
    let system_count = ranges.len();
    let mut systems = Vec::with_capacity(system_count);
    let mut y = options.header_height;
    for (index, range) in ranges.iter().enumerate() {
        let fit = justify(range.clone(), &spacings, content_width);
        let last = index + 1 == system_count;
        let height = BODY + if last { 0.0 } else { options.system_gap };
        let items = emit_system(
            &track.bars,
            &spacings,
            range.clone(),
            options.margin,
            fit.width,
            fit.factor,
        );
        systems.push(SystemLayout {
            bars: range.clone(),
            y,
            height,
            width: fit.width,
            overfull: fit.overfull,
            items,
        });
        y += height;
    }
    ScoreLayout {
        options,
        height: y + options.bottom_margin,
        systems,
    }
}

fn validate(options: LayoutOptions) {
    let values = [
        options.page_width,
        options.margin,
        options.header_height,
        options.system_gap,
        options.bottom_margin,
    ];
    assert!(
        values.iter().all(|value| value.is_finite()),
        "layout options must be finite"
    );
    assert!(
        options.margin >= 0.0
            && options.header_height >= 0.0
            && options.system_gap >= 0.0
            && options.bottom_margin >= 0.0,
        "layout spacing must be nonnegative"
    );
    assert!(
        options.page_width - 2.0 * options.margin > 0.0,
        "the page must have positive content width"
    );
}

fn empty_layout(options: LayoutOptions) -> ScoreLayout {
    ScoreLayout {
        options,
        height: options.header_height + options.bottom_margin,
        systems: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{
        Bar, Beat, BeatContent, Duration, Fret, Note, Song, TimeSignature, Track, Tuning, Voice,
    };

    fn beat(denominator: i64, fret: u8) -> Beat {
        Beat {
            duration: Duration::plain(denominator),
            content: BeatContent::Notes {
                first: Note {
                    string: 1,
                    fret: Fret::Number(fret),
                },
                others: Vec::new(),
            },
        }
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            meter: TimeSignature::COMMON,
            voices: vec![Voice { beats }],
        }
    }

    fn song(bars: Vec<Bar>) -> Song {
        Song {
            title: "Test".to_string(),
            subtitle: String::new(),
            tempo_bpm: 96,
            key_label: "E minor".to_string(),
            tracks: vec![Track {
                name: "Guitar".to_string(),
                tuning: Tuning::STANDARD,
                bars,
            }],
        }
    }

    fn eight_eighths() -> Bar {
        bar((0..8).map(|_| beat(8, 5)).collect())
    }

    #[test]
    fn absent_track_or_no_bars_is_header_and_bottom_margin() {
        let mut no_track = song(Vec::new());
        no_track.tracks.clear();
        let layout = layout_score(&no_track, LayoutOptions::default());
        assert!(layout.systems.is_empty());
        assert_eq!(layout.height, 14.0);

        let layout = layout_score(&song(Vec::new()), LayoutOptions::default());
        assert!(layout.systems.is_empty());
        assert_eq!(layout.height, 14.0);

        let options = LayoutOptions {
            header_height: 8.0,
            bottom_margin: 2.0,
            ..LayoutOptions::default()
        };
        let layout = layout_score(&no_track, options);
        assert_eq!(layout.height, 10.0);
    }

    #[test]
    fn systems_stack_with_their_gaps() {
        let layout = layout_score(&song(vec![eight_eighths(); 4]), LayoutOptions::default());
        assert_eq!(layout.systems.len(), 2);
        assert_eq!(layout.systems[0].bars, 0..3);
        assert_eq!(layout.systems[1].bars, 3..4);

        assert_eq!(layout.systems[0].y, 10.0);
        assert_eq!(layout.systems[0].height, 17.0);
        assert_eq!(layout.systems[1].y, 27.0);
        assert_eq!(layout.systems[1].height, 12.0);
        assert_eq!(layout.height, 43.0);

        assert_eq!(layout.systems[0].width, 134.5);
        assert_eq!(layout.systems[1].width, 5.0 + 34.5);
        assert!(!layout.systems[0].overfull);
        assert!(!layout.systems[1].overfull);

        let options = LayoutOptions {
            header_height: 7.0,
            system_gap: 3.0,
            bottom_margin: 2.0,
            ..LayoutOptions::default()
        };
        let layout = layout_score(&song(vec![eight_eighths(); 4]), options);
        assert_eq!(layout.systems[0].y, 7.0);
        assert_eq!(layout.systems[0].height, 15.0);
        assert_eq!(layout.systems[1].y, 22.0);
        assert_eq!(layout.systems[1].height, 12.0);
        assert_eq!(layout.height, 36.0);
    }

    #[test]
    fn an_oversize_bar_gets_its_own_overfull_system() {
        let options = LayoutOptions {
            page_width: 20.0,
            ..LayoutOptions::default()
        };
        let layout = layout_score(&song(vec![eight_eighths(); 2]), options);
        assert_eq!(layout.systems.len(), 2);
        assert_eq!(layout.systems[0].bars, 0..1);
        assert_eq!(layout.systems[1].bars, 1..2);
        assert!(layout.systems[0].overfull);
        assert!(layout.systems[1].overfull);
        assert_eq!(layout.systems[0].width, 5.0 + 34.5);
        assert_eq!(layout.systems[1].width, 5.0 + 34.5);
    }

    #[test]
    #[should_panic]
    fn rejects_negative_margin() {
        let options = LayoutOptions {
            margin: -1.0,
            ..LayoutOptions::default()
        };
        layout_score(&song(vec![eight_eighths()]), options);
    }

    #[test]
    #[should_panic]
    fn rejects_non_positive_content_width() {
        let options = LayoutOptions {
            page_width: 8.0,
            margin: 4.0,
            ..LayoutOptions::default()
        };
        layout_score(&song(vec![eight_eighths()]), options);
    }

    #[test]
    #[should_panic]
    fn rejects_non_finite_options() {
        let options = LayoutOptions {
            system_gap: f64::NAN,
            ..LayoutOptions::default()
        };
        layout_score(&song(vec![eight_eighths()]), options);
    }
}
