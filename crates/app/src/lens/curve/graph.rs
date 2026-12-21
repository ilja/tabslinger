//! The graph itself: grid and labels, the curve and its points, and the strip that names
//! and moves its stretches.

use rune::tok::TextStyle;
use rune::{Color, El, LineCap, Path, Shape, StrokeStyle};
use tabslinger_core::{CurveSegment, CurveTab, SegmentKind, TimeAxis, pitch_label};
use tabslinger_ui::{frame_text, mono_text};

use crate::lens::LensContext;
use crate::lens::curve::{CurveLens, drag};
use crate::lens::curve_plot::{
    PLOT_HEIGHT, PLOT_LEFT, PLOT_TOP, PLOT_WIDTH, PitchScale, line, position, x_of,
};

pub const GRAPH_WIDTH: f32 = 336.0;
pub const GRAPH_HEIGHT: f32 = 134.0;
const HINT_GAP: f32 = 3.0;
const HINT_SIZE: f32 = 10.6;

/// Room under the plot: the strip of stretches, then the time labels.
const STRIP_TOP: f32 = 99.0;
const STRIP_HEIGHT: f32 = 16.0;
const STRIP_RADIUS: f32 = 4.0;
const STRIP_INSET: f32 = 1.5;
const NAME_SIZE: f32 = 9.5;
const NAME_WEIGHT: f32 = 600.0;
const NAME_GAP: f32 = 5.0;
const ARROWS_LENGTH: f32 = 10.0;
/// Room a stretch's grips take at each end.
const GRIP_ROOM: f32 = 8.0;
const TICK_TOP: f32 = 117.0;
const TICK_HEIGHT: f32 = 4.0;
const AXIS_BASE: f32 = 122.0;
const AXIS_HEIGHT: f32 = 11.0;
const AXIS_LABEL_WIDTH: f32 = 70.0;
const PITCH_LABEL_WIDTH: f32 = 29.0;
const LABEL_HEIGHT: f32 = 12.0;
const POINT_RADIUS: f32 = 4.6;
const SELECTED_RADIUS: f32 = 5.8;
const HALO_RADIUS: f32 = 11.0;
const ARROW_REACH: f32 = 19.5;
const ARROW_LENGTH: f32 = 5.0;
const ARROW_HALF: f32 = 3.2;
const CHIP_HEIGHT: f32 = 20.0;
const CHIP_CHARACTER: f32 = 6.0;
const CHIP_PADDING: f32 = 10.0;
const CHIP_REACH: f32 = 24.0;
/// The chip may reach into the gap beside the graph.
const CHIP_OVERHANG: f32 = 12.0;
const CURVE_WIDTH: f32 = 2.2;

pub fn graph(lens: &CurveLens, axis: &TimeAxis, context: &LensContext) -> El {
    let scale = lens.scale();
    let mut graph = rune::el()
        .size(GRAPH_WIDTH, GRAPH_HEIGHT)
        .shrink_by(0.0)
        .child(
            rune::canvas(backdrop(lens, axis, scale, context))
                .absolute(0.0, 0.0)
                .size(GRAPH_WIDTH, GRAPH_HEIGHT),
        );
    graph = graph.children(pitch_labels(lens.draft.tab(), scale, context));
    graph = graph.children(stretch_names(lens, context));
    graph = graph.children(time_labels(axis, context));
    let top_of_plot = PLOT_TOP - HALO_RADIUS;
    graph = graph
        .child(
            rune::el()
                .key("curve-graph")
                .absolute(0.0, top_of_plot)
                .size(GRAPH_WIDTH, STRIP_TOP - top_of_plot)
                .on_drag(drag(CurveLens::press_plot, top_of_plot)),
        )
        .child(
            rune::el()
                .key("curve-strip")
                .absolute(0.0, STRIP_TOP)
                .size(GRAPH_WIDTH, STRIP_HEIGHT)
                .on_drag(drag(|lens, at| lens.press_strip(at[0]), STRIP_TOP)),
        )
        .children(point_marks(lens, scale))
        .child(
            rune::canvas(curve_shape(lens, scale, context))
                .absolute(0.0, 0.0)
                .size(GRAPH_WIDTH, GRAPH_HEIGHT),
        );
    if let Some(chip) = value_chip(lens, axis, scale, context) {
        graph = graph.child(chip);
    }
    rune::col()
        .shrink_by(0.0)
        .gap(HINT_GAP)
        .child(graph)
        .child(drag_hint(context))
}

