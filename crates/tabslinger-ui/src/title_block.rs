//! The paper header: title, subtitle and the track information row.

use rune::tok::TextStyle;
use rune::{Color, El};
use rune_kit::Kit;
use tabslinger_core::{Song, Track, Tuning};

use crate::score_text::{cut_text, music_glyph, placed_text};
use crate::score_view::ScoreView;
use crate::tabslinger_theme::HEADER_FONT;

/// Design points per staff space in the header mockup.
const DESIGN_POINTS_PER_SPACE: f32 = 8.0;
const LINE_HEIGHT_FACTOR: f32 = 1.25;

const TITLE_X: f32 = 32.0;
const TITLE_BASELINE: f32 = 35.0;
const TITLE_SIZE: f32 = 26.0;
const TITLE_WEIGHT: f32 = 700.0;

/// The subtitle's italic stands this far in from the title.
const SUBTITLE_INSET: f32 = 1.0;
const SUBTITLE_BASELINE: f32 = 55.0;
const SUBTITLE_SIZE: f32 = 13.0;
const SUBTITLE_WEIGHT: f32 = 400.0;

const RULE_Y: f32 = 69.0;
const RULE_THICKNESS: f32 = 1.0;

const DIVIDER_TOP: f32 = 18.0;
const DIVIDER_BOTTOM: f32 = 57.0;
/// Where the four column dividers stand while every text fits.
const DIVIDERS: [f32; 4] = [416.0, 624.0, 754.0, 884.0];
/// Room between a divider and the texts beside it.
const COLUMN_OFFSET: f32 = 14.0;
/// The title's share of the room when it and the track name are both too long.
const TITLE_SHARE: f32 = 2.0 / 3.0;
/// Room past a measured text, so that rounding never cuts one that fits.
const FIT_SLACK: f32 = 1.0;
const LABEL_BASELINE: f32 = 28.0;
const LABEL_SIZE: f32 = 8.5;
const LABEL_WEIGHT: f32 = 700.0;
const VALUE_BASELINE: f32 = 49.0;
const VALUE_SIZE: f32 = 13.5;
const VALUE_WEIGHT: f32 = 600.0;

/// Size of the tempo's quarter note glyph, and the room up to the text after it.
const NOTE_EM: f32 = 17.0;
const NOTE_ADVANCE: f32 = 9.0;
/// SMuFL metNoteQuarterUp.
const METRONOME_QUARTER: char = '\u{ECA5}';

const PITCH_CLASSES: [&str; 12] = [
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];

/// The room of one text of the header, in design points.
#[derive(Clone, Copy, Debug)]
struct Column {
    x: f32,
    width: f32,
}

/// The title, track, tempo, key and tuning columns.
#[derive(Debug)]
struct Columns([Column; 5]);

