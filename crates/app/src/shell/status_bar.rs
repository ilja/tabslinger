//! The status bar: mode, cursor position, key hints or the last error, and the song's summary.
//! An open lens names itself as the mode and shows its own keys.

use rune::El;
use rune_kit::Kit;
use tabslinger_ui::{ChromeColors, KeyCapColors, bar_button, frame_text, key_cap, mono_text};

use crate::app_state::AppState;
use crate::shell::Popup;
use crate::shell::playability::COUNT_KEY;

const STATUS_HEIGHT: f32 = 30.0;
const CHIP_PADDING: f32 = 14.0;
const HINT_GAP: f32 = 6.0;
const HINT_MARGIN: f32 = 15.0;

/// How many of a lens's own keys a compact bar shows.
const COMPACT_LENS_HINTS: usize = 3;

/// The keys and what they do.
const HINTS: [(&str, &str); 6] = [
    ("0–9", "Fret"),
    ("← →", "Beat"),
    ("↑ ↓", "String"),
    ("⌃1–8", "Length"),
    ("Space", "Pad bar"),
    ("⇧Space", "Play"),
];

/// The open lens as the status bar shows it.
pub struct LensStatus {
    pub name: &'static str,
    /// Its keys, before Enter and Esc.
    pub hints: &'static [(&'static str, &'static str)],
}

pub struct StatusBar<'a> {
    pub lens: Option<LensStatus>,
    pub position: String,
    /// The song has more than one voice.
    pub voices: bool,
    pub summary: String,
    pub error: Option<&'a str>,
    /// How many playability notes the song has.
    pub playability: usize,
    pub compact: bool,
}

pub fn status_bar(bar: StatusBar, kit: &Kit, chrome: &ChromeColors) -> El {
    let (mode_name, mode_fill, mode_ink) = match &bar.lens {
        Some(lens) => (
            format!("{} LENS", lens.name.to_uppercase()),
            chrome.accent,
            chrome.accent_ink,
        ),
        None => ("NOTE".to_string(), kit.c.border_base, kit.c.text_base),
    };
    let mode = rune::row()
        .key("status-mode")
        .h_full()
        .px(CHIP_PADDING)
        .center()
        .fill(mode_fill)
        .child(mono_text(mode_name, 11.0, 700.0, mode_ink));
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
    let cap = match bar.lens {
        Some(_) => KeyCapColors {
            fill: chrome.kbd_bg,
            border: chrome.accent.alpha(0.35),
            text: chrome.accent_text,
        },
        None => KeyCapColors::of(chrome),
    };
    let lens_open = bar.lens.is_some();
    row = match (bar.error, bar.lens) {
        (Some(message), _) => row.child(
            frame_text(message, 12.0, 500.0, kit.c.danger.fg)
                .key("status-error")
                .role("alert")
                .ml(HINT_MARGIN)
                .truncate(),
        ),
        (None, Some(lens)) => {
            // A compact bar keeps the lens's first keys beside Enter and Esc.
            let shown = if bar.compact {
                COMPACT_LENS_HINTS
            } else {
                lens.hints.len()
            };
            row.children(
                lens.hints
                    .iter()
                    .take(shown)
                    .chain(&[("Enter", "Apply"), ("Esc", "Close")])
                    .map(|&hint| key_hint(hint, cap, kit)),
            )
        }
        (None, None) => {
            let voice_hint = bar.voices.then_some(("⌃⌥1–4", "Voice"));
            let hints = HINTS.into_iter().chain(voice_hint.filter(|_| !bar.compact));
            row.children(hints.map(|hint| key_hint(hint, cap, kit)))
        }
    };
    row = row.child(rune::spacer());
    // A lens's hints take the summary's room.
    if !bar.compact && !lens_open {
        row = row.child(
            frame_text(bar.summary, 11.5, 400.0, kit.c.text_muted)
                .pr(CHIP_PADDING)
                .shrink_by(0.0),
        );
    }
    if bar.playability > 0 {
        row = row.child(playability_button(
            bar.playability,
            bar.compact,
            kit,
            chrome,
        ));
    }
    row.child(keys_button(kit, chrome))
}

/// Opens the list of playability notes. A compact bar shows only their number.
fn playability_button(count: usize, compact: bool, kit: &Kit, chrome: &ChromeColors) -> El {
    let notes = if count == 1 { "note" } else { "notes" };
    let name = format!("{count} playability {notes}");
    let shown = if compact {
        format!("⚠ {count}")
    } else {
        name.clone()
    };
    bar_button(COUNT_KEY, &name, kit)
        .h_full()
        .px(CHIP_PADDING)
        .items_center()
        .radius(0.0)
        .on_press(|s: &mut AppState| s.show_popup(Popup::Warnings))
        .child(frame_text(shown, 11.5, 600.0, chrome.accent_text))
}

fn keys_button(kit: &Kit, chrome: &ChromeColors) -> El {
    bar_button("status-keys", "Keyboard shortcuts", kit)
        .h_full()
        .px(CHIP_PADDING)
        .gap(HINT_GAP)
        .items_center()
        .radius(0.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], kit.c.border_base)
        .on_press(|s: &mut AppState| s.show_popup(Popup::Keys))
        .child(key_cap("?", KeyCapColors::of(chrome)))
        .child(frame_text("keys", 12.0, 600.0, kit.c.text_base))
}

fn key_hint((key, action): (&str, &str), cap: KeyCapColors, kit: &Kit) -> El {
    rune::row()
        .ml(HINT_MARGIN)
        .gap(HINT_GAP)
        .items_center()
        .shrink_by(0.0)
        .child(key_cap(key, cap))
        .child(frame_text(action, 12.0, 400.0, kit.c.text_base))
}
