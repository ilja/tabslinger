//! Cursor overlay geometry and system lookup for bars.

use tabslinger_core::Address;

use crate::draw_item::{Bounds, DrawItem, Point, TextRole};
use crate::frame::SystemFrame;
use crate::metrics::TAB_STEP;
use crate::score_layout::{CursorGeometry, ScoreLayout};

/// The system holding bar `bar`.
pub(crate) fn system_of_bar(layout: &ScoreLayout, bar: usize) -> Option<usize> {
    layout
        .systems
        .iter()
        .position(|system| system.bars.contains(&bar))
}

/// The box over both staves of the beat column at `x`.
pub(crate) fn column_bounds(x: f64, frame: &SystemFrame) -> Bounds {
    let top = frame.staff_top - 2.75;
    Bounds {
        at: Point {
            x: x - 1.875,
            y: top,
        },
        width: 3.75,
        height: frame.tab_bottom() + 1.0 - top,
    }
}

/// The overlay for a cursor address, or None when it has no column.
pub(crate) fn locate_cursor(layout: &ScoreLayout, cursor: Address) -> Option<CursorGeometry> {
    if cursor.track != layout.track {
        return None;
    }
    let string = cursor.string?;
    let system = system_of_bar(layout, cursor.bar)?;
    let system_layout = &layout.systems[system];
    let column = system_layout.columns.iter().find(|column| {
        (column.bar, column.voice, column.beat) == (cursor.bar, cursor.voice, cursor.beat)
    })?;
    let x = column.x;
    let ys = system_layout.frame.tab_top + (string as f64 - 1.0) * TAB_STEP;
    let fret = system_layout.items.iter().find_map(|item| match item {
        DrawItem::Text {
            role: TextRole::Fret,
            address,
            value,
            at,
            ..
        } if *address == Some(cursor) => Some((value.clone(), at.x)),
        _ => None,
    });
    // Beside the number of another voice on the string, the box follows this one.
    let (fret, x) = match fret {
        Some((value, at)) => (Some(value), at),
        None => (None, x),
    };
    let chars = fret
        .as_ref()
        .map_or(1, |value| value.chars().count().max(1)) as f64;
    let width = 1.675 + 0.9 * chars;
    let fret_box = Bounds {
        at: Point {
            x: x - width / 2.0,
            y: ys - 1.1875,
        },
        width,
        height: 2.375,
    };
    let fret_baseline = Point { x, y: ys + 0.575 };
    Some(CursorGeometry {
        system,
        column: column_bounds(column.x, &system_layout.frame),
        fret_box,
        fret,
        fret_baseline,
    })
}

#[cfg(test)]
mod tests {
    use crate::test_song::plain_sample;
    use crate::{LayoutOptions, layout_score};
    use tabslinger_core::Address;

    fn address(bar: usize, beat: usize, string: Option<u8>) -> Address {
        Address {
            track: 0,
            bar,
            voice: 0,
            beat,
            string,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn system_of_bar_finds_each_system() {
        let layout = layout_score(&plain_sample(), LayoutOptions::default());
        assert_eq!(layout.system_of_bar(0), Some(0));
        assert_eq!(layout.system_of_bar(3), Some(0));
        assert_eq!(layout.system_of_bar(4), Some(1));
        assert_eq!(layout.system_of_bar(5), Some(1));
        assert_eq!(layout.system_of_bar(8), None);
        assert_eq!(layout.system_of_bar(usize::MAX), None);
    }

    #[test]
    fn locate_cursor_matches_the_overlay_oracle() {
        let layout = layout_score(&plain_sample(), LayoutOptions::default());
        let geometry = layout
            .locate_cursor(address(5, 1, Some(2)))
            .expect("cursor on bar 6 beat 2");
        assert_eq!(geometry.system, 1);
        assert_close(geometry.column.at.x, 52.725);
        assert_close(geometry.column.at.y, 3.0);
        assert_close(geometry.column.width, 3.75);
        assert_close(geometry.column.height, 22.125);
        assert_close(geometry.fret_box.at.x, 52.8625);
        assert_close(geometry.fret_box.at.y, 17.4375);
        assert_close(geometry.fret_box.width, 3.475);
        assert_close(geometry.fret_box.height, 2.375);
        assert_eq!(geometry.fret.as_deref(), Some("10"));
        assert_close(geometry.fret_baseline.x, 54.6);
        assert_close(geometry.fret_baseline.y, 19.2);

        let empty_string = layout
            .locate_cursor(address(5, 1, Some(6)))
            .expect("empty string 6 of the same beat");
        assert_eq!(empty_string.system, 1);
        assert_eq!(empty_string.fret, None);
        assert_close(empty_string.fret_box.width, 2.575);
        assert_close(empty_string.fret_box.at.x, 54.6 - 2.575 / 2.0);
        assert_close(empty_string.fret_baseline.x, 54.6);

        let append = layout
            .locate_cursor(address(3, 4, Some(1)))
            .expect("append point of the short bar");
        assert!((append.column.at.x + 1.875 - 134.230).abs() < 1e-3);
        assert_eq!(append.fret, None);

        // Bar 2 (zero-based 1) is a full four-beat bar, so beat 4 is not a column.
        assert!(layout.locate_cursor(address(1, 4, Some(1))).is_none());

        assert!(layout.locate_cursor(address(0, 4, Some(1))).is_some());
        assert!(layout.locate_cursor(address(8, 0, Some(1))).is_none());
        assert!(layout.locate_cursor(address(5, 1, None)).is_none());
        assert!(
            layout
                .locate_cursor(Address {
                    track: 1,
                    ..address(5, 1, Some(2))
                })
                .is_none()
        );
        assert!(
            layout
                .locate_cursor(Address {
                    voice: 1,
                    ..address(5, 1, Some(2))
                })
                .is_none()
        );
    }
}
