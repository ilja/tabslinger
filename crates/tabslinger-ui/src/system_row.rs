//! One system row: its geometry in a single canvas and its text leaves above it.

use rune::tok::TextStyle;
use rune::{Color, El};
use rune_kit::Kit;
use tabslinger_core::{Address, Voice};
use tabslinger_engrave::{
    BeatColumn, CursorGeometry, DrawItem, LineRole, Point, SystemLayout, TextRole, bar_spans,
    playhead_x,
};

use crate::score_marks::{
    PillInk, StrokePen, cursor_fret_leaf, mark_leaves, paint_cursor, paint_ghost, paint_pill,
    paint_polygon, paint_section_box, paint_selection, paint_stroke, scaled_bounds,
};
use crate::score_text::{centred_text, music_glyph, placed_text};
use crate::score_view::ScoreView;
use crate::tabslinger_theme::HEADER_FONT;
use crate::tabslinger_theme::playhead;

const FRET_WEIGHT: f32 = 700.0;
const NUMBER_WEIGHT: f32 = 500.0;
const LETTER_WEIGHT: f32 = 700.0;
const NAME_WEIGHT: f32 = 400.0;
const LABEL_WEIGHT: f32 = 700.0;
const LINE_HEIGHT_FACTOR: f32 = 1.25;
/// Key of the unpainted box over the cursor column that scrolling reveals.
pub(crate) const CURSOR_KEY: &str = "score-cursor";
/// Key of the unpainted box over the cursor column itself, which a lens sits beside.
pub const LENS_ANCHOR_KEY: &str = "score-lens-anchor";
/// Room kept beside the cursor column when it scrolls into view, in staff spaces.
const CURSOR_REVEAL_MARGIN_SP: f64 = 4.0;
/// The playhead reaches past the staves by this many staff spaces.
const PLAYHEAD_OVERHANG_SP: f64 = 1.5;
/// Width of the playhead in points.
const PLAYHEAD_WIDTH: f32 = 2.0;

/// Where the playhead stands on this system, in staff spaces.
fn playhead_on(doc: &ScoreView, system: &SystemLayout) -> Option<f64> {
    let (bar, pos) = doc.playhead?;
    let bars = &doc.song.tracks.get(doc.track())?.bars;
    let voices = &bars.get(bar)?.voices;
    let meter = doc.song.bars.get(bar)?.meter.length();
    let longest = voices.iter().map(Voice::length).fold(meter, Ord::max);
    let onset = |column: &BeatColumn| {
        let voice = bars.get(column.bar)?.voices.get(column.voice)?;
        let start = voice.starts().get(column.beat).copied();
        Some(start.unwrap_or_else(|| voice.length()).as_f64())
    };
    playhead_x(system, bar, pos, longest.as_f64(), onset)
}

/// A thin line over both staves.
fn paint_playhead(
    shape: rune::Shape,
    system: &SystemLayout,
    x: f64,
    points_per_space: f32,
) -> rune::Shape {
    let top = system.frame.staff_top - PLAYHEAD_OVERHANG_SP;
    let height = system.frame.tab_bottom() + PLAYHEAD_OVERHANG_SP - top;
    let left = x as f32 * points_per_space - PLAYHEAD_WIDTH / 2.0;
    shape.rect(
        [
            left,
            top as f32 * points_per_space,
            PLAYHEAD_WIDTH,
            height as f32 * points_per_space,
        ],
        playhead(),
    )
}