impl Columns {
    /// Columns on paper `paper` wide for texts that want these widths. Tempo, key and
    /// tuning take what they need from the right; the title and track name share the rest.
    /// Those three give up their spare room when the title and track name need it.
    fn of(paper: f32, [title, track, tempo, key, tuning]: [f32; 5]) -> Self {
        let right = paper - TITLE_X;
        let [track_at, tempo_at, key_at, tuning_at] = DIVIDERS;
        let pad = 2.0 * COLUMN_OFFSET;
        let tuning_fit = right - tuning - COLUMN_OFFSET;
        let right_dividers = |tuning_div: f32, key_least: f32, tempo_least: f32| {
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
        let between = |from: f32, to: f32| Column {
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
    fn dividers(&self) -> impl Iterator<Item = f32> {
        self.0[1..].iter().map(|column| column.x - COLUMN_OFFSET)
    }
}

/// The title block with its text baselines measured at the display scale.
pub(crate) fn title_block(doc: &ScoreView, kit: &Kit, points_per_space: f32, scale: f32) -> El {
    let unit = points_per_space / DESIGN_POINTS_PER_SPACE;
    let song = &doc.song;
    let under_title = under_title(song);
    let ink = kit.c.black;
    let secondary = kit.c.text_muted;
    let rule_color = kit.c.border_strong;

    let mut root = rune::el()
        .key("title-block")
        .w_full()
        .h(doc.layout.options.header_height as f32 * points_per_space)
        .shrink_by(0.0);

    let title_style = TextStyle::new(TITLE_SIZE * unit, TITLE_WEIGHT)
        .family(HEADER_FONT)
        .lh(TITLE_SIZE * unit * LINE_HEIGHT_FACTOR);
    let subtitle_style = TextStyle::new(SUBTITLE_SIZE * unit, SUBTITLE_WEIGHT)
        .family(HEADER_FONT)
        .lh(SUBTITLE_SIZE * unit * LINE_HEIGHT_FACTOR)
        .italic();
    let label_style = TextStyle::new(LABEL_SIZE * unit, LABEL_WEIGHT)
        .family(kit.ty.ui.family)
        .lh(LABEL_SIZE * unit * LINE_HEIGHT_FACTOR);
    let value_style = TextStyle::new(VALUE_SIZE * unit, VALUE_WEIGHT)
        .family(HEADER_FONT)
        .lh(VALUE_SIZE * unit * LINE_HEIGHT_FACTOR);

    let paper = doc.paper_width as f32 * DESIGN_POINTS_PER_SPACE;
    let track = song.tracks.get(doc.track());
    let values = track.map(|track| {
        [
            ("TRACK", track.name.clone()),
            ("TEMPO", tempo_value(song)),
            ("KEY", key_value(song)),
            ("TUNING", tuning_value(track)),
        ]
    });
    let wanted = |text: &str, style| rune::text::advance(text, style) / unit + FIT_SLACK;
    let mut wants = [0.0; 5];
    wants[0] =
        wanted(&song.title, title_style).max(wanted(&under_title, subtitle_style) + SUBTITLE_INSET);
    for (want, (label, value)) in wants[1..].iter_mut().zip(values.iter().flatten()) {
        let glyph = if *label == "TEMPO" { NOTE_ADVANCE } else { 0.0 };
        *want = wanted(value, value_style) + glyph;
    }
    let columns = Columns::of(paper, wants);

    let title = columns.0[0];
    if !song.title.is_empty() {
        let at = (title.x * unit, TITLE_BASELINE * unit);
        root = root.child(cut_text(
            placed_text(&song.title, at.0, at.1, title_style, scale, ink),
            title.width * unit,
        ));
    }
    if !under_title.is_empty() {
        let x = (title.x + SUBTITLE_INSET) * unit;
        let y = SUBTITLE_BASELINE * unit;
        root = root.child(cut_text(
            placed_text(&under_title, x, y, subtitle_style, scale, secondary),
            (title.width - SUBTITLE_INSET) * unit,
        ));
    }

    root = root.child(box_el(
        TITLE_X * unit,
        RULE_Y * unit,
        (paper - 2.0 * TITLE_X) * unit,
        RULE_THICKNESS * unit,
        rule_color,
    ));

    let Some(values) = values else {
        return root;
    };

    for x in columns.dividers() {
        root = root.child(box_el(
            x * unit,
            DIVIDER_TOP * unit,
            RULE_THICKNESS * unit,
            (DIVIDER_BOTTOM - DIVIDER_TOP) * unit,
            kit.c.border_base,
        ));
    }

    for (column, (label, value)) in columns.0[1..].iter().zip(values) {
        let mut x = column.x * unit;
        let mut width = column.width * unit;
        root = root.child(placed_text(
            label,
            x,
            LABEL_BASELINE * unit,
            label_style,
            scale,
            kit.c.text_faint,
        ));
        if value.is_empty() {
            continue;
        }
        if label == "TEMPO" {
            root = root.child(music_glyph(
                METRONOME_QUARTER,
                x,
                VALUE_BASELINE * unit,
                NOTE_EM * unit,
                scale,
                ink,
            ));
            x += NOTE_ADVANCE * unit;
            width -= NOTE_ADVANCE * unit;
        }
        let text = placed_text(&value, x, VALUE_BASELINE * unit, value_style, scale, ink);
        root = root.child(cut_text(text, width));
    }
    root
}

fn box_el(x: f32, y: f32, width: f32, height: f32, color: Color) -> El {
    rune::el().absolute(x, y).size(width, height).fill(color)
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
}
