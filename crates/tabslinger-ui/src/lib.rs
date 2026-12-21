//! Reusable Rune widgets and theme for TabSlinger.

mod agent_badge;
mod app_themes;
mod chrome_colors;
mod editor_keys;
mod score_marks;
mod score_pointer;
mod score_text;
mod score_view;
mod system_row;
mod tabslinger_spacing;
mod tabslinger_theme;
mod title_block;

pub use agent_badge::agent_badge;
pub use app_themes::{
    DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME, NamedTheme, ThemeAppearance, ThemeRegistry,
    parse_rune_theme_json,
};
pub use chrome_colors::ChromeColors;
pub use editor_keys::editor_key;
pub use score_pointer::ScoreGesture;
pub use score_view::{ScoreView, score_view};
pub use tabslinger_engrave::{DrawItem, PillTone, SystemHit};
pub use tabslinger_spacing::{SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24};
pub use tabslinger_theme::{MUSIC_FONT, paper_kit, register_bundled_fonts};