/// Build system `index` in logical points at `points_per_space` per staff space.
pub(crate) fn system_row(
    doc: &ScoreView,
    index: usize,
    kit: &Kit,
    points_per_space: f32,
    scale: f32,
) -> El {
    let system = &doc.layout.systems[index];
    let height = system.height as f32 * points_per_space;
    let mut row = rune::el().w_full().h(height).shrink_by(0.0);
    let cursor = doc.cursor;
    let cursor_geometry = cursor
        .and_then(|address| doc.layout.locate_cursor(address))
        .filter(|geometry| geometry.system == index);

    let active = doc.active_voice();
    let ink = Ink {
        cursor,
        active,
        kit,
    };

    let mut shape = rune::Shape::with_capacity(system.items.len());
    for item in &system.items {
        match item {
            DrawItem::Line {
                from,
                to,
                role,
                thickness,
                ..
            } => {
                let color = match role {
                    LineRole::String | LineRole::Staff | LineRole::Ledger => kit.c.icon_muted,
                    LineRole::Barline | LineRole::Repeat => kit.c.black,
                    LineRole::Stem => ink.voiced(item.voice()),
                };
                let rect = line_box(*from, *to, *thickness, points_per_space, scale);
                shape = shape.rect(rect, color);
            }
            DrawItem::Rect {
                at, width, height, ..
            } => {
                let rect = rect_box(*at, *width, *height, points_per_space);
                shape = shape.rect(rect, kit.c.white);
            }
            DrawItem::Beam { corners, .. } => {
                let color = ink.voiced(item.voice());
                shape = shape.fill(beam_points(*corners, points_per_space), color);
            }
            DrawItem::Polygon { points, address } => {
                let color = ink.color(*address);
                shape = paint_polygon(shape, points, color, points_per_space);
            }
            DrawItem::Stroke {
                start,
                segments,
                thickness,
                dash,
                address,
            } => {
                let color = ink.color(*address);
                let pen = StrokePen {
                    thickness: *thickness,
                    dash: *dash,
                    color,
                };
                shape = paint_stroke(shape, *start, segments, pen, points_per_space);
            }
            DrawItem::GhostRest { staff, tab, .. } => {
                shape = paint_ghost(shape, *staff, *tab, kit, points_per_space);
            }
            DrawItem::SectionBox {
                at, width, height, ..
            } => {
                let bounds = rect_box(*at, *width, *height, points_per_space);
                shape = paint_section_box(shape, bounds, kit, points_per_space);
            }
            DrawItem::BarPill {
                at,
                width,
                tone,
                label,
                voice,
                ..
            } => {
                let pill = PillInk::of(*tone, *voice == active, kit);
                shape = paint_pill(
                    shape,
                    *at,
                    *width,
                    pill,
                    label,
                    kit.ty.ui.family,
                    points_per_space,
                );
            }
            DrawItem::Glyph { .. } | DrawItem::Text { .. } | DrawItem::BarRest { .. } => {}
        }
    }
    if !doc.flash.is_empty()
        && let Some((top, bottom)) = barline_extent(system)
    {
        for (bar, left, right) in bar_spans(system) {
            if doc.flash.contains(&bar) {
                let fill = kit.c.bg_accent.alpha(0.18);
                shape = shape.rect(
                    rect_box(
                        Point { x: left, y: top },
                        right - left,
                        bottom - top,
                        points_per_space,
                    ),
                    fill,
                );
            }
        }
    }
    // After the white masks behind the frets, so that they do not cut into the tint.
    shape = paint_selection(shape, system, &doc.selection, kit, points_per_space);
    if let Some(geometry) = &cursor_geometry {
        shape = paint_cursor(shape, geometry, kit, points_per_space);
    }
    if let Some(x) = playhead_on(doc, system) {
        shape = paint_playhead(shape, system, x, points_per_space);
    }
    row = row.child(rune::canvas(shape).absolute(0.0, 0.0).w_full().h(height));

    let muted = kit.c.text_weak;
    // Dimmed voices first, so that a head two voices share shows in full ink.
    let dimmed = |item: &&DrawItem| ink.dims(item.voice());
    let under = system.items.iter().filter(dimmed);
    let over = system.items.iter().filter(|item| !dimmed(item));
    for item in under.chain(over) {
        match item {
            DrawItem::Glyph {
                origin,
                codepoint,
                em,
                address,
            } => {
                let color = ink.color(*address);
                row = row.child(music_glyph(
                    *codepoint,
                    origin.x as f32 * points_per_space,
                    origin.y as f32 * points_per_space,
                    *em as f32 * points_per_space,
                    scale,
                    color,
                ));
            }
            DrawItem::Text {
                at,
                role,
                value,
                size,
                address,
            } => {
                if value.is_empty() {
                    continue;
                }
                if *role == TextRole::Fret && paints_as_cursor(*address, cursor) {
                    continue;
                }
                let size_pts = *size as f32 * points_per_space;
                let style = match role {
                    TextRole::Fret => TextStyle::new(size_pts, FRET_WEIGHT)
                        .family(kit.ty.ui.family)
                        .lh(size_pts * LINE_HEIGHT_FACTOR),
                    TextRole::BarNumber => TextStyle::new(size_pts, NUMBER_WEIGHT)
                        .family(kit.ty.mono.family)
                        .lh(size_pts * LINE_HEIGHT_FACTOR),
                    TextRole::SectionLetter => TextStyle::new(size_pts, LETTER_WEIGHT)
                        .family(kit.ty.ui.family)
                        .lh(size_pts * LINE_HEIGHT_FACTOR),
                    TextRole::SectionName => TextStyle::new(size_pts, NAME_WEIGHT)
                        .family(HEADER_FONT)
                        .lh(size_pts * LINE_HEIGHT_FACTOR)
                        .italic(),
                    TextRole::Tempo => TextStyle::new(size_pts, NAME_WEIGHT)
                        .family(HEADER_FONT)
                        .lh(size_pts * LINE_HEIGHT_FACTOR),
                    TextRole::Label => TextStyle::new(size_pts, LABEL_WEIGHT)
                        .family(kit.ty.ui.family)
                        .lh(size_pts * LINE_HEIGHT_FACTOR),
                    TextRole::Italic => TextStyle::new(size_pts, NAME_WEIGHT)
                        .family(HEADER_FONT)
                        .lh(size_pts * LINE_HEIGHT_FACTOR)
                        .italic(),
                    TextRole::Chord => TextStyle::new(size_pts, LETTER_WEIGHT)
                        .family(HEADER_FONT)
                        .lh(size_pts * LINE_HEIGHT_FACTOR),
                    TextRole::BoldItalic => TextStyle::new(size_pts, LETTER_WEIGHT)
                        .family(HEADER_FONT)
                        .lh(size_pts * LINE_HEIGHT_FACTOR)
                        .italic(),
                };
                let color = match role {
                    TextRole::BarNumber => muted,
                    _ => ink.color(*address),
                };
                let x = at.x as f32 * points_per_space;
                let y = at.y as f32 * points_per_space;
                let leaf = match role {
                    TextRole::Fret | TextRole::SectionLetter | TextRole::Label => {
                        centred_text(value, x, y, style, scale, color)
                    }
                    TextRole::BarNumber
                    | TextRole::SectionName
                    | TextRole::Tempo
                    | TextRole::Italic
                    | TextRole::BoldItalic
                    | TextRole::Chord => placed_text(value, x, y, style, scale, color),
                };
                row = row.child(leaf);
            }
            DrawItem::GhostRest { .. } | DrawItem::BarRest { .. } | DrawItem::BarPill { .. } => {
                row = mark_leaves(row, item, active, kit, points_per_space, scale);
            }
            DrawItem::Line { .. }
            | DrawItem::SectionBox { .. }
            | DrawItem::Rect { .. }
            | DrawItem::Beam { .. }
            | DrawItem::Polygon { .. }
            | DrawItem::Stroke { .. } => {}
        }
    }
    if let Some(geometry) = &cursor_geometry
        && let Some(leaf) = cursor_fret_leaf(geometry, kit, points_per_space, scale)
    {
        row = row.child(leaf);
    }
    if let Some(geometry) = &cursor_geometry {
        let [x, y, width, height_of] = scaled_bounds(geometry.column, points_per_space);
        row = row
            .child(cursor_target(geometry, height, points_per_space))
            .child(
                rune::el()
                    .key(LENS_ANCHOR_KEY)
                    .absolute(x, y)
                    .size(width, height_of),
            );
    }
    row
}

