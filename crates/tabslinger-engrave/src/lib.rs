//! TabSlinger's engraver: pure layout from a song to a drawing list. Lengths are in staff
//! spaces; the UI scales them to pixels. It depends on no UI crate.

mod beat_spacing;
mod draw_item;
mod layout_dump;
mod score_layout;
mod system_breaks;
mod tab_system;

pub use draw_item::{DrawItem, LineRole, Point, TextRole};
pub use layout_dump::dump_layout;
pub use score_layout::{LayoutOptions, ScoreLayout, SystemLayout, layout_score};
