//! TabSlinger's engraver: pure layout from a song to a drawing list. Lengths are in staff
//! spaces; the UI scales them to pixels. It depends on no UI crate.

mod bar_header;
mod beam_draw;
mod beams;
mod beat_spacing;
mod bravura;
mod course;
mod cursor;
mod curves;
mod draw_item;
mod engraver;
mod frame;
mod fret_text;
mod glyph_boxes;
mod grace;
mod header;
mod hit;
mod ink;
mod layout_dump;
mod marks;
mod metrics;
mod notation;
mod note_layout;
mod note_signs;
mod overlays;
mod prefix;
mod rake;
mod repeats;
mod score_layout;
mod stacking;
#[cfg(test)]
mod stacking_tests;
mod staves;
mod system;
mod system_breaks;
mod techniques;
#[cfg(test)]
mod test_song;
mod text_width;
mod ties;
mod tuplet_marks;

pub use draw_item::{Bounds, DrawItem, LineRole, PillTone, Point, Segment, TextRole};
pub use engraver::Engraver;
pub use frame::SystemFrame;
pub use header::{HeaderItem, HeaderRole, header_items};
pub use hit::{
    SystemHit, bar_spans, clamp_to_system, hit_test_system, playhead_x, selection_bounds, voice_at,
};
pub use layout_dump::dump_layout;
pub use score_layout::{
    BeatColumn, CURSOR_COLUMN_RADIUS, CURSOR_FRET_RADIUS, CursorGeometry, GHOST_RADIUS,
    LayoutOptions, PILL_HEIGHT, ScoreLayout, SystemLayout, layout_score,
};
pub use stacking::{MarkBox, MarkClass};