fn drag_hint(context: &LensContext) -> El {
    let muted = context.kit.c.text_muted;
    let strong = context.kit.c.text_base;
    let words = [
        ("Drag a point", 600.0, strong),
        (" for pitch and time. ", 400.0, muted),
        ("Drag a bar", 600.0, strong),
        (" to move that part.", 400.0, muted),
    ];
    rune::row()
        .children(words.map(|(text, weight, color)| frame_text(text, HINT_SIZE, weight, color)))
}

/// The plot's ground, grid, the ticks under it and the stretches' bars.
fn backdrop(lens: &CurveLens, axis: &TimeAxis, scale: PitchScale, context: &LensContext) -> Shape {
    let LensContext { kit, chrome, .. } = *context;
    let plot = [PLOT_LEFT, PLOT_TOP, PLOT_WIDTH, PLOT_HEIGHT];
    let mut shape = Shape::new().rounded_rect(plot, 0.0, chrome.inset_well);
    let grid = |strong: bool| {
        if strong {
            chrome.strong_border
        } else {
            kit.c.border_base
        }
    };
    let whole = if lens.draft.tab() == CurveTab::Bend {
        4
    } else {
        0
    };
    for pitch in grid_pitches(scale) {
        let y = scale.y(pitch);
        let color = grid(pitch == 0 || pitch == whole);
        shape = shape.rect([PLOT_LEFT, y - 0.5, PLOT_WIDTH, 1.0], color);
    }
    let beats: Vec<f64> = axis.marks().into_iter().map(|(time, _)| time).collect();
    for step in 0..=12_u8 {
        let x = x_of(f32::from(step));
        let strong = beats
            .iter()
            .any(|&time| (time - f64::from(step)).abs() < 0.5);
        shape = shape.rect([x - 0.5, PLOT_TOP, 1.0, PLOT_HEIGHT], grid(strong));
    }
    for &time in &beats {
        let x = x_of(time as f32);
        shape = shape.rect([x - 0.5, TICK_TOP, 1.0, TICK_HEIGHT], chrome.strong_border);
    }
    stretches(lens).into_iter().fold(shape, |shape, stretch| {
        paint_stretch(shape, &stretch, context)
    })
}

/// One stretch as the strip shows it.
struct Stretch {
    left: f32,
    width: f32,
    name: &'static str,
    /// Where the name starts and the arrows' middle, centred together; the arrows stand
    /// alone when the name does not fit.
    name_at: Option<f32>,
    arrows_at: f32,
}

fn stretches(lens: &CurveLens) -> Vec<Stretch> {
    let tab = lens.draft.tab();
    let segments = lens.draft.curve().segments();
    let stretch = |segment: &CurveSegment| {
        let from = x_of(f32::from(segment.from.time));
        let left = from + STRIP_INSET;
        let width = x_of(f32::from(segment.to.time)) - STRIP_INSET - left;
        let name = match (tab, segment.kind) {
            (_, SegmentKind::Hold) => "hold",
            (CurveTab::Bend, SegmentKind::Rise) => "bend",
            (CurveTab::Bend, SegmentKind::Fall) => "release",
            (CurveTab::Whammy, SegmentKind::Rise) => "return",
            (CurveTab::Whammy, SegmentKind::Fall) => "dive",
        };
        let name_width = rune::text::advance(name, TextStyle::new(NAME_SIZE, NAME_WEIGHT));
        let group = name_width + NAME_GAP + ARROWS_LENGTH;
        let name_at = (group + 2.0 * GRIP_ROOM <= width).then(|| left + (width - group) / 2.0);
        let arrows_at = name_at.map_or(left + width / 2.0, |start| {
            start + group - ARROWS_LENGTH / 2.0
        });
        Stretch {
            left,
            width,
            name,
            name_at,
            arrows_at,
        }
    };
    segments.iter().map(stretch).collect()
}

fn grid_pitches(scale: PitchScale) -> impl Iterator<Item = i8> {
    let step = scale.grid_step();
    (scale.low..=scale.high).filter(move |pitch| pitch % step == 0)
}

