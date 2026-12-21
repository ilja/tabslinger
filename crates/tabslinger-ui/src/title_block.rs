//! The paper header: title, subtitle and the track information row.

use rune::tok::{Family, TextStyle};
use rune::{Color, El};
use rune_kit::Kit;
use tabslinger_core::{Song, Tuning};

use crate::score_text::placed_text;
use crate::score_view::ScoreView;

/// Design points per staff space in the header mockup.
const DESIGN_POINTS_PER_SPACE: f32 = 8.0;
/// Serif face for the title and values, with fallbacks.
const HEADER_FONT: Family = Family::Named("Iowan Old Style, Palatino, Georgia, serif");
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

    let Some(track) = song.tracks.first() else {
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
        ("TEMPO", tempo_value(song.tempo_bpm)),
        ("KEY", key_value(song)),
        ("TUNING", tuning_label(track.tuning)),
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

/// Tempo as shown in the header, e.g. `96 BPM`.
fn tempo_value(bpm: u16) -> String {
    format!("{bpm} BPM")
}

/// Key label and the first written meter, e.g. `E minor · 4/4`.
fn key_value(song: &Song) -> String {
    let meter = song
        .tracks
        .first()
        .and_then(|track| track.bars.first())
        .map(|bar| format!("{}/{}", bar.meter.numerator, bar.meter.denominator));
    match meter {
        Some(meter) => format!("{} · {meter}", song.key.label()),
        None => song.key.label(),
    }
}

/// Open strings from string 6 up to string 1, with `Standard — ` for standard tuning.
fn tuning_label(tuning: Tuning) -> String {
    let names = tuning
        .open_midi
        .iter()
        .rev()
        .map(|&midi| PITCH_CLASSES[usize::from(midi % 12)])
        .collect::<Vec<_>>()
        .join(" ");
    if tuning == Tuning::STANDARD {
        format!("Standard — {names}")
    } else {
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{Bar, Key, Mode, TimeSignature, Track};

    fn song(key: Key, bars: Vec<Bar>) -> Song {
        Song {
            title: String::new(),
            subtitle: String::new(),
            tempo_bpm: 96,
            key,
            tracks: vec![Track {
                name: "Lead".into(),
                tuning: Tuning::STANDARD,
                bars,
            }],
        }
    }

    fn bar(meter: TimeSignature) -> Bar {
        Bar {
            meter,
            voices: Vec::new(),
        }
    }

    #[test]
    fn standard_tuning_lists_high_to_low_named() {
        assert_eq!(tuning_label(Tuning::STANDARD), "Standard — E A D G B E");
    }

    #[test]
    fn alternate_tuning_has_no_standard_prefix() {
        let drop_d = Tuning {
            open_midi: [64, 59, 55, 50, 45, 38],
        };
        assert_eq!(tuning_label(drop_d), "D A D G B E");
    }

    #[test]
    fn pitch_classes_use_sharp_names() {
        let tuning = Tuning {
            open_midi: [65, 60, 56, 51, 46, 41],
        };
        assert_eq!(tuning_label(tuning), "F A♯ D♯ G♯ C F");
    }

    #[test]
    fn key_value_adds_first_meter_when_present() {
        let song = song(Key::E_MINOR, vec![bar(TimeSignature::COMMON)]);
        assert_eq!(key_value(&song), "E minor · 4/4");
        assert_eq!(tempo_value(song.tempo_bpm), "96 BPM");
    }

    #[test]
    fn key_value_omits_missing_meter() {
        let song = song(Key::E_MINOR, Vec::new());
        assert_eq!(key_value(&song), "E minor");
    }

    #[test]
    fn flat_key_uses_flat_tonic_name() {
        let flat = Key::new(-5, Mode::Major).expect("-5 fifths is a valid signature");
        assert_eq!(
            key_value(&song(flat, vec![bar(TimeSignature::COMMON)])),
            "D♭ major · 4/4"
        );
        let natural_minor = Key::new(0, Mode::Minor).expect("0 fifths is a valid signature");
        assert_eq!(key_value(&song(natural_minor, Vec::new())), "A minor");
    }
}
