//! TabSlinger's own colours and fonts: the paper the score is printed on, the cursor orange and
//! the music font. The window frame takes its colours from the theme files instead.

use rune::Color;
use rune::tok::Family;
use rune_kit::{Kit, StateColors};

use crate::chrome_colors::{contrast, mix};

/// The music font: Bravura, whose glyphs follow the SMuFL layout (clefs, noteheads, flags,
/// rests, accidentals). Licensed under the SIL Open Font License; the license is beside it in
/// `fonts/` and ships in the app bundle.
pub const MUSIC_FONT: Family = Family::Named("Bravura");

/// The sans and mono faces of the interface. Rune brings Inter, but uses it only when it is
/// named; the Mac keeps its own mono.
pub const UI_FONT_FAMILIES: (&str, &str) = if cfg!(target_os = "macos") {
    (SANS, "ui-monospace")
} else {
    (SANS, BUNDLED_MONO)
};

const SANS: &str = "Inter";
const BUNDLED_MONO: &str = "IBM Plex Mono";

/// Serif face for the paper's words. No serif is bundled, so the list ends in the sans.
pub(crate) const HEADER_FONT: Family = Family::Named("Iowan Old Style, Palatino, Georgia, Inter");

/// The font files of the app; their licenses are in `fonts/`. A PDF carries them too. Rune shows
/// its own Inter, and has IBM Plex Mono only for the web.
pub static BRAVURA: &[u8] = include_bytes!("../fonts/Bravura.otf");
pub static PLEX_MONO: &[u8] = include_bytes!("../fonts/IBMPlexMono-Regular.ttf");
pub static INTER: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");
pub static INTER_SEMIBOLD: &[u8] = include_bytes!("../fonts/Inter-SemiBold.ttf");

/// Register the fonts that ship inside the app and return their family names. Call once at
/// startup, before the first frame; a repeat call registers nothing new.
pub fn register_bundled_fonts() -> Vec<String> {
    [BRAVURA, PLEX_MONO]
        .into_iter()
        .flat_map(rune::text::add_static_font)
        .collect()
}

/// The cursor orange.
pub(crate) fn accent() -> Color {
    Color::srgb(0xf28519)
}

fn paper_red() -> StateColors {
    state_colors(0xfbe7ec, 0xb3274c, 0xe3a3b3)
}

/// The kit the score page draws with on the beige paper of Default Light.
///
/// Page: `white`. Ink: `black`. Subtitle: `text_muted`. Header labels: `text_faint`. Bar
/// numbers: `text_weak`. Staff and string lines: `icon_muted`. Header dividers: `border_base`.
/// Header rule: `border_strong`. Playhead: `info.fg`. A bar of the wrong length: `warning`.
pub(crate) fn paper_kit() -> Kit {
    let mut kit = Kit::neutral(false);
    kit.c.white = Color::srgb(0xfbf8f0);
    kit.c.black = Color::srgb(0x1b1a18);
    kit.c.text_muted = Color::srgb(0x5d5a53);
    kit.c.text_faint = Color::srgb(0x8d897f);
    kit.c.text_weak = Color::srgb(0x6f6b62);
    kit.c.icon_muted = Color::srgb(0x7d7971);
    kit.c.border_base = Color::srgb(0xd9d4c8);
    kit.c.border_strong = Color::srgb(0xcfc9bb);
    kit.c.success = state_colors(0xe8efe2, 0x3f6a3c, 0xb5c8ab);
    kit.c.warning = paper_red();
    // The strip's cyan, deep enough to read, apart from the orange of the cursor.
    kit.c.info.fg = Color::srgb(0x0b7f9e);
    orange_cursor(&mut kit);
    kit
}

const TINT_STEPS: u8 = 16;

/// `amount` of `ink` on `paper`. On light paper the same amount shows less than on dark, so there
/// it grows until the contrast is `least`, or it is the ink itself.
fn tint(paper: Color, ink: Color, amount: f32, least: f32) -> Color {
    let mut shown = mix(paper, ink, amount);
    if contrast(paper, Color::BLACK) < contrast(paper, Color::WHITE) {
        return shown;
    }
    let mut step = 1;
    while contrast(shown, paper) < least && step <= TINT_STEPS {
        let more = (1.0 - amount) * f32::from(step) / f32::from(TINT_STEPS);
        shown = mix(paper, ink, amount + more);
        step += 1;
    }
    shown
}

/// The kit for paper in a theme's own colours: `paper` with `ink` on it. It paints the same
/// things as `paper_kit`; `theme` gives the rest.
pub(crate) fn themed_paper_kit(theme: Kit, paper: Color, ink: Color, playhead: Color) -> Kit {
    let mut kit = theme;
    kit.c.white = paper;
    kit.c.black = ink;
    kit.c.text_muted = tint(paper, ink, 0.72, 4.5);
    kit.c.text_faint = tint(paper, ink, 0.45, 3.0);
    kit.c.text_weak = tint(paper, ink, 0.6, 4.5);
    kit.c.icon_muted = tint(paper, ink, 0.4, 3.0);
    kit.c.border_base = mix(paper, ink, 0.18);
    kit.c.border_strong = mix(paper, ink, 0.24);
    kit.c.info.fg = playhead;
    // Red, as on beige: the theme's amber is too close to the cursor. Beige's own where the
    // theme's red is too pale.
    kit.c.warning = if contrast(kit.c.danger.fg, paper) >= 3.0 {
        kit.c.danger
    } else {
        paper_red()
    };
    orange_cursor(&mut kit);
    kit
}

fn orange_cursor(kit: &mut Kit) {
    kit.c.bg_accent = accent();
    kit.c.text_accent = accent();
    kit.c.icon_accent = accent();
    kit.c.submit_fg = Color::srgb(0x1d1204);
    kit.c.submit_icon = kit.c.submit_fg;
}

fn state_colors(bg: u32, fg: u32, border: u32) -> StateColors {
    StateColors {
        bg: Color::srgb(bg),
        fg: Color::srgb(fg),
        border: Color::srgb(border),
        icon: Color::srgb(fg),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::text::{FontConfig, TextSystem};

    #[test]
    fn a_machine_without_the_mac_fonts_shows_the_bundled_ones() {
        let config = FontConfig::new()
            .bundled_fonts(true)
            .fonts(&[BRAVURA, PLEX_MONO])
            .families(SANS, BUNDLED_MONO)
            .system_fonts(false);
        let text = TextSystem::with_config(config);
        let shown = [Family::Sans, HEADER_FONT, Family::Mono, MUSIC_FONT]
            .map(|family| text.resolved_family(family).unwrap_or_default());
        assert_eq!(shown, ["Inter", "Inter", "IBM Plex Mono", "Bravura"]);
    }
}
