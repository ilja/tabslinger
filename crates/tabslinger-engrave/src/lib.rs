//! TabSlinger's engraver: pure layout from a song to a drawing list. Lengths are in staff
//! spaces; the UI scales them to pixels. It depends on no UI crate.

mod beam_draw;
mod beams;
mod beat_spacing;
mod bravura;
mod cursor;
mod draw_item;
mod layout_dump;
mod notation;
mod note_layout;
mod overlays;
mod prefix;
mod score_layout;
mod system_breaks;
mod tab_system;
mod ties;

pub use draw_item::{Bounds, DrawItem, LineRole, PillTone, Point, TextRole};
pub use layout_dump::dump_layout;
pub use score_layout::{
    BeatColumn, CURSOR_COLUMN_RADIUS, CURSOR_FRET_RADIUS, CursorGeometry, GHOST_RADIUS,
    LayoutOptions, PILL_HEIGHT, ScoreLayout, SystemLayout, layout_score,
};
