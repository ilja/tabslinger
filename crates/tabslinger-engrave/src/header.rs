//! The page's header: title, subtitle and the track information row.

use tabslinger_core::{Song, Track, Tuning};

use crate::draw_item::{Bounds, Point};

/// Design points per staff space in the header mockup, which every length below is in.
const DESIGN_POINTS: f64 = 8.0;

const TITLE_X: f64 = 32.0;
const TITLE_BASELINE: f64 = 35.0;
const TITLE_SIZE: f64 = 26.0;

/// The subtitle's italic stands this far in from the title.
const SUBTITLE_INSET: f64 = 1.0;
const SUBTITLE_BASELINE: f64 = 55.0;
const SUBTITLE_SIZE: f64 = 13.0;

const RULE_Y: f64 = 69.0;
const RULE_THICKNESS: f64 = 1.0;

const DIVIDER_TOP: f64 = 18.0;
const DIVIDER_BOTTOM: f64 = 57.0;
/// Where the four column dividers stand while every text fits.
const DIVIDERS: [f64; 4] = [416.0, 624.0, 754.0, 884.0];
/// Room between a divider and the texts beside it.
const COLUMN_OFFSET: f64 = 14.0;
/// The title's share of the room when it and the track name are both too long.
const TITLE_SHARE: f64 = 2.0 / 3.0;
/// Room past a measured text, so that rounding never cuts one that fits.
const FIT_SLACK: f64 = 1.0;
const LABEL_BASELINE: f64 = 28.0;
const LABEL_SIZE: f64 = 8.5;
const VALUE_BASELINE: f64 = 49.0;
const VALUE_SIZE: f64 = 13.5;

/// Size of the tempo's quarter note glyph, and the room up to the text after it.
const NOTE_EM: f64 = 17.0;
const NOTE_ADVANCE: f64 = 9.0;
/// SMuFL metNoteQuarterUp.
const METRONOME_QUARTER: char = '\u{ECA5}';

const PITCH_CLASSES: [&str; 12] = [
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];

/// What a text of the header is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeaderRole {
    /// Serif bold.
    Title,
    /// Serif italic: the subtitle and the artist.
    Subtitle,
    /// Small sans capitals above a value.
    Label,
    /// Serif semibold.
    Value,
}

impl HeaderRole {
    /// The font size, in staff spaces.
    pub fn size(self) -> f64 {
        let size = match self {
            Self::Title => TITLE_SIZE,
            Self::Subtitle => SUBTITLE_SIZE,
            Self::Label => LABEL_SIZE,
            Self::Value => VALUE_SIZE,
        };
        size / DESIGN_POINTS
    }
}

/// One paint operation of the header, in staff spaces from the top left of the page.
#[derive(Clone, Debug, PartialEq)]
pub enum HeaderItem {
    /// `at` is the left end of the baseline; a text longer than `width` is cut off.
    Text {
        at: Point,
        role: HeaderRole,
        value: String,
        width: f64,
    },
    /// A music-font symbol; `origin` is the pen position, `em` the font size.
    Glyph {
        origin: Point,
        codepoint: char,
        em: f64,
    },
    /// A thin filled box: the line below the header, or a divider between its columns.
    Rule { bounds: Bounds, divider: bool },
}

