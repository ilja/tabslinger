//! The top bar, which is also the title bar: the song's name, the transport that playback will
//! fill, the command palette's button and the zoom.

use rune::{ChromeInsets, Color, El, LineCap, Shape};
use rune_kit::Kit;
use tabslinger_core::CursorReadout;
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_4, SPACE_8, SPACE_12, SPACE_16, bar_button, disabled_unless,
    frame_text, key_cap, key_names, mono_text,
};

use crate::app_state::AppState;
use crate::zoom::Zoom;

pub const TOP_BAR_HEIGHT: f32 = 48.0;
const TITLE_GAP: f32 = 12.0;
const EXTENSION_GAP: f32 = 6.0;
const LOGO_SIZE: (f32, f32) = (26.0, 24.0);
const LOGO_STROKE: f32 = 3.2;
/// x, top and bottom of each of the logo's five bars.
const LOGO_BARS: [[f32; 3]; 5] = [
    [2.0, 15.0, 20.0],
    [7.4, 10.0, 19.0],
    [12.8, 6.0, 20.0],
    [18.2, 3.0, 16.0],
    [23.6, 8.0, 15.0],
];
const TRANSPORT_HEIGHT: f32 = 32.0;
const TRANSPORT_GAP: f32 = 13.0;
const TRANSPORT_RADIUS: f32 = 7.0;
const TRANSPORT_DIM: f32 = 0.42;
const TRANSPORT_DASH: (f32, f32) = (4.0, 3.0);
const ICON_SIZE: f32 = 16.0;
const SMALL_RADIUS: f32 = 5.0;
const COUNTER_PADDING: (f32, f32) = (9.0, 3.0);
const COUNTER_GAP: f32 = 10.0;
const ZOOM_BUTTON_SIZE: f32 = 24.0;
const ZOOM_VALUE_WIDTH: f32 = 38.0;
const COMMANDS_HEIGHT: f32 = 28.0;
const SEPARATOR: (f32, f32) = (1.0, 24.0);

/// What the top bar shows.
pub struct TopBar<'a> {
    pub title: &'a str,
    pub tempo_bpm: u16,
    pub readout: &'a CursorReadout,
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
        .child(song_name(bar, kit, chrome))
        .child(transport(bar, kit, chrome))
        .child(
            rune::row()
                .w(0.0)
                .grow(1.0)
                .justify_end()
                .items_center()
                .gap(SPACE_8)
                .child(commands_button(bar.compact, kit, chrome))
                .child(
                    rune::el()
                        .size(SEPARATOR.0, SEPARATOR.1)
                        .shrink_by(0.0)
                        .fill(chrome.strong_border),
                )
                .child(zoom_control(bar.zoom, kit, chrome)),
        )
}

/// Opens the command palette.
fn commands_button(compact: bool, kit: &Kit, chrome: &ChromeColors) -> El {
    let ink = kit.c.text_base;
    let lens = Shape::new()
        .stroke_with(circle(6.5, 6.5, 4.5), true, 1.5, LineCap::Round, ink)
        .line([10.0, 10.0], [14.0, 14.0], 1.5, LineCap::Round, ink);
    let button = bar_button("commands", "Commands", kit)
        .h(COMMANDS_HEIGHT)
        .px(SPACE_8)
        .gap(SPACE_8)
        .items_center()
        .help(format!("Command Palette ({})", key_names("⌘P")))
        .on_press(|s: &mut AppState| s.toggle_commands())
        .child(rune::canvas(lens).size(ICON_SIZE, ICON_SIZE));
    let button = if compact {
        button
    } else {
        button.child(frame_text("Commands", 13.0, 400.0, ink))
    };
    button.child(key_cap("⌘P", KeyCapColors::of(chrome)))
}

fn circle(x: f32, y: f32, radius: f32) -> [[f32; 2]; 16] {
    std::array::from_fn(|step| {
        let turn = step as f32 / 16.0 * std::f32::consts::TAU;
        [x + radius * turn.cos(), y + radius * turn.sin()]
    })
}

/// Clear of the window's controls when they sit at the start of the bar.
fn start_padding(controls: f32) -> f32 {
    if controls > 0.0 {
        controls + SPACE_12
    } else {
        SPACE_16
    }
}

fn song_name(bar: &TopBar, kit: &Kit, chrome: &ChromeColors) -> El {
    rune::row()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .child(logo(chrome.link))
        .child(
            frame_text(bar.title, 15.0, 700.0, kit.c.text_base)
                .ml(TITLE_GAP)
                .truncate(),
        )
        .child(
            frame_text(".tabslinger", 11.5, 500.0, chrome.faint_text)
                .ml(EXTENSION_GAP)
                .shrink_by(0.0),
        )
}

fn logo(color: Color) -> El {
    let shape = LOGO_BARS
        .iter()
        .fold(Shape::new(), |shape, &[x, top, bottom]| {
            shape.line([x, top], [x, bottom], LOGO_STROKE, LineCap::Round, color)
        });
    rune::canvas(shape)
        .size(LOGO_SIZE.0, LOGO_SIZE.1)
        .shrink_by(0.0)
}

