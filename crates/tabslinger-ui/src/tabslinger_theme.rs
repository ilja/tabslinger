//! The kit TabSlinger draws with (Rune's standard neutral kit, which holds every colour) and
//! the fonts compiled into the app.

use rune::tok::Family;
use rune_kit::Kit;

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
    Kit::neutral(dark)
}