/// As high as the row, so that revealing it shows the whole system.
fn cursor_target(geometry: &CursorGeometry, height: f32, points_per_space: f32) -> El {
    let left = (geometry.column.at.x - CURSOR_REVEAL_MARGIN_SP) as f32 * points_per_space;
    let width = (geometry.column.width + 2.0 * CURSOR_REVEAL_MARGIN_SP) as f32 * points_per_space;
    rune::el()
        .key(CURSOR_KEY)
        .absolute(left, 0.0)
        .w(width)
        .h(height)
}

fn paints_as_cursor(address: Option<Address>, cursor: Option<Address>) -> bool {
    address.is_some() && address == cursor
}

/// The colours of the score's ink: what belongs to the cursor note in the accent colour, the
/// other voices than the cursor's dimmed.
struct Ink<'a> {
    cursor: Option<Address>,
    active: usize,
    kit: &'a Kit,
}

impl Ink<'_> {
    fn color(&self, address: Option<Address>) -> Color {
        if paints_as_cursor(address, self.cursor) {
            self.kit.c.bg_accent
        } else {
            self.voiced(address.map(|address| address.voice))
        }
    }

    fn voiced(&self, voice: Option<usize>) -> Color {
        if self.dims(voice) {
            self.kit.c.text_faint
        } else {
            self.kit.c.black
        }
    }

    /// Whether something of voice `voice` is dimmed; what all voices share never is.
    fn dims(&self, voice: Option<usize>) -> bool {
        voice.is_some_and(|voice| voice != self.active)
    }
}

/// The barlines' top and bottom y (sp).
fn barline_extent(system: &SystemLayout) -> Option<(f64, f64)> {
    let mut extent: Option<(f64, f64)> = None;
    for item in &system.items {
        if let DrawItem::Line {
            from,
            to,
            role: LineRole::Barline,
            ..
        } = item
        {
            let top = from.y.min(to.y);
            let bottom = from.y.max(to.y);
            extent = Some(match extent {
                Some((old_top, old_bottom)) => (old_top.min(top), old_bottom.max(bottom)),
                None => (top, bottom),
            });
        }
    }
    extent
}

