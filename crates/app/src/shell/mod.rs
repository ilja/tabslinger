//! The window frame around the score: top bar, toolbar, technique palette and status bar.

mod about;
mod actions;
#[cfg(test)]
mod bar_tests;
mod command_palette;
#[cfg(test)]
mod command_tests;
mod commands;
mod course;
mod key_sheet;
mod menu_bar;
mod playability;
mod popup;
#[cfg(test)]
mod settings_tests;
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
mod transport;
mod voice_switch;

pub use about::about_box;
#[cfg(test)]
pub use actions::action;
#[cfg(test)]
pub use actions::actions_on;
pub use actions::{MenuState, SongPlace, menu_items};
pub use command_palette::command_palette;
pub use commands::StatusError;
pub use key_sheet::key_sheet;
pub use menu_bar::menu_bar;
pub use playability::{Playability, playability_list};
pub use popup::Popup;
pub use status_bar::{LensStatus, StatusBar, status_bar};
pub use strip::{Edge, ScorePlace, Strip, StripData, strip};
pub use technique_palette::{Palette, palette_width, technique_palette};
pub use tool_bar::{ToolBar, tool_bar};
pub use top_bar::{TOP_BAR_HEIGHT, TopBar, top_bar};
pub use track_picker::track_picker;
pub use transport::Transport;
pub use voice_switch::VoiceSwitch;

/// Below this window width the bars drop their least important parts.
const COMPACT_WIDTH: f32 = 1100.0;

/// From this width the top bar has room for every choice of the sound switch.
const SOUND_CHOICES_WIDTH: f32 = 1280.0;

/// Whether the sound switch shows as one button that steps through its choices.
pub fn steps_sounds(window_width: f32) -> bool {
    window_width < SOUND_CHOICES_WIDTH
}

/// Below this width the top bar drops its least important parts, before the other bars do.
const COMPACT_TOP_BAR_WIDTH: f32 = 1180.0;

pub fn is_top_bar_compact(window_width: f32) -> bool {
    window_width < COMPACT_TOP_BAR_WIDTH
}

/// Whether the window is too narrow for the whole frame.
pub fn is_compact(window_width: f32) -> bool {
    window_width < COMPACT_WIDTH
}
