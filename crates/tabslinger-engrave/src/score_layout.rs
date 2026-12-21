//! The page: a song's bars wrapped into systems, top to bottom.

use tabslinger_core::Song;

use crate::DrawItem;
use crate::beat_spacing::{BarSpacing, space_bar};
use crate::notation::{PreparedBar, prepare_bar};
use crate::prefix;
use crate::system_breaks::{justify, split_systems};
use crate::tab_system::{BODY, SystemInput, emit_system};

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
            system_gap: 1.0,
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
///
/// # Panics
///
/// Panics if `options` are non-finite, have a negative margin or spacing, or leave no
/// positive content width. Also panics if a numbered note has an invalid string or a
/// sounding pitch outside MIDI `0..=127`.
pub fn layout_score(song: &Song, options: LayoutOptions) -> ScoreLayout {
    validate(options);
    let content_width = options.page_width - 2.0 * options.margin;
    let Some(track) = song.tracks.first() else {
        return empty_layout(options);
    };
    if track.bars.is_empty() {
        return empty_layout(options);
    }
    let prefixes = prefix::bar_prefixes(&track.bars);
    let prepared: Vec<PreparedBar> = track
        .bars
        .iter()
        .map(|bar| prepare_bar(bar, track.tuning, song.key))
        .collect();
    let spacings: Vec<BarSpacing> = track
        .bars
        .iter()
        .zip(&prefixes)
        .zip(&prepared)
        .map(|((bar, prefix), prepared)| space_bar(bar, *prefix, prepared))
        .collect();
    let reserve = prefix::reserve(song.key);
    let naturals: Vec<f64> = spacings.iter().map(BarSpacing::natural).collect();
    let ranges = split_systems(&naturals, reserve, content_width);
    let system_count = ranges.len();
    let mut systems = Vec::with_capacity(system_count);
    let mut y = options.header_height;
    for (index, range) in ranges.iter().enumerate() {
        let fit = justify(range.clone(), &spacings, reserve, content_width);
        let last = index + 1 == system_count;
        let height = BODY + if last { 0.0 } else { options.system_gap };
        let input = SystemInput {
            bars: &track.bars,
            spacings: &spacings,
            prepared: &prepared,
            key: song.key,
        };
        let items = emit_system(&input, range.clone(), options.margin, fit.width, fit.factor);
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
    use crate::notation::prepare_bar;
    use crate::tab_system::T;
    use crate::{LineRole, TextRole, dump_layout};
    use std::collections::HashMap;
    use tabslinger_core::{
        Bar, Beat, BeatContent, Duration, Fret, Key, Note, Song, TimeSignature, Track, Tuning,
        Voice,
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
            key: Key::E_MINOR,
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
        assert_eq!(layout.systems[0].height, 26.75);
        assert_eq!(layout.systems[1].y, 36.75);
        assert_eq!(layout.systems[1].height, 25.75);
        assert_eq!(layout.height, 66.5);

        assert_eq!(layout.systems[0].width, 134.5);
        // The last bar keeps its natural width: the reserve and one bar.
        assert_eq!(layout.systems[1].width, 8.0 + 34.5);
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
        assert_eq!(layout.systems[0].height, 28.75);
        assert_eq!(layout.systems[1].y, 35.75);
        assert_eq!(layout.systems[1].height, 25.75);
        assert_eq!(layout.height, 63.5);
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
        assert_eq!(layout.systems[0].width, 8.0 + 2.75 + 2.5 + 32.0);
        assert_eq!(layout.systems[1].width, 8.0 + 2.5 + 32.0);
    }

    #[test]
    fn the_sample_wraps_into_two_systems_with_a_natural_last_row() {
        let layout = layout_score(&tabslinger_core::sample_song(), LayoutOptions::default());
        assert_eq!(layout.systems.len(), 2);
        assert_eq!(layout.systems[0].bars, 0..4);
        assert_eq!(layout.systems[1].bars, 4..8);
        assert_eq!(layout.systems[0].width, 134.5);
        // The last system stays natural: its reserve plus four natural bars.
        assert!((layout.systems[1].width - 109.2).abs() < 1e-9);
        assert_eq!(layout.systems[0].y, 10.0);
        assert_eq!(layout.systems[1].y, 36.75);
        assert_eq!(layout.height, 66.5);
    }

    #[test]
    fn three_hundred_bars_fill_contiguous_systems() {
        let layout = layout_score(&song(vec![eight_eighths(); 300]), LayoutOptions::default());
        assert_eq!(layout.systems.first().unwrap().bars.start, 0);
        assert_eq!(layout.systems.last().unwrap().bars.end, 300);
        for pair in layout.systems.windows(2) {
            assert_eq!(pair[0].bars.end, pair[1].bars.start);
            assert_eq!(pair[1].y, pair[0].y + pair[0].height);
        }
        let last = layout.systems.last().unwrap();
        assert_eq!(last.height, 25.75);
        assert_eq!(layout.height, last.y + 25.75 + 4.0);
    }

    #[test]
    fn the_key_width_sets_the_reserve_before_the_first_bar() {
        for (fifths, reserve) in [(0, 6.75), (1, 8.0), (7, 15.5), (-7, 15.5)] {
            let mut song = song(vec![eight_eighths()]);
            song.key = Key::new(fifths, tabslinger_core::Mode::Major).unwrap();
            let layout = layout_score(&song, LayoutOptions::default());
            let first_barline_x = layout.systems[0]
                .items
                .iter()
                .find_map(|item| match item {
                    DrawItem::Line {
                        from,
                        role: crate::LineRole::Barline,
                        ..
                    } => Some(from.x),
                    _ => None,
                })
                .unwrap();
            assert_eq!(first_barline_x, 4.0);
            let first_meter = layout.systems[0]
                .items
                .iter()
                .filter_map(|item| match item {
                    DrawItem::Glyph {
                        origin, codepoint, ..
                    } if ('\u{E080}'..='\u{E089}').contains(codepoint) => Some(origin.x),
                    _ => None,
                })
                .next()
                .unwrap();
            assert!(
                (first_meter - (4.0 + reserve - 1.25)).abs() < 1e-9,
                "fifths {fifths}: {first_meter}"
            );
        }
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

    fn sample_address(bar: usize, beat: usize, string: Option<u8>) -> tabslinger_core::Address {
        tabslinger_core::Address {
            track: 0,
            bar,
            voice: 0,
            beat,
            string,
        }
    }

    fn is_notehead(codepoint: char) -> bool {
        matches!(codepoint, '\u{E0A2}' | '\u{E0A3}' | '\u{E0A4}' | '\u{E0A9}')
    }

    #[test]
    fn sample_notation_matches_the_oracle() {
        let song = tabslinger_core::sample_song();
        let track = &song.tracks[0];
        let prepared_beats: usize = track
            .bars
            .iter()
            .map(|bar| prepare_bar(bar, track.tuning, song.key).beats.len())
            .sum();
        assert_eq!(prepared_beats, 43);

        let layout = layout_score(&song, LayoutOptions::default());
        assert_eq!(layout.systems.len(), 2);
        let mut black = 0;
        let mut half = 0;
        let mut whole = 0;
        let mut crosses = 0;
        let mut heads = 0;
        let mut rects = 0;
        let mut frets = 0;
        let mut ledgers = Vec::new();
        let mut sharp_addresses = Vec::new();
        let mut key_sharps = 0;
        let mut naturals = Vec::new();
        let mut meter_digits = Vec::new();
        let mut dots = 0;
        let mut rests = 0;
        let mut first_head = None;
        let mut bar_ends = Vec::new();
        let mut fret_x = HashMap::new();
        let mut head_x = Vec::new();
        for (system_index, system) in layout.systems.iter().enumerate() {
            let mut ends = Vec::new();
            let mut barlines = 0;
            for item in &system.items {
                match item {
                    DrawItem::Glyph {
                        origin,
                        codepoint,
                        address,
                        ..
                    } => {
                        if is_notehead(*codepoint) {
                            heads += 1;
                            match *codepoint {
                                '\u{E0A4}' => black += 1,
                                '\u{E0A3}' => half += 1,
                                '\u{E0A2}' => whole += 1,
                                _ => crosses += 1,
                            }
                            if first_head.is_none() {
                                first_head = Some(*origin);
                            }
                            let width = match *codepoint {
                                '\u{E0A2}' => 1.688,
                                '\u{E0A9}' => 1.16,
                                _ => 1.18,
                            };
                            head_x.push((address.unwrap(), origin.x + width / 2.0));
                        } else if *codepoint == '\u{E262}' {
                            match *address {
                                Some(address) => sharp_addresses.push(address),
                                None => key_sharps += 1,
                            }
                        } else if *codepoint == '\u{E261}' {
                            naturals.push(address.unwrap());
                        } else if *codepoint == '\u{E1E7}' {
                            dots += 1;
                        } else if ('\u{E4E3}'..='\u{E4EA}').contains(codepoint) {
                            rests += 1;
                        } else if ('\u{E080}'..='\u{E089}').contains(codepoint) {
                            meter_digits.push(*address);
                        }
                    }
                    DrawItem::Text {
                        at,
                        role: TextRole::Fret,
                        address,
                        ..
                    } => {
                        frets += 1;
                        fret_x.insert(address.unwrap(), at.x);
                    }
                    DrawItem::Rect { .. } => rects += 1,
                    DrawItem::Line {
                        from,
                        role: LineRole::Ledger,
                        address,
                        ..
                    } => ledgers.push((*from, *address)),
                    DrawItem::Line {
                        from,
                        to,
                        role,
                        address,
                        ..
                    } if *role == LineRole::Barline => {
                        barlines += 1;
                        if from.y == T && to.y == T + 4.0 {
                            ends.push((from.x, *address));
                        }
                    }
                    _ => {}
                }
            }
            assert_eq!(barlines, 9, "system {system_index}");
            bar_ends.push(ends);
        }
        assert_eq!(heads, 48);
        assert_eq!((black, half, whole, crosses), (39, 5, 3, 1));
        assert_eq!(rects, 48);
        assert_eq!(frets, 48);
        assert_eq!(dots, 0);
        assert_eq!(rests, 0);
        assert_eq!(key_sharps, 2);
        assert_eq!(meter_digits.len(), 2);
        assert!(
            meter_digits
                .iter()
                .all(|address| *address == Some(sample_address(0, 0, None)))
        );
        assert_eq!(
            sharp_addresses,
            vec![
                sample_address(0, 6, Some(3)),
                sample_address(0, 7, Some(2)),
                sample_address(3, 1, Some(3)),
            ]
        );
        assert_eq!(naturals, vec![sample_address(0, 3, Some(3))]);
        let ledger_addresses: Vec<_> = ledgers.iter().map(|(_, address)| *address).collect();
        assert_eq!(
            ledger_addresses,
            vec![
                Some(sample_address(2, 2, None)),
                Some(sample_address(5, 1, None)),
                Some(sample_address(6, 4, None)),
            ]
        );
        for (from, _) in &ledgers {
            assert!((from.y - (T - 1.0)).abs() < 1e-9);
        }
        let first = first_head.unwrap();
        assert!((first.x - 16.660).abs() < 1e-9);
        assert!((first.y - 9.250).abs() < 1e-9);

        let first_ends: Vec<f64> = bar_ends[0].iter().map(|(x, _)| *x).collect();
        for (actual, expected) in first_ends.iter().zip([51.412, 76.118, 109.524, 138.500]) {
            assert!((actual - expected).abs() < 1e-3, "{actual}");
        }
        let second_ends: Vec<f64> = bar_ends[1].iter().map(|(x, _)| *x).collect();
        for (actual, expected) in second_ends.iter().zip([46.500, 67.400, 101.900, 113.200]) {
            assert!((actual - expected).abs() < 1e-3, "{actual}");
        }
        // Every head centre sits on the tab column of its address.
        for (address, centre) in head_x {
            let tab_x = fret_x[&address];
            assert!(
                (centre - tab_x).abs() < 1e-9,
                "{address:?}: head {centre}, tab {tab_x}"
            );
        }
    }

    #[test]
    fn sample_stems_beams_and_headers_match_the_oracle() {
        let song = tabslinger_core::sample_song();
        let track = &song.tracks[0];
        let layout = layout_score(&song, LayoutOptions::default());
        let prepared: Vec<_> = track
            .bars
            .iter()
            .map(|bar| prepare_bar(bar, track.tuning, song.key))
            .collect();
        for bar in &prepared {
            assert!(
                bar.beam_groups
                    .iter()
                    .all(|group| group.max_beam_count == 1)
            );
        }

        let mut stems: HashMap<(usize, usize), (f64, f64, f64)> = HashMap::new();
        let mut beam_addresses = Vec::new();
        let mut flags = Vec::new();
        let mut first_head = None;
        for system in &layout.systems {
            for item in &system.items {
                match item {
                    DrawItem::Line {
                        from,
                        to,
                        role: LineRole::Stem,
                        address,
                        ..
                    } => {
                        let address = address.unwrap();
                        assert_eq!(address.string, None);
                        stems.insert((address.bar, address.beat), (from.x, from.y, to.y));
                    }
                    DrawItem::Beam { address, .. } => {
                        let address = address.unwrap();
                        assert_eq!(address.string, None);
                        beam_addresses.push(address);
                    }
                    DrawItem::Glyph {
                        origin,
                        codepoint: '\u{E241}',
                        address,
                        ..
                    } => flags.push((origin.y, *address)),
                    DrawItem::Glyph {
                        origin, codepoint, ..
                    } if is_notehead(*codepoint) && first_head.is_none() => {
                        first_head = Some(*origin);
                    }
                    _ => {}
                }
            }
        }
        assert_eq!(stems.len(), 42);
        assert_eq!(beam_addresses.len(), 15);
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].1, Some(sample_address(3, 3, None)));
        assert!((flags[0].0 - (T + 3.0)).abs() < 1e-9);
        assert!((stems[&(0, 0)].0 - 17.780).abs() < 1e-9);
        let first_head = first_head.unwrap();
        assert!((first_head.x - 16.660).abs() < 1e-9);
        assert!((first_head.y - 9.250).abs() < 1e-9);

        let mut by_bar: Vec<Vec<char>> = vec![Vec::new(); 8];
        for address in &beam_addresses {
            let stem = stems[&(address.bar, address.beat)];
            by_bar[address.bar].push(if stem.2 < stem.1 { 'U' } else { 'D' });
        }
        let directions: Vec<String> = by_bar
            .iter()
            .map(|row| {
                if row.is_empty() {
                    "-".to_string()
                } else {
                    row.iter().collect()
                }
            })
            .collect();
        assert_eq!(
            directions,
            vec!["UDUD", "D", "DD", "-", "UUUU", "-", "UDDD", "-"]
        );

        let expected_tips: [&[&[f64]]; 8] = [
            &[&[-0.5, -1.0], &[5.0, 4.25], &[-1.0, -1.5], &[4.5, 4.0]],
            &[&[4.5, 4.25]],
            &[&[3.0, 3.0, 3.0], &[3.75, 4.0]],
            &[],
            &[&[0.5, 0.5], &[-0.5, 0.0], &[-1.0, -0.25], &[-1.5, -1.25]],
            &[],
            &[&[-0.5, -1.5], &[4.0, 3.5], &[2.5, 3.0], &[4.75, 5.5]],
            &[],
        ];
        for (bar, expected) in expected_tips.iter().enumerate() {
            let groups = &prepared[bar].beam_groups;
            assert_eq!(groups.len(), expected.len(), "bar {}", bar + 1);
            for (group, tips) in groups.iter().zip(*expected) {
                let actual: Vec<f64> = group
                    .beats
                    .clone()
                    .map(|beat| stems[&(bar, beat)].2 - T)
                    .collect();
                assert_eq!(actual.len(), tips.len());
                for (actual, expected) in actual.into_iter().zip(tips.iter().copied()) {
                    assert!(
                        (actual - expected).abs() < 1e-6,
                        "bar {} beat {:?}: {actual} vs {expected}",
                        bar + 1,
                        group.beats
                    );
                }
            }
        }
        // Half-note chord and half-note single stem tips, and the whole-note bar has no stems.
        assert!((stems[&(1, 0)].2 - T - 7.5).abs() < 1e-9);
        assert!((stems[&(5, 1)].2 - T - 2.5).abs() < 1e-9);
        assert!(!stems.keys().any(|&(bar, _)| bar == 7));

        let dump = dump_layout(&layout);
        let headers: Vec<&str> = dump
            .lines()
            .filter(|line| line.starts_with("page ") || line.starts_with("system "))
            .take(3)
            .collect();
        assert_eq!(
            headers,
            vec![
                "page 142.500 4.000 10.000 1.000 4.000 66.500",
                "system 0 4 10.000 26.750 134.500 false",
                "system 4 8 36.750 25.750 109.200 false",
            ]
        );
    }
}