/// One stretch's bar: its grips at the ends and the arrows that say it moves.
fn paint_stretch(shape: Shape, stretch: &Stretch, context: &LensContext) -> Shape {
    let LensContext { chrome, .. } = *context;
    let Stretch {
        left,
        width,
        arrows_at,
        ..
    } = *stretch;
    let inner = [
        left + 1.0,
        STRIP_TOP + 1.0,
        (width - 2.0).max(0.0),
        STRIP_HEIGHT - 2.0,
    ];
    let mut shape = shape
        .rounded_rect(
            [left, STRIP_TOP, width, STRIP_HEIGHT],
            STRIP_RADIUS,
            chrome.accent.alpha(0.45),
        )
        .rounded_rect(inner, STRIP_RADIUS - 1.0, chrome.control_fill);
    if width < ARROWS_LENGTH + 2.0 * GRIP_ROOM {
        return shape;
    }
    let middle = STRIP_TOP + STRIP_HEIGHT / 2.0;
    for x in [left + 5.0, left + width - 5.0] {
        for y in [middle - 3.0, middle, middle + 3.0] {
            shape = shape.rounded_rect([x - 1.0, y - 1.0, 2.0, 2.0], 1.0, chrome.accent_text);
        }
    }
    let half = ARROWS_LENGTH / 2.0;
    let (start, end) = (arrows_at - half, arrows_at + half);
    let mark = Path::new()
        .move_to([start, middle])
        .line_to([end, middle])
        .move_to([start + 3.0, middle - 3.0])
        .line_to([start, middle])
        .line_to([start + 3.0, middle + 3.0])
        .move_to([end - 3.0, middle - 3.0])
        .line_to([end, middle])
        .line_to([end - 3.0, middle + 3.0]);
    shape.stroke_path(&mark, 1.2, LineCap::Round, chrome.accent_text)
}

/// The curve over its shaded area, the guide to the selected point and the points.
fn curve_shape(lens: &CurveLens, scale: PitchScale, context: &LensContext) -> Shape {
    let LensContext { chrome, .. } = *context;
    let curve = lens.draft.curve();
    let positions: Vec<[f32; 2]> = curve
        .points()
        .iter()
        .map(|&point| position(point, scale))
        .collect();
    let path = line(&positions);
    let floor = scale.y(0);
    let area = path
        .clone()
        .line_to([x_of(12.0), floor])
        .line_to([x_of(0.0), floor])
        .close();
    let selected = positions[curve.selected()];
    let guide = Path::new()
        .move_to(selected)
        .line_to([selected[0], PLOT_TOP + PLOT_HEIGHT + 6.0]);
    let dashes = StrokeStyle::new().with_dash_array([2.0, 3.0]);
    let mut shape = Shape::new()
        .fill_path(&area, chrome.accent.alpha(0.16))
        .stroke_path(&path, CURVE_WIDTH, LineCap::Round, chrome.accent)
        .stroke_path_styled(&guide, 1.0, &dashes, chrome.accent.alpha(0.8));
    for (index, &at) in positions.iter().enumerate() {
        if index != curve.selected() {
            shape = disc(shape, at, POINT_RADIUS + 1.0, chrome.accent);
            shape = disc(shape, at, POINT_RADIUS - 1.0, chrome.panel);
        }
    }
    paint_selected(shape, selected, context)
}

/// The selected point with its halo and the four arrows of where it can go.
fn paint_selected(shape: Shape, at: [f32; 2], context: &LensContext) -> Shape {
    let LensContext { chrome, .. } = *context;
    let light = chrome.accent_weak;
    let [x, y] = at;
    let mut shape = disc(shape, at, HALO_RADIUS, chrome.accent.alpha(0.25));
    shape = disc(shape, at, SELECTED_RADIUS + 0.9, light);
    shape = disc(shape, at, SELECTED_RADIUS - 0.9, chrome.accent);
    let tip = ARROW_REACH;
    let base = ARROW_REACH - ARROW_LENGTH;
    for [dx, dy] in [[0.0, -1.0], [0.0, 1.0], [-1.0, 0.0], [1.0, 0.0]] {
        let side = [dy * ARROW_HALF, dx * ARROW_HALF];
        let corners = [
            [x + dx * tip, y + dy * tip],
            [x + dx * base + side[0], y + dy * base + side[1]],
            [x + dx * base - side[0], y + dy * base - side[1]],
        ];
        shape = shape.fill(corners, light);
    }
    shape
}

fn disc(shape: Shape, [x, y]: [f32; 2], radius: f32, color: Color) -> Shape {
    let rect = [x - radius, y - radius, radius * 2.0, radius * 2.0];
    shape.rounded_rect(rect, radius, color)
}