/// The place for playback: inactive, with the cursor's time and the song's tempo.
fn transport(bar: &TopBar, kit: &Kit, chrome: &ChromeColors) -> El {
    let icons = [skip_back, stop, play, repeat]
        .into_iter()
        .map(|icon| rune::canvas(icon(kit.c.text_base)).size(ICON_SIZE, ICON_SIZE));
    let slot = rune::row()
        .key("transport")
        .label("Transport")
        .h(TRANSPORT_HEIGHT)
        .shrink_by(0.0)
        .items_center()
        .gap(TRANSPORT_GAP)
        .pl(SPACE_12)
        .pr(EXTENSION_GAP)
        .radius(TRANSPORT_RADIUS)
        .border(1.0, chrome.strong_border)
        .border_dash(TRANSPORT_DASH.0, TRANSPORT_DASH.1)
        .child(
            rune::row()
                .gap(TRANSPORT_GAP)
                .items_center()
                .opacity(TRANSPORT_DIM)
                .children(icons),
        )
        .child(counter(bar, kit, chrome));
    if bar.compact {
        return slot;
    }
    slot.child(
        rune::row()
            .px(SPACE_8)
            .py(SPACE_4)
            .radius(SPACE_4)
            .fill(chrome.control_fill)
            .child(frame_text(
                "Playback comes later",
                10.5,
                400.0,
                chrome.faint_text,
            )),
    )
}

fn counter(bar: &TopBar, kit: &Kit, chrome: &ChromeColors) -> El {
    rune::row()
        .items_center()
        .gap(COUNTER_GAP)
        .px(COUNTER_PADDING.0)
        .py(COUNTER_PADDING.1)
        .radius(SMALL_RADIUS)
        .fill(chrome.inset_well)
        .border(1.0, kit.c.border_base)
        .child(mono_text(
            bar.readout.counter_text(),
            13.5,
            500.0,
            chrome.kbd_text,
        ))
        .child(
            rune::row()
                .items_center()
                .gap(SPACE_4)
                .child(mono_text(
                    bar.tempo_bpm.to_string(),
                    13.5,
                    400.0,
                    chrome.kbd_text,
                ))
                .child(frame_text("BPM", 9.5, 400.0, chrome.faint_text)),
        )
}

fn skip_back(color: Color) -> Shape {
    Shape::new()
        .rect([2.0, 3.0, 2.0, 10.0], color)
        .fill([[14.0, 3.0], [14.0, 13.0], [5.0, 8.0]], color)
}

fn stop(color: Color) -> Shape {
    Shape::new().rounded_rect([2.0, 2.0, 12.0, 12.0], 2.0, color)
}

fn play(color: Color) -> Shape {
    Shape::new().fill([[2.0, 1.0], [15.0, 8.0], [2.0, 15.0]], color)
}

fn repeat(color: Color) -> Shape {
    let top = [[2.0, 8.0], [2.0, 4.0], [13.0, 4.0]];
    let bottom = [[14.0, 8.0], [14.0, 12.0], [3.0, 12.0]];
    Shape::new()
        .stroke_with(top, false, 1.5, LineCap::Round, color)
        .stroke_with(bottom, false, 1.5, LineCap::Round, color)
        .fill([[11.0, 1.0], [15.0, 4.0], [11.0, 7.0]], color)
        .fill([[5.0, 9.0], [1.0, 12.0], [5.0, 15.0]], color)
}

fn zoom_control(zoom: Zoom, kit: &Kit, chrome: &ChromeColors) -> El {
    let percent = format!("{}%", zoom.percent());
    rune::row()
        .items_center()
        .gap(SPACE_4)
        .child(disabled_unless(
            zoom_button("zoom-out", "Zoom out", "−", kit, chrome)
                .on_press(|s: &mut AppState| s.zoom_out()),
            zoom.stepped_out() != zoom,
        ))
        .child(
            bar_button("zoom-reset", "Actual size", kit)
                .w(ZOOM_VALUE_WIDTH)
                .h(ZOOM_BUTTON_SIZE)
                .center()
                .on_press(|s: &mut AppState| s.zoom_reset())
                .child(mono_text(percent, 12.0, 400.0, kit.c.text_base)),
        )
        .child(disabled_unless(
            zoom_button("zoom-in", "Zoom in", "+", kit, chrome)
                .on_press(|s: &mut AppState| s.zoom_in()),
            zoom.stepped_in() != zoom,
        ))
}

fn zoom_button(key: &str, name: &str, sign: &str, kit: &Kit, chrome: &ChromeColors) -> El {
    bar_button(key, name, kit)
        .size(ZOOM_BUTTON_SIZE, ZOOM_BUTTON_SIZE)
        .center()
        .child(mono_text(sign, 14.0, 400.0, chrome.kbd_text))
}
