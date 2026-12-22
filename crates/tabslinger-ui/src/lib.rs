//! Reusable Rune widgets and theme for TabSlinger.

mod agent_badge;
mod app_themes;
mod chrome_colors;
mod editor_keys;
mod frame_widgets;
mod key_names;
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
pub use editor_keys::{editor_key, editor_key_on};
pub use frame_widgets::{
    KeyCapColors, bar_button, disabled_unless, frame_text, frame_text_width, glyph_box, key_cap,
    key_cap_width, mono_text, section_label,
};
pub use key_names::{key_names, key_names_on};
pub use score_pointer::ScoreGesture;
pub use score_view::{ScoreFrame, ScoreView, score_view};
pub use system_row::LENS_ANCHOR_KEY;
pub use tabslinger_engrave::{DrawItem, SystemHit};
pub use tabslinger_spacing::{SPACE_4, SPACE_8, SPACE_12, SPACE_16, SPACE_24};
pub use tabslinger_theme::{
    BRAVURA, INTER, INTER_SEMIBOLD, MUSIC_FONT, PLEX_MONO, UI_FONT_FAMILIES, paper_kit,
    register_bundled_fonts,
};