/// Axis-aligned box for a line, in logical points, with its short axis snapped to device pixels.
pub(crate) fn line_box(
    from: Point,
    to: Point,
    thickness: f64,
    points_per_space: f32,
    scale: f32,
) -> [f32; 4] {
    let x1 = from.x as f32 * points_per_space;
    let y1 = from.y as f32 * points_per_space;
    let x2 = to.x as f32 * points_per_space;
    let y2 = to.y as f32 * points_per_space;
    let short = (thickness as f32 * points_per_space * scale)
        .round()
        .max(1.0)
        / scale;
    let snap = |value: f32| (value * scale).round() / scale;
    if (y2 - y1).abs() <= (x2 - x1).abs() {
        let left = x1.min(x2);
        let width = (x2 - x1).abs();
        let top = snap(y1.min(y2) - short * 0.5);
        [left, top, width, short]
    } else {
        let top = y1.min(y2);
        let height = (y2 - y1).abs();
        let left = snap(x1.min(x2) - short * 0.5);
        [left, top, short, height]
    }
}

/// Polygon for a beam, in logical points, in its clockwise corner order.
pub(crate) fn beam_points(corners: [Point; 4], points_per_space: f32) -> [[f32; 2]; 4] {
    corners.map(|corner| {
        [
            corner.x as f32 * points_per_space,
            corner.y as f32 * points_per_space,
        ]
    })
}

/// Box for a paper mask, in logical points, from its top-left corner.
pub(crate) fn rect_box(at: Point, width: f64, height: f64, points_per_space: f32) -> [f32; 4] {
    [
        at.x as f32 * points_per_space,
        at.y as f32 * points_per_space,
        width as f32 * points_per_space,
        height as f32 * points_per_space,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    fn close2(a: [[f32; 2]; 4], b: [[f32; 2]; 4]) -> bool {
        a.iter()
            .flatten()
            .zip(b.iter().flatten())
            .all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn string_line_is_a_snapped_one_point_rule() {
        let from = Point { x: 0.0, y: 10.125 };
        let to = Point { x: 10.0, y: 10.125 };
        let box_ = line_box(from, to, 0.125, 8.0, 1.0);
        assert!(close(box_, [0.0, 81.0, 80.0, 1.0]), "{box_:?}");
    }

    #[test]
    fn barline_is_a_snapped_vertical_box() {
        let from = Point { x: 10.0, y: 3.5 };
        let to = Point { x: 10.0, y: 10.375 };
        let box_ = line_box(from, to, 0.15, 8.0, 1.0);
        assert!(close(box_, [80.0, 28.0, 1.0, 55.0]), "{box_:?}");
    }

    #[test]
    fn thickness_rounds_to_whole_device_pixels() {
        let from = Point { x: 0.0, y: 4.0 };
        let to = Point { x: 4.0, y: 4.0 };
        // 0.15 sp at 8 pt/sp is 1.2 pt; at 2x that rounds to 2 device pixels.
        let box_ = line_box(from, to, 0.15, 8.0, 2.0);
        assert!((box_[3] - 1.0).abs() < 1e-6, "{box_:?}");
        // 0.125 sp at 8 pt/sp at 1x is 1 device pixel.
        let box_1x = line_box(from, to, 0.125, 8.0, 1.0);
        assert!((box_1x[3] - 1.0).abs() < 1e-6, "{box_1x:?}");
    }

    #[test]
    fn beam_polygon_scales_in_clockwise_corner_order() {
        let corners = [
            Point { x: 1.0, y: 2.0 },
            Point { x: 5.0, y: 2.5 },
            Point { x: 5.0, y: 3.0 },
            Point { x: 1.0, y: 2.5 },
        ];
        // A sloped beam at a fractional 7.5 logical points per staff space.
        let points = beam_points(corners, 7.5);
        assert!(
            close2(
                points,
                [[7.5, 15.0], [37.5, 18.75], [37.5, 22.5], [7.5, 18.75]]
            ),
            "{points:?}"
        );
        // Upper and lower edges keep their order and their non-zero slope.
        assert!(points[0][1] < points[3][1]);
        assert!(points[1][1] < points[2][1]);
        assert!(points[0][0] < points[1][0]);
        assert!(points[0][1] < points[1][1]);
    }

    #[test]
    fn mask_box_scales_from_top_left() {
        let at = Point { x: 1.5, y: 2.0 };
        let box_ = rect_box(at, 1.7, 1.5, 8.0);
        assert!(close(box_, [12.0, 16.0, 13.6, 12.0]), "{box_:?}");
    }

    #[test]
    fn cursor_address_matches_only_some_addresses() {
        let address = Address {
            track: 0,
            bar: 5,
            voice: 0,
            beat: 1,
            string: Some(2),
        };
        assert!(paints_as_cursor(Some(address), Some(address)));
        assert!(!paints_as_cursor(None, None));
        assert!(!paints_as_cursor(None, Some(address)));
        assert!(!paints_as_cursor(
            Some(Address {
                string: Some(3),
                ..address
            }),
            Some(address)
        ));
    }
}
