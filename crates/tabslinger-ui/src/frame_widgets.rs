//! Small widgets of the window frame: text, key caps, buttons and glyphs.

use crate::key_names;
use rune::tok::{Family, TextStyle};
use rune::{Color, El};
use rune_kit::Kit;

use crate::chrome_colors::ChromeColors;
use crate::score_text::music_glyph;

const KEY_CAP_HEIGHT: f32 = 17.0;
const KEY_CAP_PADDING: f32 = 4.0;
const KEY_CAP_RADIUS: f32 = 4.0;
const KEY_CAP_TEXT: f32 = 10.0;
const SECTION_TEXT: f32 = 9.5;
const SECTION_TRACKING: f32 = 1.3;
const BUTTON_RADIUS: f32 = 6.0;
const DISABLED_OPACITY: f32 = 0.4;

/// One line of interface text.
pub fn frame_text(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    styled_text(value, TextStyle::new(size, weight), color)
}

/// One line of fixed-width text, for numbers and key names.
pub fn mono_text(value: impl Into<String>, size: f32, weight: f32, color: Color) -> El {
    styled_text(value, mono_style(size, weight), color)
}

fn mono_style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).family(Family::Mono)
}

/// The width of `frame_text`.
pub fn frame_text_width(value: &str, size: f32, weight: f32) -> f32 {
    rune::text::advance(value, TextStyle::new(size, weight))
}

/// An upper-case label over a group, such as "RHYTHM".
pub fn section_label(value: &str, color: Color) -> El {
    let style = TextStyle {
        tracking: SECTION_TRACKING,
        ..TextStyle::new(SECTION_TEXT, 700.0)
    };
    styled_text(value.to_uppercase(), style, color)
}

fn styled_text(value: impl Into<String>, style: TextStyle, color: Color) -> El {
    rune::text(value.into()).font(style).color(color)
}

/// The colours of one key cap.
#[derive(Debug, Clone, Copy)]
pub struct KeyCapColors {
    pub fill: Color,
    pub border: Color,
    pub text: Color,
}

impl KeyCapColors {
    pub fn of(chrome: &ChromeColors) -> Self {
        Self {
            fill: chrome.kbd_bg,
            border: chrome.kbd_border,
            text: chrome.kbd_text,
        }
    }
}

/// A drawn key with its name.
pub fn key_cap(name: &str, colors: KeyCapColors) -> El {
    rune::row()
        .h(KEY_CAP_HEIGHT)
        .min_w(KEY_CAP_HEIGHT)
        .px(KEY_CAP_PADDING)
        .center()
        .shrink_by(0.0)
        .radius(KEY_CAP_RADIUS)
        .fill(colors.fill)
        .border(1.0, colors.border)
        .child(mono_text(key_names(name), KEY_CAP_TEXT, 400.0, colors.text))
}

/// The width of the `key_cap` with this name.
pub fn key_cap_width(name: &str) -> f32 {
    let text = rune::text::advance(&key_names(name), mono_style(KEY_CAP_TEXT, 400.0));
    (text + 2.0 * KEY_CAP_PADDING).max(KEY_CAP_HEIGHT)
}

/// The base of a clickable part of the frame: a named button with a hover state. The caller
/// sets its size, content and press handler.
pub fn bar_button(key: &str, name: &str, kit: &Kit) -> El {
    rune::row()
        .key(key.to_string())
        .role("button")
        .label(name.to_string())
        .focusable(true)
        .shrink_by(0.0)
        .radius(BUTTON_RADIUS)
        .hover_fill(kit.c.hover)
}

/// Dim a button that cannot do anything now.
pub fn disabled_unless(button: El, enabled: bool) -> El {
    if enabled {
        button
    } else {
        button.disabled(true).opacity(DISABLED_OPACITY)
    }
}

/// A Bravura glyph centred across a box, with its baseline `baseline` points down.
pub fn glyph_box(
    glyph: char,
    size: (f32, f32),
    em: f32,
    baseline: f32,
    scale: f32,
    color: Color,
) -> El {
    let style = TextStyle::new(em, 400.0).family(crate::MUSIC_FONT);
    let advance = rune::text::advance(&glyph.to_string(), style);
    rune::el()
        .size(size.0, size.1)
        .shrink_by(0.0)
        .child(music_glyph(
            glyph,
            (size.0 - advance) * 0.5,
            baseline,
            em,
            scale,
            color,
        ))
}