/// The header of a page `paper_width` staff spaces wide that shows track `track`. `advance`
/// measures a text in staff spaces.
pub fn header_items(
    song: &Song,
    track: usize,
    paper_width: f64,
    advance: impl Fn(HeaderRole, &str) -> f64,
) -> Vec<HeaderItem> {
    let paper = paper_width * DESIGN_POINTS;
    let under_title = under_title(song);
    let values = song.tracks.get(track).map(|track| {
        [
            ("TRACK", track.name.clone()),
            ("TEMPO", tempo_value(song)),
            ("KEY", key_value(song)),
            ("TUNING", tuning_value(track)),
        ]
    });
    let wanted = |role, text: &str| advance(role, text) * DESIGN_POINTS + FIT_SLACK;
    let mut wants = [0.0; 5];
    wants[0] = wanted(HeaderRole::Title, &song.title)
        .max(wanted(HeaderRole::Subtitle, &under_title) + SUBTITLE_INSET);
    for (want, (label, value)) in wants[1..].iter_mut().zip(values.iter().flatten()) {
        let glyph = if *label == "TEMPO" { NOTE_ADVANCE } else { 0.0 };
        *want = wanted(HeaderRole::Value, value) + glyph;
    }
    let columns = Columns::of(paper, wants);

    let mut items = Vec::new();
    let title = columns.0[0];
    items.extend(text(HeaderRole::Title, &song.title, title, TITLE_BASELINE));
    items.extend(text(
        HeaderRole::Subtitle,
        &under_title,
        title.after(SUBTITLE_INSET),
        SUBTITLE_BASELINE,
    ));
    let line_width = paper - 2.0 * TITLE_X;
    items.push(rule(TITLE_X, RULE_Y, line_width, RULE_THICKNESS, false));
    let Some(values) = values else {
        return items;
    };
    let divider_height = DIVIDER_BOTTOM - DIVIDER_TOP;
    items.extend(
        columns
            .dividers()
            .map(|x| rule(x, DIVIDER_TOP, RULE_THICKNESS, divider_height, true)),
    );
    for (&column, (label, value)) in columns.0[1..].iter().zip(values) {
        items.extend(text(HeaderRole::Label, label, column, LABEL_BASELINE));
        let mut room = column;
        if label == "TEMPO" && !value.is_empty() {
            items.push(HeaderItem::Glyph {
                origin: point(column.x, VALUE_BASELINE),
                codepoint: METRONOME_QUARTER,
                em: NOTE_EM / DESIGN_POINTS,
            });
            room = column.after(NOTE_ADVANCE);
        }
        items.extend(text(HeaderRole::Value, &value, room, VALUE_BASELINE));
    }
    items
}

fn point(x: f64, y: f64) -> Point {
    Point {
        x: x / DESIGN_POINTS,
        y: y / DESIGN_POINTS,
    }
}

fn text(role: HeaderRole, value: &str, column: Column, baseline: f64) -> Option<HeaderItem> {
    (!value.is_empty()).then(|| HeaderItem::Text {
        at: point(column.x, baseline),
        role,
        value: value.to_owned(),
        width: column.width / DESIGN_POINTS,
    })
}

fn rule(x: f64, y: f64, width: f64, height: f64, divider: bool) -> HeaderItem {
    let bounds = Bounds {
        at: point(x, y),
        width: width / DESIGN_POINTS,
        height: height / DESIGN_POINTS,
    };
    HeaderItem::Rule { bounds, divider }
}

/// The room of one text of the header, in design points.
#[derive(Clone, Copy, Debug)]
struct Column {
    x: f64,
    width: f64,
}

impl Column {
    /// What is left of the column past its first `inset`.
    fn after(self, inset: f64) -> Self {
        Self {
            x: self.x + inset,
            width: (self.width - inset).max(0.0),
        }
    }
}

/// The title, track, tempo, key and tuning columns.
#[derive(Debug)]
struct Columns([Column; 5]);

