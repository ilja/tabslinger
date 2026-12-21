//! The window frame around the score: top bar, toolbar, technique palette and status bar.

mod actions;
mod commands;
mod popup;
mod status_bar;
mod strip;
#[cfg(test)]
mod strip_tests;
mod technique_palette;
#[cfg(test)]
mod tests;
mod tool_bar;
mod top_bar;
mod track_picker;
#[cfg(test)]
mod track_tests;
mod tracks;
mod voice_switch;

#[cfg(test)]
pub use actions::action;
pub use actions::{MenuState, menu_items};
pub use commands::StatusError;
pub use popup::Popup;
pub use status_bar::{LensStatus, StatusBar, status_bar};
pub use strip::{ScorePlace, Strip, StripData, strip};
pub use technique_palette::{PALETTE_WIDTH, Palette, technique_palette};
pub use tool_bar::{ToolBar, tool_bar};
pub use top_bar::{TOP_BAR_HEIGHT, TopBar, top_bar};
pub use track_picker::track_picker;
pub use voice_switch::VoiceSwitch;

/// Below this window width the bars drop their least important parts.
const COMPACT_WIDTH: f32 = 1100.0;

/// Whether the window is too narrow for the whole frame.
pub fn is_compact(window_width: f32) -> bool {
    window_width < COMPACT_WIDTH
}
