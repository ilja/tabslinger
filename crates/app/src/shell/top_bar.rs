//! The top bar, which is also the title bar: the app's name, the transport and the zoom.

use std::sync::LazyLock;

use rune::image::png_rgba_bytes;
use rune::{ChromeInsets, El, Pixels};
use rune_kit::Kit;
use tabslinger_ui::{
    ChromeColors, SPACE_4, SPACE_8, SPACE_12, SPACE_16, bar_button, disabled_unless, frame_text,
    mono_text,
};

use crate::app_state::AppState;
use crate::shell::transport::{Transport, transport};
use crate::zoom::Zoom;

pub const TOP_BAR_HEIGHT: f32 = 48.0;
const TITLE_GAP: f32 = 12.0;
const LOGO_SIZE: f32 = 26.0;
const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo.png");
const ZOOM_BUTTON_SIZE: f32 = 24.0;
const ZOOM_VALUE_WIDTH: f32 = 38.0;

/// What the top bar shows.
pub struct TopBar {
    pub transport: Transport,
    pub zoom: Zoom,
    /// Room the window's own controls take at the two ends.
    pub insets: ChromeInsets,
    pub compact: bool,
}

pub fn top_bar(bar: &TopBar, kit: &Kit, chrome: &ChromeColors) -> El {
    rune::row()
        .key("top-bar")
        .h(TOP_BAR_HEIGHT)
        .w_full()
        .shrink_by(0.0)
        .items_center()
        .gap(SPACE_12)
        .pl(start_padding(bar.insets.leading))
        .pr(bar.insets.trailing + SPACE_16)
        .fill(chrome.top_bar)
        .border_sides([0.0, 0.0, 1.0, 0.0], kit.c.border_base)
        .window_drag()
        .child(app_name(kit))
        .child(transport(&bar.transport, bar.compact, kit, chrome))
        .child(
            rune::row()
                .w(0.0)
                .grow(1.0)
                .justify_end()
                .items_center()
                .gap(SPACE_8)
                .child(zoom_control(bar.zoom, kit, chrome)),
        )
}

/// Clear of the window's controls when they sit at the start of the bar.
fn start_padding(controls: f32) -> f32 {
    if controls > 0.0 {
        controls + SPACE_12
    } else {
        SPACE_16
    }
}

fn app_name(kit: &Kit) -> El {
    rune::row()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .child(logo())
        .child(
            frame_text("TabSlinger", 15.0, 700.0, kit.c.text_base)
                .ml(TITLE_GAP)
                .truncate(),
        )
}

fn logo() -> El {
    static PIXELS: LazyLock<Pixels> = LazyLock::new(|| {
        let (width, height, rgba) = png_rgba_bytes(LOGO_PNG).expect("the bundled logo is a PNG");
        Pixels::from_rgba(width, height, rgba)
    });
    rune::el()
        .size(LOGO_SIZE, LOGO_SIZE)
        .shrink_by(0.0)
        .pixels(&PIXELS)
}

fn zoom_control(zoom: Zoom, kit: &Kit, chrome: &ChromeColors) -> El {
    let percent = format!("{}%", zoom.percent());
    rune::row()
        .items_center()
        .gap(SPACE_4)
        .child(disabled_unless(
            zoom_button("zoom-out", "Zoom out", "−", kit, chrome).on_press(AppState::zoom_out),
            zoom.stepped_out() != zoom,
        ))
        .child(
            bar_button("zoom-reset", "Actual size", kit)
                .w(ZOOM_VALUE_WIDTH)
                .h(ZOOM_BUTTON_SIZE)
                .center()
                .on_press(AppState::zoom_reset)
                .child(mono_text(percent, 12.0, 400.0, kit.c.text_base)),
        )
        .child(disabled_unless(
            zoom_button("zoom-in", "Zoom in", "+", kit, chrome).on_press(AppState::zoom_in),
            zoom.stepped_in() != zoom,
        ))
}

fn zoom_button(key: &str, name: &str, sign: &str, kit: &Kit, chrome: &ChromeColors) -> El {
    bar_button(key, name, kit)
        .size(ZOOM_BUTTON_SIZE, ZOOM_BUTTON_SIZE)
        .center()
        .child(mono_text(sign, 14.0, 400.0, chrome.kbd_text))
}
