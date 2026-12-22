//! Drawing for the editing marks: ties, ghost rests, bar pills and the cursor overlay.

use rune::tok::{Family, TextStyle};
use rune::{Color, El, LineCap, LineJoin, Path, Shape, StrokeStyle};
use rune_kit::Kit;
use tabslinger_core::Address;
use tabslinger_engrave::{
    Bounds, CURSOR_COLUMN_RADIUS, CURSOR_FRET_RADIUS, CursorGeometry, DrawItem, GHOST_RADIUS,
    PILL_HEIGHT, PillTone, Point, Segment, SystemLayout, selection_bounds,
};

use crate::score_text::{centred_text, music_glyph, placed_text};

const LINE_HEIGHT_FACTOR: f32 = 1.25;

/// A box in staff spaces scaled to logical points.
pub(crate) fn scaled_box(at: Point, width: f64, height: f64, p: f32) -> [f32; 4] {
    [
        at.x as f32 * p,
        at.y as f32 * p,
        width as f32 * p,
        height as f32 * p,
    ]
}

/// A box in staff spaces scaled to logical points.
pub(crate) fn scaled_bounds(bounds: Bounds, p: f32) -> [f32; 4] {
    scaled_box(bounds.at, bounds.width, bounds.height, p)
}

/// A closed rounded rectangle path in logical points.
pub(crate) fn rounded_path(bounds: [f32; 4], radius: f32) -> Path {
    let [x, y, width, height] = bounds;
    let radius = radius
        .max(0.0)
        .min(width.abs() * 0.5)
        .min(height.abs() * 0.5);
    let right = x + width;
    let bottom = y + height;
    Path::new()
        .move_to([x + radius, y])
        .line_to([right - radius, y])
        .quad_to([right, y], [right, y + radius])
        .line_to([right, bottom - radius])
        .quad_to([right, bottom], [right - radius, bottom])
        .line_to([x + radius, bottom])
        .quad_to([x, bottom], [x, bottom - radius])
        .line_to([x, y + radius])
        .quad_to([x, y], [x + radius, y])
        .close()
}

/// Points scaled to logical points, in their order.
pub(crate) fn scaled_points(points: &[Point], p: f32) -> Vec<[f32; 2]> {
    points.iter().map(|&point| scaled_point(point, p)).collect()
}

fn scaled_point(point: Point, p: f32) -> [f32; 2] {
    [point.x as f32 * p, point.y as f32 * p]
}

/// A stroked path in logical points.
pub(crate) fn scaled_path(start: Point, segments: &[Segment], p: f32) -> Path {
    let at = |point| scaled_point(point, p);
    segments.iter().fold(
        Path::new().move_to(at(start)),
        |path, segment| match *segment {
            Segment::Line(end) => path.line_to(at(end)),
            Segment::Quad(control, end) => path.quad_to(at(control), at(end)),
        },
    )
}

/// How a path is stroked, with its lengths in staff spaces.
#[derive(Clone, Copy)]
pub(crate) struct StrokePen {
    pub(crate) thickness: f64,
    pub(crate) dash: Option<(f64, f64)>,
    pub(crate) color: Color,
}

/// Stroke a path with round caps and joins.
pub(crate) fn paint_stroke(
    shape: Shape,
    start: Point,
    segments: &[Segment],
    pen: StrokePen,
    p: f32,
) -> Shape {
    let mut style = StrokeStyle::new()
        .with_cap(LineCap::Round)
        .with_join(LineJoin::Round);
    if let Some((dash, gap)) = pen.dash {
        style = style.with_dash_array([dash as f32 * p, gap as f32 * p]);
    }
    shape.stroke_path_styled(
        &scaled_path(start, segments, p),
        pen.thickness as f32 * p,
        &style,
        pen.color,
    )
}

/// Fill a polygon.
pub(crate) fn paint_polygon(shape: Shape, points: &[Point], color: Color, p: f32) -> Shape {
    shape.fill(scaled_points(points, p), color)
}

/// Points of the full-pill check mark in logical points.
pub(crate) fn check_points(at: Point, label_len: usize, p: f32) -> [[f32; 2]; 3] {
    let ax = at.x + 1.0 + 0.7875 * label_len as f64 + 0.425;
    let ay = at.y + 1.1875;
    let local = [(0.0, 0.0), (0.375, 0.375), (1.0625, -0.4375)];
    local.map(|(dx, dy)| [(ax + dx) as f32 * p, (ay + dy) as f32 * p])
}

