//! The About box: the logo, the app's version and the commit it was built from.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Dialog};
use tabslinger_ui::{SPACE_4, SPACE_12, frame_text};

use crate::VERSION;
use crate::app_state::AppState;
use crate::shell::Popup;
use crate::shell::logo::large_logo;

const WIDTH: f32 = 360.0;

/// Mount the About box, when open, into `layer`.
pub fn about_box(state: &AppState, layer: &mut Vec<El>) {
    if !matches!(state.popup, Some(Popup::About)) {
        return;
    }
    let kit = state.appearance.kit();
    let ok = Button::new("OK")
        .variant(ButtonVariant::Contrast)
        .on_press(|s: &mut AppState, _: &mut Tx| s.close_popup())
        .build(kit)
        .key("about-ok")
        .default_button()
        .autofocus();
    let version = format!("Version {VERSION}");
    let body = rune::col()
        .w_full()
        .items_center()
        .gap(SPACE_4)
        .child(large_logo().mb(SPACE_12))
        .child(frame_text("TabSlinger", 20.0, 700.0, kit.c.text_base))
        .child(frame_text(version, 13.0, 400.0, kit.c.text_muted));
    Dialog::alert("about", "About TabSlinger")
        .open(true)
        .width(WIDTH)
        .fit()
        .body_padded(true)
        .child(body)
        .close_button(false)
        .footer(ok)
        .on_close(AppState::close_popup)
        .build(kit, layer);
}
