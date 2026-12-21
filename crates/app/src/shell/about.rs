//! The About box: the app's version and the commit it was built from.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Dialog};

use crate::VERSION;
use crate::app_state::AppState;
use crate::shell::Popup;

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
    Dialog::alert("about", "TabSlinger")
        .open(true)
        .width(WIDTH)
        .fit()
        .description(format!("Version {VERSION}"))
        .close_button(false)
        .footer(ok)
        .on_close(AppState::close_popup)
        .build(kit, layer);
}
