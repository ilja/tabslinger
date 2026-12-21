//! The window's root view. For now it shows the app's name under a treble clef, which proves
//! that the bundled music font draws through Rune's text.

use rune::tok::TextStyle;
use rune::{Cx, El, col, text};
use tabslinger_ui::{MUSIC_FONT, SPACE_16, tabslinger_kit};

use crate::AppState;

/// SMuFL `gClef8vb`: the treble clef with an 8 below, which guitar music is written in.
const GUITAR_TREBLE_CLEF: &str = "\u{E052}";
const CLEF_SIZE: f32 = 96.0;

pub fn app_view(_state: &AppState, cx: &mut Cx<AppState>) -> El {
    let kit = tabslinger_kit(cx.system_dark());
    let clef = text(GUITAR_TREBLE_CLEF)
        .key("guitar-treble-clef")
        .font(TextStyle {
            family: MUSIC_FONT,
            size: CLEF_SIZE,
            // Bravura's line box is far taller than its glyphs; hold the clef to twice its size.
            line_height: CLEF_SIZE * 2.0,
            ..kit.ty.ui
        })
        .color(kit.c.text_base);
    let name = text("TabSlinger")
        .key("app-name")
        .font(kit.ty.body_medium)
        .color(kit.c.text_muted);
    col()
        .w_full()
        .h_full()
        .center()
        .gap(SPACE_16)
        .fill(kit.c.page)
        .child(clef)
        .child(name)
}
