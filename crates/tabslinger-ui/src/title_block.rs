//! The paper header: title, subtitle and the track information row.

use rune::tok::TextStyle;
use rune::{Color, El};
use rune_kit::Kit;
use tabslinger_core::{Song, Track, Tuning};

use crate::score_text::{HEADER_FONT, music_glyph, placed_text};
use crate::score_view::ScoreView;

/// Design points per staff space in the header mockup.
const DESIGN_POINTS_PER_SPACE: f32 = 8.0;
const LINE_HEIGHT_FACTOR: f32 = 1.25;

const TITLE_X: f32 = 32.0;
const TITLE_BASELINE: f32 = 35.0;
const TITLE_SIZE: f32 = 26.0;
const TITLE_WEIGHT: f32 = 700.0;

const SUBTITLE_X: f32 = 33.0;
const SUBTITLE_BASELINE: f32 = 55.0;
const SUBTITLE_SIZE: f32 = 13.0;
const SUBTITLE_WEIGHT: f32 = 400.0;

const RULE_X: f32 = 32.0;
const RULE_Y: f32 = 69.0;
const RULE_THICKNESS: f32 = 1.0;

const DIVIDER_TOP: f32 = 18.0;
const DIVIDER_BOTTOM: f32 = 57.0;
const DIVIDERS: [f32; 4] = [416.0, 624.0, 754.0, 884.0];
const COLUMN_OFFSET: f32 = 14.0;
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

/// The title block with its text baselines measured at the display scale.
pub(crate) fn title_block(doc: &ScoreView, kit: &Kit, points_per_space: f32, scale: f32) -> El {
    let unit = points_per_space / DESIGN_POINTS_PER_SPACE;
    let song = &doc.song;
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
    if !song.title.is_empty() {
        root = root.child(placed_text(
            &song.title,
            TITLE_X * unit,
            TITLE_BASELINE * unit,
            title_style,
            scale,
            ink,
        ));
    }

    let subtitle_style = TextStyle::new(SUBTITLE_SIZE * unit, SUBTITLE_WEIGHT)
        .family(HEADER_FONT)
        .lh(SUBTITLE_SIZE * unit * LINE_HEIGHT_FACTOR)
        .italic();
    if !song.subtitle.is_empty() {
        root = root.child(placed_text(
            &song.subtitle,
            SUBTITLE_X * unit,
            SUBTITLE_BASELINE * unit,
            subtitle_style,
            scale,
            secondary,
        ));
    }

    root = root.child(box_el(
        RULE_X * unit,
        RULE_Y * unit,
        doc.paper_width as f32 * points_per_space - 2.0 * RULE_X * unit,
        RULE_THICKNESS * unit,
        rule_color,
    ));

    let Some(track) = song.tracks.get(doc.track()) else {
        return root;
    };

    for x in DIVIDERS {
        root = root.child(box_el(
            x * unit,
            DIVIDER_TOP * unit,
            RULE_THICKNESS * unit,
            (DIVIDER_BOTTOM - DIVIDER_TOP) * unit,
            kit.c.border_base,
        ));
    }

    let label_style = TextStyle::new(LABEL_SIZE * unit, LABEL_WEIGHT)
        .family(kit.ty.ui.family)
        .lh(LABEL_SIZE * unit * LINE_HEIGHT_FACTOR);
    let value_style = TextStyle::new(VALUE_SIZE * unit, VALUE_WEIGHT)
        .family(HEADER_FONT)
        .lh(VALUE_SIZE * unit * LINE_HEIGHT_FACTOR);
    let values = [
        ("TRACK", track.name.clone()),
        ("TEMPO", tempo_value(song)),
        ("KEY", key_value(song)),
        ("TUNING", tuning_value(track)),
    ];
    for (divider, (label, value)) in DIVIDERS.into_iter().zip(values) {
        let x = (divider + COLUMN_OFFSET) * unit;
        root = root.child(placed_text(
            label,
            x,
            LABEL_BASELINE * unit,
            label_style,
            scale,
            kit.c.text_faint,
        ));
        if !value.is_empty() {
            let mut x = x;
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
            }
            root = root.child(placed_text(
                &value,
                x,
                VALUE_BASELINE * unit,
                value_style,
                scale,
                ink,
            ));
        }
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