/// A named, unpainted box over each point, for assistive technology.
fn point_marks(lens: &CurveLens, scale: PitchScale) -> Vec<El> {
    let tab = lens.draft.tab();
    let points = lens.draft.curve().points();
    points
        .iter()
        .enumerate()
        .map(|(index, &point)| {
            let [x, y] = position(point, scale);
            let name = format!(
                "Point {}: {} at step {}",
                index + 1,
                pitch_label(tab, point.quarter_tones),
                point.time
            );
            rune::el()
                .key(format!("curve-point-{index}"))
                .label(name)
                .absolute(x - POINT_RADIUS, y - POINT_RADIUS)
                .size(POINT_RADIUS * 2.0, POINT_RADIUS * 2.0)
        })
        .collect()
}

fn pitch_labels(tab: CurveTab, scale: PitchScale, context: &LensContext) -> Vec<El> {
    let LensContext { kit, .. } = *context;
    grid_pitches(scale)
        .map(|pitch| {
            let full = tab == CurveTab::Bend && pitch == 4;
            let (weight, color) = if full {
                (700.0, kit.c.text_base)
            } else {
                (500.0, kit.c.text_muted)
            };
            rune::row()
                .absolute(0.0, scale.y(pitch) - LABEL_HEIGHT / 2.0)
                .size(PITCH_LABEL_WIDTH, LABEL_HEIGHT)
                .items_center()
                .justify_end()
                .child(frame_text(pitch_label(tab, pitch), 9.5, weight, color))
        })
        .collect()
}

fn stretch_names(lens: &CurveLens, context: &LensContext) -> Vec<El> {
    let LensContext { kit, .. } = *context;
    stretches(lens)
        .into_iter()
        .filter_map(|stretch| {
            let left = stretch.name_at?;
            let name = frame_text(stretch.name, NAME_SIZE, NAME_WEIGHT, kit.c.text_base);
            Some(
                rune::row()
                    .absolute(left, STRIP_TOP)
                    .h(STRIP_HEIGHT)
                    .items_center()
                    .child(name),
            )
        })
        .collect()
}

/// The first label starts at its tick, the last ends there, the others are centred.
fn time_labels(axis: &TimeAxis, context: &LensContext) -> Vec<El> {
    let LensContext { kit, .. } = *context;
    let marks = axis.marks();
    let last = marks.len() - 1;
    // A long note names every other beat.
    let every = if marks.len() > 5 { 2 } else { 1 };
    marks
        .into_iter()
        .enumerate()
        // The label beside the end makes way for it when only every other one shows.
        .filter(|&(index, _)| {
            index == last || (index % every == 0 && (every == 1 || index + 1 != last))
        })
        .map(|(index, (time, label))| {
            let x = x_of(time as f32);
            let row = rune::row().size(AXIS_LABEL_WIDTH, AXIS_HEIGHT);
            let row = if index == 0 {
                row.absolute(x, AXIS_BASE)
            } else if index == last {
                row.absolute(x - AXIS_LABEL_WIDTH, AXIS_BASE).justify_end()
            } else {
                row.absolute(x - AXIS_LABEL_WIDTH / 2.0, AXIS_BASE)
                    .justify_center()
            };
            row.child(mono_text(label, 9.0, 500.0, kit.c.text_muted))
        })
        .collect()
}

/// While a point is held, its pitch and beat beside it.
fn value_chip(
    lens: &CurveLens,
    axis: &TimeAxis,
    scale: PitchScale,
    context: &LensContext,
) -> Option<El> {
    lens.gesture.as_ref()?;
    let LensContext { kit, chrome, .. } = *context;
    let curve = lens.draft.curve();
    let point = curve.points()[curve.selected()];
    let [x, y] = position(point, scale);
    let text = format!(
        "{} · {}",
        pitch_label(lens.draft.tab(), point.quarter_tones),
        axis.beat_text(f64::from(point.time))
    );
    let width = text.chars().count() as f32 * CHIP_CHARACTER + CHIP_PADDING;
    let left = if x + CHIP_REACH + width <= GRAPH_WIDTH + CHIP_OVERHANG {
        x + CHIP_REACH
    } else {
        x - CHIP_REACH - width
    };
    let chip = rune::row()
        .key("curve-chip")
        .absolute(left, y - CHIP_HEIGHT / 2.0)
        .size(width, CHIP_HEIGHT)
        .center()
        .radius(STRIP_RADIUS)
        .fill(chrome.status_bar)
        .border(1.0, chrome.accent.alpha(0.7))
        .child(mono_text(text, 10.0, 500.0, kit.c.text_base));
    Some(chip)
}
