//! The curves to start from, each with its number key and a small picture.

use rune::{Color, El, LineCap, Path, Shape, Tx};
use tabslinger_core::{CurveLensDraft, CurvePreset, CurveTab};
use tabslinger_ui::{KeyCapColors, bar_button, frame_text, key_cap, section_label};

use crate::app_state::AppState;
use crate::lens::LensContext;
use crate::lens::curve::CurveLens;

const HEIGHT: f32 = 150.0;
const INSET: f32 = 13.0;
const ROW_HEIGHT: f32 = 22.0;
const ROW_GAP: f32 = 1.0;
const ROW_RADIUS: f32 = 5.0;
const ROW_PADDING: (f32, f32) = (3.0, 6.0);
const PART_GAP: f32 = 7.0;
const PICTURE: (f32, f32) = (42.0, 16.0);
/// Top and bottom of a picture's curve.
const PICTURE_SPAN: (f32, f32) = (3.0, 13.0);
const EDITED_RADIUS: f32 = 3.0;

pub fn presets(draft: &CurveLensDraft, context: &LensContext) -> El {
    let LensContext { kit, chrome, .. } = *context;
    let rows = draft
        .tab()
        .presets()
        .into_iter()
        .zip(1..)
        .map(|(preset, number)| row(draft, preset, number, context));
    rune::col()
        .w(0.0)
        .grow(1.0)
        .h(HEIGHT)
        .pl(INSET)
        .border_sides([0.0, 0.0, 0.0, 1.0], chrome.control_border)
        .child(section_label("Start from", kit.c.text_base))
        .child(
            frame_text(
                "Examples. Pick one, then drag it.",
                10.4,
                400.0,
                kit.c.text_muted,
            )
            .mt(3.0)
            .mb(6.0),
        )
        .child(rune::col().w_full().gap(ROW_GAP).children(rows))
}

fn row(draft: &CurveLensDraft, preset: CurvePreset, number: u8, context: &LensContext) -> El {
    let LensContext { kit, chrome, .. } = *context;
    let index = usize::from(number - 1);
    let from = draft.preset() == Some(index);
    let picture_ink = if from {
        chrome.accent_text
    } else {
        kit.c.text_muted
    };
    let mut row = bar_button(&format!("preset-{number}"), preset.name, kit)
        .w_full()
        .h(ROW_HEIGHT)
        .items_center()
        .gap(PART_GAP)
        .pl(ROW_PADDING.0)
        .pr(ROW_PADDING.1)
        .radius(ROW_RADIUS)
        .checked(from)
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.change_lens(|lens: &mut CurveLens| lens.draft.use_preset(index));
        })
        .child(key_cap(&number.to_string(), KeyCapColors::of(chrome)))
        .child(frame_text(preset.name, 11.5, 400.0, kit.c.text_base));
    if from {
        row = row.fill(chrome.control_fill);
        if draft.changed_from_preset() {
            row = row.child(edited_chip(context));
        }
    }
    let shape = picture(&preset, draft.tab(), picture_ink, chrome.strong_border);
    row.child(rune::spacer())
        .child(rune::canvas(shape).size(PICTURE.0, PICTURE.1))
}

fn edited_chip(context: &LensContext) -> El {
    let chrome = context.chrome;
    rune::row()
        .key("preset-edited")
        .px(3.0)
        .radius(EDITED_RADIUS)
        .border(1.0, chrome.accent.alpha(0.45))
        .child(frame_text("edited", 9.0, 400.0, chrome.accent_text))
}

/// The preset's curve over its resting line.
fn picture(preset: &CurvePreset, tab: CurveTab, color: Color, rest: Color) -> Shape {
    let (width, _) = PICTURE;
    let (top, bottom) = PICTURE_SPAN;
    // A bend rises from the bottom; the whammy bar falls from the top.
    let (zero, far) = match tab {
        CurveTab::Bend => (bottom, top),
        CurveTab::Whammy => (top, bottom),
    };
    let reach = preset
        .draft
        .points()
        .iter()
        .map(|point| point.quarter_tones.unsigned_abs())
        .max()
        .unwrap_or(1)
        .max(match tab {
            CurveTab::Bend => 4,
            CurveTab::Whammy => 8,
        });
    let positions = preset.draft.points().iter().map(|point| {
        let x = 2.0 + f32::from(point.time) / 12.0 * (width - 4.0);
        let part = f32::from(point.quarter_tones.unsigned_abs()) / f32::from(reach);
        [x, zero + (far - zero) * part]
    });
    let resting = Path::new()
        .move_to([2.0, zero + 0.5])
        .line_to([width - 2.0, zero + 0.5]);
    Shape::new()
        .stroke_path(&resting, 1.0, LineCap::Butt, rest)
        .stroke_path(&eased(zero, positions), 1.6, LineCap::Round, color)
}

/// The curve in small: S-shaped between pitches, with a step up to a pre-bent start.
fn eased(zero: f32, mut positions: impl Iterator<Item = [f32; 2]>) -> Path {
    let Some(start) = positions.next() else {
        return Path::new();
    };
    let path = Path::new().move_to([start[0], zero]).line_to(start);
    positions
        .fold((path, start), |(path, from), to| {
            if from[0] == to[0] || from[1] == to[1] {
                return (path.line_to(to), to);
            }
            let middle = (from[0] + to[0]) / 2.0;
            (path.cubic_to([middle, from[1]], [middle, to[1]], to), to)
        })
        .0
}