const PAD_WORDS: &str = "Space: pad";
/// From the pill's divider to its words, and the least room after them, in staff spaces.
const PAD_WORDS_INSET: f64 = 0.875;
const PAD_WORDS_END: f64 = 0.5;

fn pad_words_style(family: Family, p: f32) -> TextStyle {
    let size = 1.25 * p;
    TextStyle::new(size, 600.0)
        .family(family)
        .lh(size * LINE_HEIGHT_FACTOR)
}

/// The width of a short bar's pill in staff spaces: `width`, or more when its words need it.
fn short_pill_width(width: f64, label_len: usize, family: Family, p: f32) -> f64 {
    let words = rune::text::advance(PAD_WORDS, pad_words_style(family, p)) / p;
    let words_at = divider_offset(label_len) + PAD_WORDS_INSET;
    width.max(words_at + f64::from(words) + PAD_WORDS_END)
}

/// How far the pill's divider is from its left edge, in staff spaces.
fn divider_offset(label_len: usize) -> f64 {
    1.0 + 0.7875 * label_len as f64 + 0.776
}

/// End points of the short-pill divider in logical points.
pub(crate) fn divider_points(at: Point, label_len: usize, p: f32) -> ([f32; 2], [f32; 2]) {
    let x = (at.x + divider_offset(label_len)) as f32 * p;
    let from = [x, (at.y + 0.5) as f32 * p];
    let to = [x, (at.y + 1.75) as f32 * p];
    (from, to)
}

/// Tint the selected beats of `system`, which lie in one run.
pub(crate) fn paint_selection(
    shape: Shape,
    system: &SystemLayout,
    selected: &[Address],
    kit: &Kit,
    p: f32,
) -> Shape {
    let voice = selected.first().map_or(0, |address| address.voice);
    let mut here = selected
        .iter()
        .filter(|address| system.bars.contains(&address.bar))
        .map(|address| (address.bar, address.beat));
    let Some(first) = here.next() else {
        return shape;
    };
    let last = here.next_back().unwrap_or(first);
    let Some(bounds) = selection_bounds(system, voice, first, last) else {
        return shape;
    };
    shape.rounded_rect(
        scaled_bounds(bounds, p),
        CURSOR_COLUMN_RADIUS as f32 * p,
        kit.c.bg_accent.alpha(0.18),
    )
}

/// Paint the outlined box around a section letter.
pub(crate) fn paint_section_box(shape: Shape, bounds: [f32; 4], kit: &Kit, p: f32) -> Shape {
    shape.stroke_path(
        &rounded_path(bounds, 0.375 * p),
        0.1875 * p,
        LineCap::Butt,
        kit.c.black,
    )
}

/// Paint a ghost rest's dashed boxes over both staves.
pub(crate) fn paint_ghost(
    shape: Shape,
    staff: Bounds,
    tab: Option<Bounds>,
    kit: &Kit,
    p: f32,
) -> Shape {
    let color = kit.c.warning.fg;
    let radius = GHOST_RADIUS as f32 * p;
    let style = StrokeStyle::new()
        .with_dash_array([0.375 * p, 0.3125 * p])
        .with_cap(LineCap::Butt);
    let mut shape = shape;
    let tab = tab.map(|tab| (tab, 0.04, 0.4));
    for (bounds, fill_alpha, stroke_alpha) in std::iter::once((staff, 0.06, 0.7)).chain(tab) {
        let box_ = scaled_bounds(bounds, p);
        let path = rounded_path(box_, radius);
        shape = shape
            .rounded_rect(box_, radius, color.alpha(fill_alpha))
            .stroke_path_styled(&path, 0.125 * p, &style, color.alpha(stroke_alpha));
    }
    shape
}

/// The colours of one pill; a voice other than the cursor's has them faded.
#[derive(Clone, Copy)]
pub(crate) struct PillInk {
    tone: PillTone,
    bg: Color,
    border: Color,
    fg: Color,
}

impl PillInk {
    pub(crate) fn of(tone: PillTone, active: bool, kit: &Kit) -> Self {
        let state = match tone {
            PillTone::Full => kit.c.success,
            PillTone::Short | PillTone::Long => kit.c.warning,
            PillTone::Empty => {
                return Self::faded(
                    tone,
                    active,
                    kit.c.bg_base,
                    kit.c.border_base,
                    kit.c.text_muted,
                );
            }
        };
        Self::faded(tone, active, state.bg, state.border, state.fg)
    }

    fn faded(tone: PillTone, active: bool, bg: Color, border: Color, fg: Color) -> Self {
        let fade = |color: Color| if active { color } else { color.alpha(0.6) };
        Self {
            tone,
            bg: fade(bg),
            border: fade(border),
            fg: fade(fg),
        }
    }
}

