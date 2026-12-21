//! One system row: its geometry in a single canvas and its text leaves above it.

use rune::El;
use rune::tok::TextStyle;
use rune_kit::Kit;
use tabslinger_core::Address;
use tabslinger_engrave::{DrawItem, LineRole, Point, SystemLayout, TextRole};

use crate::score_marks::{
    cursor_fret_leaf, mark_leaves, paint_cursor, paint_ghost, paint_pill, paint_tie,
};
use crate::score_text::{centred_text, music_glyph, placed_text};
use crate::score_view::ScoreView;

const FRET_WEIGHT: f32 = 700.0;
const NUMBER_WEIGHT: f32 = 500.0;
const LINE_HEIGHT_FACTOR: f32 = 1.25;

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
                    LineRole::String | LineRole::Staff | LineRole::Ledger => kit.c.text_muted,
                    LineRole::Barline | LineRole::Stem => kit.c.black,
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
                shape = shape.fill(beam_points(*corners, points_per_space), kit.c.black);
            }
            DrawItem::Tie { outline, .. } => {
                shape = paint_tie(shape, outline, kit, points_per_space);
            }
            DrawItem::GhostRest { staff, tab, .. } => {
                shape = paint_ghost(shape, *staff, *tab, kit, points_per_space);
            }
            DrawItem::BarPill {
                at,
                width,
                tone,
                label,
                ..
            } => {
                shape = paint_pill(shape, *at, *width, *tone, label, kit, points_per_space);
            }
            DrawItem::Glyph { .. } | DrawItem::Text { .. } => {}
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
    if let Some(geometry) = &cursor_geometry {
        shape = paint_cursor(shape, geometry, kit, points_per_space);
    }
    row = row.child(rune::canvas(shape).absolute(0.0, 0.0).w_full().h(height));

    let ink = kit.c.black;
    let muted = kit.c.text_muted;
    for item in &system.items {
        match item {
            DrawItem::Glyph {
                origin,
                codepoint,
                em,
                address,
            } => {
                let color = if paints_as_cursor(*address, cursor) {
                    kit.c.bg_accent
                } else {
                    ink
                };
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
                };
                let x = at.x as f32 * points_per_space;
                let y = at.y as f32 * points_per_space;
                let leaf = match role {
                    TextRole::Fret => centred_text(value, x, y, style, scale, ink),
                    TextRole::BarNumber => placed_text(value, x, y, style, scale, muted),
                };
                row = row.child(leaf);
            }
            DrawItem::GhostRest { .. } | DrawItem::BarPill { .. } => {
                row = mark_leaves(row, item, kit, points_per_space, scale);
            }
            DrawItem::Line { .. }
            | DrawItem::Rect { .. }
            | DrawItem::Beam { .. }
            | DrawItem::Tie { .. } => {}
        }
    }
    if let Some(geometry) = &cursor_geometry
        && let Some(leaf) = cursor_fret_leaf(geometry, kit, points_per_space, scale)
    {
        row = row.child(leaf);
    }
    row
}

fn paints_as_cursor(address: Option<Address>, cursor: Option<Address>) -> bool {
    address.is_some() && address == cursor
}

/// Each bar of the system with its left and right x (sp): the distinct barline x values
/// sorted, opening barline first, so bar i spans xs[i]..xs[i+1].
pub(crate) fn bar_spans(system: &SystemLayout) -> Vec<(usize, f64, f64)> {
    let mut xs: Vec<f64> = system
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Line {
                from,
                to,
                role: LineRole::Barline,
                ..
            } if (from.x - to.x).abs() < 1e-9 && (from.y - to.y).abs() > 1e-9 => Some(from.x),
            _ => None,
        })
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if xs.len() < 2 {
        return Vec::new();
    }
    (0..system.bars.len())
        .map(|i| (system.bars.start + i, xs[i], xs[i + 1]))
        .collect()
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
    fn bar_spans_cover_every_bar_of_the_first_system() {
        let layout = tabslinger_engrave::layout_score(
            &tabslinger_core::sample_song(),
            tabslinger_engrave::LayoutOptions::default(),
        );
        let system = &layout.systems[0];
        let spans = bar_spans(system);
        assert_eq!(spans.len(), system.bars.len());
        assert_eq!(spans.len(), 4);
        let opening = system
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Line {
                    from,
                    role: LineRole::Barline,
                    ..
                } => Some(from.x),
                _ => None,
            })
            .expect("opening barline");
        assert!((spans[0].1 - opening).abs() < 1e-9);
        for pair in spans.windows(2) {
            assert!(pair[0].1 < pair[0].2);
            assert!((pair[0].2 - pair[1].1).abs() < 1e-9);
            assert!(pair[1].1 > pair[0].1);
        }
        assert_eq!(
            spans.iter().map(|span| span.0).collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );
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
