//! TabSlinger: a guitar tablature editor with standard notation above the tab.
//!
//! Rune's headless flags work in debug builds: `tabslinger --snap out.png`.

mod app_state;
mod score_scenes;
mod window_shell_view;

use rune::{App, AppSpec};

use crate::app_state::AppState;
use crate::score_scenes::SCENES;
use crate::window_shell_view::app_view;

const WINDOW_SIZE: (f32, f32) = (1440.0, 900.0);
const MIN_WINDOW_SIZE: (f32, f32) = (960.0, 600.0);
/// The system UI font first; Rune falls back to its bundled sans when it is missing.
const UI_FONT_FAMILIES: (&str, &str) = (
    "SF Pro Text, .AppleSystemUIFont, Helvetica Neue",
    "ui-monospace",
);

fn main() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();

    tabslinger_ui::register_bundled_fonts();
    let spec = AppSpec {
        scenes: SCENES,
        min_size: Some(MIN_WINDOW_SIZE),
        families: UI_FONT_FAMILIES,
        ..AppSpec::new("TabSlinger", WINDOW_SIZE, AppState::default, app_view)
    };
    App::new(spec).standard_menus().run();
}