/// Paint a bar length pill, its outline and its tone mark. `family` draws its words.
pub(crate) fn paint_pill(
    shape: Shape,
    at: Point,
    width: f64,
    ink: PillInk,
    label: &str,
    family: Family,
    p: f32,
) -> Shape {
    let label_len = label.chars().count();
    let width = match ink.tone {
        PillTone::Short => short_pill_width(width, label_len, family, p),
        PillTone::Full | PillTone::Long | PillTone::Empty => width,
    };
    let box_ = scaled_box(at, width, PILL_HEIGHT, p);
    let radius = 1.125 * p;
    let mut shape = shape.rounded_rect(box_, radius, ink.bg).stroke_path(
        &rounded_path(box_, radius),
        0.125 * p,
        LineCap::Butt,
        ink.border,
    );
    if ink.tone == PillTone::Full {
        let points = check_points(at, label_len, p);
        shape = shape.stroke_with(points, false, 0.2 * p, LineCap::Round, ink.fg);
    } else if ink.tone == PillTone::Short {
        let (from, to) = divider_points(at, label_len, p);
        shape = shape.line(from, to, 0.125 * p, LineCap::Butt, ink.border);
    }
    shape
}

/// Paint the cursor column and fret box.
pub(crate) fn paint_cursor(shape: Shape, geometry: &CursorGeometry, kit: &Kit, p: f32) -> Shape {
    let accent = kit.c.bg_accent;
    let column = scaled_bounds(geometry.column, p);
    let column_radius = CURSOR_COLUMN_RADIUS as f32 * p;
    let mut shape = shape
        .rounded_rect(column, column_radius, accent.alpha(0.15))
        .stroke_path(
            &rounded_path(column, column_radius),
            0.125 * p,
            LineCap::Butt,
            accent.alpha(0.45),
        );
    let fret_box = scaled_bounds(geometry.fret_box, p);
    let fret_radius = CURSOR_FRET_RADIUS as f32 * p;
    if geometry.fret.is_some() {
        shape = shape.rounded_rect(fret_box, fret_radius, accent);
    } else {
        shape = shape.stroke_path(
            &rounded_path(fret_box, fret_radius),
            0.125 * p,
            LineCap::Butt,
            accent,
        );
    }
    shape
}

/// Text leaves for a ghost rest or bar pill.
pub(crate) fn mark_leaves(
    row: El,
    item: &DrawItem,
    active: usize,
    kit: &Kit,
    p: f32,
    scale: f32,
) -> El {
    match item {
        DrawItem::GhostRest {
            origin,
            codepoint,
            em,
            voice,
            ..
        } => row.child(music_glyph(
            *codepoint,
            origin.x as f32 * p,
            origin.y as f32 * p,
            *em as f32 * p,
            scale,
            kit.c
                .warning
                .fg
                .alpha(if *voice == active { 0.5 } else { 0.35 }),
        )),
        DrawItem::BarRest {
            origin,
            codepoint,
            em,
            ..
        } => row.child(music_glyph(
            *codepoint,
            origin.x as f32 * p,
            origin.y as f32 * p,
            *em as f32 * p,
            scale,
            kit.c.text_muted,
        )),
        DrawItem::BarPill {
            at,
            tone,
            label,
            voice,
            ..
        } => {
            let ink = PillInk::of(*tone, *voice == active, kit);
            pill_leaves(row, *at, label, ink, kit, p, scale)
        }
        _ => row,
    }
}

fn pill_leaves(
    mut row: El,
    at: Point,
    label: &str,
    ink: PillInk,
    kit: &Kit,
    p: f32,
    scale: f32,
) -> El {
    let label_size = 1.3125 * p;
    let label_style = TextStyle::new(label_size, 700.0)
        .family(kit.ty.mono.family)
        .lh(label_size * LINE_HEIGHT_FACTOR);
    row = row.child(placed_text(
        label,
        (at.x + 1.0) as f32 * p,
        (at.y + 1.6) as f32 * p,
        label_style,
        scale,
        ink.fg,
    ));
    if ink.tone == PillTone::Short {
        let dx = at.x + divider_offset(label.chars().count());
        row = row.child(placed_text(
            PAD_WORDS,
            (dx + PAD_WORDS_INSET) as f32 * p,
            (at.y + 1.575) as f32 * p,
            pad_words_style(kit.ty.ui.family, p),
            scale,
            ink.fg,
        ));
    }
    row
}