impl Columns {
    /// Columns on paper `paper` wide for texts that want these widths. Tempo, key and
    /// tuning take what they need from the right; the title and track name share the rest.
    /// Those three give up their spare room when the title and track name need it.
    fn of(paper: f64, [title, track, tempo, key, tuning]: [f64; 5]) -> Self {
        let right = paper - TITLE_X;
        let [track_at, tempo_at, key_at, tuning_at] = DIVIDERS;
        let pad = 2.0 * COLUMN_OFFSET;
        let tuning_fit = right - tuning - COLUMN_OFFSET;
        let right_dividers = |tuning_div: f64, key_least: f64, tempo_least: f64| {
            let key_div = tuning_div - key_least.max(key + pad);
            [key_div - tempo_least.max(tempo + pad), key_div, tuning_div]
        };
        let usual = right_dividers(
            tuning_at.min(tuning_fit),
            tuning_at - key_at,
            key_at - tempo_at,
        );
        let names_end = TITLE_X + title + track + COLUMN_OFFSET + pad;
        let [tempo_div, key_div, tuning_div] = if names_end <= usual[0] {
            usual
        } else {
            right_dividers(tuning_fit, 0.0, 0.0)
        };
        // The divider after the title fits the title from `low` on, the track up to `high`.
        let low = TITLE_X + title + COLUMN_OFFSET;
        let high = tempo_div - track - pad;
        let track_div = if low <= high {
            track_at.clamp(low, high)
        } else {
            (TITLE_X + TITLE_SHARE * (tempo_div - TITLE_X)).clamp(high, low)
        };
        let between = |from: f64, to: f64| Column {
            x: from + COLUMN_OFFSET,
            width: (to - from - pad).max(0.0),
        };
        Self([
            Column {
                x: TITLE_X,
                width: (track_div - COLUMN_OFFSET - TITLE_X).max(0.0),
            },
            between(track_div, tempo_div),
            between(tempo_div, key_div),
            between(key_div, tuning_div),
            between(tuning_div, right + COLUMN_OFFSET),
        ])
    }

    /// Where the dividers stand, before each column but the title's.
    fn dividers(&self) -> impl Iterator<Item = f64> {
        self.0[1..].iter().map(|column| column.x - COLUMN_OFFSET)
    }
}

/// Bar 1's tempo as shown after the quarter note, e.g. `= 96`.
fn tempo_value(song: &Song) -> String {
    song.bars
        .first()
        .map_or_else(String::new, |bar| format!("= {}", bar.tempo_bpm))
}

/// Bar 1's key and meter, e.g. `E minor · 4/4`.
fn key_value(song: &Song) -> String {
    song.bars.first().map_or_else(String::new, |bar| {
        format!(
            "{} · {}/{}",
            bar.key.label(),
            bar.meter.numerator,
            bar.meter.denominator
        )
    })
}

