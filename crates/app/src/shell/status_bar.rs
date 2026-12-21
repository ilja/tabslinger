//! The status bar: mode, cursor position, key hints or the last error, and the song's summary.

use rune::El;
use rune_kit::Kit;
use tabslinger_ui::{ChromeColors, KeyCapColors, frame_text, key_cap, mono_text};

const STATUS_HEIGHT: f32 = 30.0;
const CHIP_PADDING: f32 = 14.0;
const HINT_GAP: f32 = 6.0;
const HINT_MARGIN: f32 = 15.0;

/// The keys and what they do.
const HINTS: [(&str, &str); 5] = [
    ("0–9", "Fret"),
    ("← →", "Beat"),
    ("↑ ↓", "String"),
    ("⌃1–8", "Length"),
    ("Space", "Pad bar"),
];

pub struct StatusBar<'a> {
    pub position: String,
    pub summary: String,
    pub error: Option<&'a str>,
    pub compact: bool,
}

pub fn status_bar(bar: StatusBar, kit: &Kit, chrome: &ChromeColors) -> El {
    let mode = rune::row()
        .h_full()
        .px(CHIP_PADDING)
        .center()
        .fill(kit.c.border_base)
        .child(mono_text("NOTE", 11.0, 700.0, kit.c.text_base));
    let position = rune::row()
        .h_full()
        .px(CHIP_PADDING)
        .items_center()
        .border_sides([0.0, 1.0, 0.0, 0.0], kit.c.border_base)
        .child(mono_text(bar.position, 11.0, 400.0, kit.c.text_muted));
    let mut row = rune::row()
        .key("status-bar")
        .h(STATUS_HEIGHT)
        .w_full()
        .shrink_by(0.0)
        .items_center()
        .fill(chrome.status_bar)
        .border_sides([1.0, 0.0, 0.0, 0.0], kit.c.border_base)
        .child(mode.shrink_by(0.0))
        .child(position.shrink_by(0.0));
    row = match bar.error {
        Some(message) => row.child(
            frame_text(message, 12.0, 500.0, kit.c.danger.fg)
                .key("status-error")
                .role("alert")
                .ml(HINT_MARGIN)
                .truncate(),
        ),
        None => row.children(HINTS.map(|hint| key_hint(hint, kit, chrome))),
    };
    if bar.compact {
        return row;
    }
    row.child(rune::spacer()).child(
        frame_text(bar.summary, 11.5, 400.0, kit.c.text_muted)
            .pr(CHIP_PADDING)
            .shrink_by(0.0),
    )
}

fn key_hint((key, action): (&str, &str), kit: &Kit, chrome: &ChromeColors) -> El {
    rune::row()
        .ml(HINT_MARGIN)
        .gap(HINT_GAP)
        .items_center()
        .shrink_by(0.0)
        .child(key_cap(key, KeyCapColors::of(chrome)))
        .child(frame_text(action, 12.0, 400.0, kit.c.text_base))
}