/// The accent fret number for a cursor with a note on its string.
pub(crate) fn cursor_fret_leaf(
    geometry: &CursorGeometry,
    kit: &Kit,
    p: f32,
    scale: f32,
) -> Option<El> {
    let fret = geometry.fret.as_deref()?;
    let size = 1.625 * p;
    let style = TextStyle::new(size, 800.0)
        .family(kit.ty.ui.family)
        .lh(size * LINE_HEIGHT_FACTOR);
    Some(centred_text(
        fret,
        geometry.fret_baseline.x as f32 * p,
        geometry.fret_baseline.y as f32 * p,
        style,
        scale,
        kit.c.submit_fg,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn boxes_scale_by_a_fractional_points_per_space() {
        let at = Point { x: 1.5, y: -0.125 };
        let box_ = scaled_box(at, 3.75, 22.125, 7.5);
        assert!(close(box_[0], 11.25));
        assert!(close(box_[1], -0.9375));
        assert!(close(box_[2], 28.125));
        assert!(close(box_[3], 165.9375));
    }

    #[test]
    fn rounded_path_walks_clockwise_from_the_top_edge() {
        let path = rounded_path([0.0, 0.0, 20.0, 10.0], 2.0);
        assert_eq!(path.subpaths.len(), 1);
        let subpath = &path.subpaths[0];
        assert!(subpath.closed);
        assert!(close(subpath.points[0][0], 2.0));
        assert!(close(subpath.points[0][1], 0.0));
        assert!(close(subpath.points[1][0], 18.0));
        assert!(close(subpath.points[1][1], 0.0));
        let last = subpath.points.last().unwrap();
        assert!(close(last[0], 2.0));
        assert!(close(last[1], 0.0));
    }

    #[test]
    fn rounded_path_clamps_large_radii() {
        let path = rounded_path([0.0, 0.0, 4.0, 2.0], 10.0);
        let subpath = &path.subpaths[0];
        assert!(close(subpath.points[0][0], 1.0));
        assert!(close(subpath.points[0][1], 0.0));
    }

    #[test]
    fn polygon_points_keep_their_order_at_fractional_scale() {
        let outline = [
            Point { x: 1.0, y: 2.0 },
            Point { x: 3.5, y: 4.25 },
            Point { x: -0.5, y: 0.75 },
        ];
        let points = scaled_points(&outline, 7.5);
        assert_eq!(points.len(), 3);
        assert!(close(points[0][0], 7.5));
        assert!(close(points[0][1], 15.0));
        assert!(close(points[1][0], 26.25));
        assert!(close(points[1][1], 31.875));
        assert!(close(points[2][0], -3.75));
        assert!(close(points[2][1], 5.625));
    }

    #[test]
    fn check_mark_follows_the_label_width() {
        let at = Point { x: 2.0, y: -0.125 };
        let points = check_points(at, 3, 8.0);
        let ax = 2.0 + 1.0 + 0.7875 * 3.0 + 0.425;
        let ay = -0.125 + 1.1875;
        assert!(close(points[0][0], ax as f32 * 8.0));
        assert!(close(points[0][1], ay as f32 * 8.0));
        assert!(close(points[1][0], (ax + 0.375) as f32 * 8.0));
        assert!(close(points[1][1], (ay + 0.375) as f32 * 8.0));
        assert!(close(points[2][0], (ax + 1.0625) as f32 * 8.0));
        assert!(close(points[2][1], (ay - 0.4375) as f32 * 8.0));
    }

    #[test]
    fn a_short_pill_grows_for_a_wide_face_only() {
        let engraved = 10.275 + 0.7875 * 4.0;
        let width = |family| short_pill_width(engraved, 4, family, 8.0);
        assert_eq!(width(Family::Named("Inter")), engraved);

        let wide = pad_words_style(Family::Mono, 8.0);
        let words = f64::from(rune::text::advance(PAD_WORDS, wide)) / 8.0;
        let words_end = divider_offset(4) + PAD_WORDS_INSET + words;
        assert!(width(Family::Mono) >= words_end + PAD_WORDS_END);
    }

    #[test]
    fn short_pill_divider_sits_after_the_label() {
        let at = Point { x: 10.0, y: -0.125 };
        let (from, to) = divider_points(at, 4, 8.0);
        let x = (10.0 + 1.0 + 0.7875 * 4.0 + 0.776) as f32 * 8.0;
        assert!(close(from[0], x));
        assert!(close(from[1], (-0.125 + 0.5) as f32 * 8.0));
        assert!(close(to[0], x));
        assert!(close(to[1], (-0.125 + 1.75) as f32 * 8.0));
        assert!(from[1] < to[1]);
    }
}