/// The line under the title: the subtitle and the artist, as far as the song has them.
fn under_title(song: &Song) -> String {
    [&*song.subtitle, &*song.artist]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The tuning's name and strings, and the capo when there is one.
fn tuning_value(track: &Track) -> String {
    let tuning = tuning_label(track.tuning);
    match track.capo {
        0 => tuning,
        capo => format!("{tuning} · Capo {capo}"),
    }
}

/// The preset name and the open strings from string 6 up to string 1.
fn tuning_label(tuning: Tuning) -> String {
    let names = tuning
        .open_midi
        .iter()
        .rev()
        .map(|&midi| PITCH_CLASSES[usize::from(midi % 12)])
        .collect::<Vec<_>>()
        .join(" ");
    format!("{} — {names}", tuning.label())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{Key, Mode, sample_song, tuning_preset};

    #[test]
    fn a_tuning_shows_its_preset_name_and_strings() {
        assert_eq!(tuning_label(Tuning::STANDARD), "Standard — E A D G B E");
        let drop_d = tuning_preset("drop_d").unwrap();
        assert_eq!(tuning_label(drop_d), "Drop D — D A D G B E");
        let custom = Tuning {
            open_midi: [65, 60, 56, 51, 46, 41],
        };
        assert_eq!(tuning_label(custom), "Custom — F A♯ D♯ G♯ C F");
    }

    /// Where each of the five texts may end stays left of where the next one starts.
    fn assert_apart(columns: &Columns) {
        for pair in columns.0.windows(2) {
            assert!(pair[0].x + pair[0].width < pair[1].x, "{columns:?}");
        }
    }

    #[test]
    fn short_names_keep_the_usual_columns() {
        let columns = Columns::of(1140.0, [200.0, 80.0, 50.0, 90.0, 160.0]);
        let starts = columns.0.map(|column| column.x);
        assert_eq!(starts, [32.0, 430.0, 638.0, 768.0, 898.0]);
    }

    #[test]
    fn a_long_title_takes_the_room_a_short_track_name_leaves() {
        let columns = Columns::of(1140.0, [480.0, 60.0, 50.0, 90.0, 160.0]);
        assert_apart(&columns);
        assert!(columns.0[0].width >= 480.0 && columns.0[1].width >= 60.0);
    }

    #[test]
    fn names_that_cannot_both_fit_share_the_room() {
        let columns = Columns::of(1140.0, [900.0, 400.0, 50.0, 90.0, 160.0]);
        assert_apart(&columns);
        let [title, track, ..] = columns.0;
        assert!(
            title.width > track.width && track.width > 100.0,
            "{columns:?}"
        );
    }

    #[test]
    fn the_right_columns_give_up_spare_room_to_long_names() {
        let columns = Columns::of(1140.0, [900.0, 400.0, 50.0, 90.0, 160.0]);
        assert_apart(&columns);
        let [.., tempo, key, tuning] = columns.0;
        assert_eq!((tempo.width, key.width, tuning.width), (50.0, 90.0, 160.0));
    }

    #[test]
    fn a_long_tuning_moves_the_columns_before_it_left() {
        let columns = Columns::of(1140.0, [200.0, 80.0, 50.0, 90.0, 300.0]);
        assert_apart(&columns);
        let tuning = columns.0[4];
        assert!(tuning.width >= 300.0 && tuning.x + tuning.width <= 1140.0 - 32.0);
    }

    #[test]
    fn the_artist_stands_under_the_title_after_a_subtitle() {
        let mut song = sample_song();
        (song.subtitle, song.artist) = (String::new(), "The Lively Ones".into());
        assert_eq!(under_title(&song), "The Lively Ones");
        song.subtitle = "Surf classic".into();
        assert_eq!(under_title(&song), "Surf classic · The Lively Ones");
        song.artist.clear();
        assert_eq!(under_title(&song), "Surf classic");
    }

    #[test]
    fn a_capo_is_named_only_when_set() {
        let mut track = sample_song().tracks.remove(0);
        assert_eq!(tuning_value(&track), "Standard — E A D G B E");
        track.capo = 2;
        assert_eq!(tuning_value(&track), "Standard — E A D G B E · Capo 2");
    }

    #[test]
    fn tempo_key_and_meter_are_bar_ones() {
        let mut song = sample_song();
        song.bars[1].tempo_bpm = 140;
        assert_eq!(tempo_value(&song), "= 96");
        assert_eq!(key_value(&song), "E minor · 4/4");
        song.bars[0].key = Key::new(-5, Mode::Major).unwrap();
        assert_eq!(key_value(&song), "D♭ major · 4/4");
        song.bars.clear();
        assert_eq!((tempo_value(&song), key_value(&song)), Default::default());
    }

    #[test]
    fn an_untitled_song_has_no_title_and_a_song_without_tracks_only_the_line() {
        let width = |_, text: &str| text.chars().count() as f64;
        let mut song = sample_song();
        let titled = |items: &[HeaderItem]| {
            let title = |item: &HeaderItem| {
                matches!(
                    item,
                    HeaderItem::Text {
                        role: HeaderRole::Title,
                        ..
                    }
                )
            };
            items.iter().any(title)
        };
        assert!(titled(&header_items(&song, 0, 142.5, width)));
        for name in [&mut song.title, &mut song.subtitle, &mut song.artist] {
            name.clear();
        }
        assert!(!titled(&header_items(&song, 0, 142.5, width)));
        song.tracks.clear();
        let bare = header_items(&song, 0, 142.5, width);
        assert!(matches!(
            bare[..],
            [HeaderItem::Rule { divider: false, .. }]
        ));
    }
}
