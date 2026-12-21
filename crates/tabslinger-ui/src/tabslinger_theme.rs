//! The kit TabSlinger draws with (Rune's standard neutral kit, which holds every colour) and
//! the fonts compiled into the app.

use rune::Color;
use rune::tok::Family;
use rune_kit::{Kit, StateColors};

/// The music font: Bravura, whose glyphs follow the SMuFL layout (clefs, noteheads, flags,
/// rests, accidentals). Licensed under the SIL Open Font License; the license is beside it in
/// `fonts/` and ships in the app bundle.
pub const MUSIC_FONT: Family = Family::Named("Bravura");

const BUNDLED_FONTS: [&[u8]; 1] = [include_bytes!("../fonts/Bravura.otf")];

/// Register the fonts that ship inside the app and return their family names. Call once at
/// startup, before the first frame; a repeat call registers nothing new.
pub fn register_bundled_fonts() -> Vec<String> {
    BUNDLED_FONTS
        .into_iter()
        .flat_map(rune::text::add_static_font)
        .collect()
}

/// The kit for the light or dark appearance. TabSlinger's own colours enter the kit here.
pub fn tabslinger_kit(dark: bool) -> Kit {
    let mut kit = Kit::neutral(dark);
    let accent = Color::srgb(0xf28519);
    kit.c.bg_accent = accent;
    kit.c.text_accent = accent;
    kit.c.icon_accent = accent;
    kit.c.border_focus = accent;
    kit.c.border_active = accent;
    kit.c.submit_fg = Color::srgb(0x1d1204);
    kit.c.submit_icon = kit.c.submit_fg;
    if !dark {
        kit.c.success = StateColors {
            bg: Color::srgb(0xe8efe2),
            fg: Color::srgb(0x3f6a3c),
            border: Color::srgb(0xb5c8ab),
            icon: Color::srgb(0x3f6a3c),
        };
        kit.c.warning = StateColors {
            bg: Color::srgb(0xfbe7ec),
            fg: Color::srgb(0xb3274c),
            border: Color::srgb(0xe3a3b3),
            icon: Color::srgb(0xb3274c),
        };
    }
    kit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_kit_uses_the_cursor_accent_and_semantic_pills() {
        let light = tabslinger_kit(false);
        assert_eq!(light.c.bg_accent, Color::srgb(0xf28519));
        assert_eq!(light.c.warning.fg, Color::srgb(0xb3274c));
        assert_eq!(light.c.success.fg, Color::srgb(0x3f6a3c));
        assert_eq!(light.c.submit_fg, Color::srgb(0x1d1204));
    }

    #[test]
    fn dark_kit_keeps_the_accent() {
        let dark = tabslinger_kit(true);
        assert_eq!(dark.c.bg_accent, Color::srgb(0xf28519));
        assert_eq!(dark.c.text_accent, Color::srgb(0xf28519));
    }
}
