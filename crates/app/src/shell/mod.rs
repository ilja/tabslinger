//! The window frame around the score: top bar, toolbar, technique palette and status bar.

mod commands;
mod status_bar;
mod technique_palette;
#[cfg(test)]
mod tests;
mod tool_bar;
mod top_bar;
mod zoom_menu;

pub use commands::StatusError;
pub use status_bar::{LensStatus, StatusBar, status_bar};
pub use technique_palette::{PALETTE_WIDTH, Palette, technique_palette};
pub use tool_bar::{ToolBar, tool_bar};
pub use top_bar::{TOP_BAR_HEIGHT, TopBar, top_bar};
pub use zoom_menu::zoom_menu_items;

/// Below this window width the bars drop their least important parts.
const COMPACT_WIDTH: f32 = 1100.0;

/// Whether the window is too narrow for the whole frame.
pub fn is_compact(window_width: f32) -> bool {
    window_width < COMPACT_WIDTH
}
