//! The frame colours the kit has no token for, resolved from a theme file. Every theme gives a
//! full set: a token the theme does not set, or that cannot be read on its ground, is derived
//! from the card colours.

use rune::Color;
use rune::theme::Theme;

/// Smallest contrast for frame text against its ground.
const MIN_TEXT_CONTRAST: f32 = 3.0;

/// The colours a theme file sets. Only the card colours are required.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ThemeColors {
    /// The background of the panels (`editor-bg`, else `bg`).
    pub card_bg: Color,
    /// The text on the panels (`editor-fg`, else `fg`).
    pub card_fg: Color,
    /// The desk behind the page (`sidebar-bg`, else `app-bg`, else `bg`, else `card_bg`).
    pub page_bg: Color,
    pub muted_fg: Option<Color>,
    pub border: Option<Color>,
    pub accent: Option<Color>,
    pub danger: Option<Color>,
    titlebar_bg: Option<Color>,
    statusbar_bg: Option<Color>,
    muted_bg: Option<Color>,
    control_border: Option<Color>,
    strong_border: Option<Color>,
    code_bg: Option<Color>,
    kbd_bg: Option<Color>,
    kbd_border: Option<Color>,
    kbd_fg: Option<Color>,
    marker: Option<Color>,
    selection: Option<Color>,
    selection_ring: Option<Color>,
    accent_fg: Option<Color>,
    accent_soft: Option<Color>,
    accent_text: Option<Color>,
    accent_weak: Option<Color>,
    link: Option<Color>,
}

impl ThemeColors {
    pub fn from_theme(theme: &Theme) -> Result<Self, String> {
        let color = |token: &str| theme.try_color(token);
        let card_bg = color("editor-bg")
            .or_else(|| color("bg"))
            .ok_or("Theme requires an editor-bg or bg color")?;
        let card_fg = color("editor-fg")
            .or_else(|| color("fg"))
            .ok_or("Theme requires an editor-fg or fg color")?;
        let page_bg = color("sidebar-bg")
            .or_else(|| color("app-bg"))
            .or_else(|| color("bg"))
            .unwrap_or(card_bg);
        Ok(Self {
            card_bg,
            card_fg,
            page_bg,
            muted_fg: color("muted-fg"),
            border: color("border"),
            accent: color("accent"),
            danger: color("danger"),
            titlebar_bg: color("titlebar-bg"),
            statusbar_bg: color("statusbar-bg"),
            muted_bg: color("muted-bg"),
            control_border: color("control-border"),
            strong_border: color("strong-border"),
            code_bg: color("code-bg"),
            kbd_bg: color("kbd-bg"),
            kbd_border: color("kbd-border"),
            kbd_fg: color("kbd-fg"),
            marker: color("marker"),
            selection: color("selection"),
            selection_ring: color("selection-ring"),
            accent_fg: color("accent-fg"),
            accent_soft: color("accent-soft"),
            accent_text: color("accent-text"),
            accent_weak: color("accent-weak"),
            link: color("link"),
        })
    }
}

/// Opaque colours for the parts of the window frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromeColors {
    pub top_bar: Color,
    pub strip: Color,
    pub status_bar: Color,
    /// Toolbar and palette panel.
    pub panel: Color,
    pub control_fill: Color,
    pub control_border: Color,
    pub strong_border: Color,
    pub inset_well: Color,
    pub kbd_bg: Color,
    pub kbd_border: Color,
    pub kbd_text: Color,
    pub faint_text: Color,
    pub selected_fill: Color,
    pub selected_ring: Color,
    pub accent: Color,
    pub accent_ink: Color,
    /// Text on an `accent_ink` ground.
    pub accent_soft: Color,
    /// Accent-tinted text on the status bar.
    pub accent_text: Color,
    /// Accent-tinted text on a control.
    pub accent_weak: Color,
    pub link: Color,
}

impl ChromeColors {
    pub(crate) fn resolve(theme: &ThemeColors, accent: Color, muted: Color) -> Self {
        let panel = opaque_over(theme.card_bg, theme.card_bg);
        let text = opaque_over(theme.card_fg, panel);
        let tint = |amount: f32| mix(panel, text, amount);
        // A theme ground is used only when the panel text stays readable on it.
        let ground = |token: Option<Color>, fallback: Color| {
            token
                .map(|color| opaque_over(color, panel))
                .filter(|&color| contrast(color, text) >= MIN_TEXT_CONTRAST)
                .unwrap_or(fallback)
        };
        let line = |token: Option<Color>, fallback: Color| {
            token.map_or(fallback, |color| opaque_over(color, panel))
        };
        let label = |token: Option<Color>, on: Color, fallback: Color| {
            let readable = |color: Color| contrast(opaque_over(color, on), on) >= MIN_TEXT_CONTRAST;
            let color = [token, Some(fallback), Some(text)]
                .into_iter()
                .flatten()
                .find(|&color| readable(color))
                .unwrap_or_else(|| black_or_white_on(on));
            opaque_over(color, on)
        };

        let status_bar = ground(theme.statusbar_bg, ground(Some(theme.page_bg), panel));
        let control_fill = ground(theme.muted_bg, tint(0.06));
        let inset_well = ground(theme.code_bg, ground(Some(theme.page_bg), tint(0.03)));
        let strong_border = line(theme.strong_border, tint(0.28));
        let kbd_bg = ground(theme.kbd_bg, inset_well);
        let accent_ink = theme
            .accent_fg
            .map(|color| opaque_over(color, accent))
            .filter(|&color| contrast(color, accent) >= 4.5)
            .unwrap_or_else(|| black_or_white_on(accent));
        Self {
            top_bar: ground(theme.titlebar_bg, tint(0.04)),
            strip: status_bar,
            status_bar,
            panel,
            control_fill,
            control_border: line(theme.control_border.or(theme.border), tint(0.16)),
            strong_border,
            inset_well,
            kbd_bg,
            kbd_border: line(theme.kbd_border, strong_border),
            kbd_text: label(theme.kbd_fg, kbd_bg, muted),
            faint_text: label(theme.marker, panel, muted),
            selected_fill: ground(theme.selection, mix(panel, accent, 0.18)),
            selected_ring: line(theme.selection_ring, accent),
            accent,
            accent_ink,
            accent_soft: label(theme.accent_soft, accent_ink, accent),
            accent_text: label(theme.accent_text, status_bar, accent),
            accent_weak: label(theme.accent_weak, control_fill, accent),
            link: label(theme.link, panel, accent),
        }
    }
}

/// `color` as it shows over `ground`.
pub(crate) fn opaque_over(color: Color, ground: Color) -> Color {
    if color.a >= 1.0 {
        return color;
    }
    mix(ground, Color { a: 1.0, ..color }, color.a.clamp(0.0, 1.0))
}

/// `from` moved `amount` of the way to `to`, opaque.
pub(crate) fn mix(from: Color, to: Color, amount: f32) -> Color {
    let channel = |a: f32, b: f32| a + (b - a) * amount;
    Color {
        r: channel(from.r, to.r),
        g: channel(from.g, to.g),
        b: channel(from.b, to.b),
        a: 1.0,
    }
}

pub(crate) fn contrast(a: Color, b: Color) -> f32 {
    let (la, lb) = (a.luminance(), b.luminance());
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `color` when it reaches `min_ratio` contrast over `ground`, else `fallback`.
pub(crate) fn ensure_readable(
    color: Color,
    ground: Color,
    fallback: Color,
    min_ratio: f32,
) -> Color {
    if contrast(opaque_over(color, ground), ground) >= min_ratio {
        color
    } else {
        fallback
    }
}

fn black_or_white_on(ground: Color) -> Color {
    if contrast(Color::BLACK, ground) >= contrast(Color::WHITE, ground) {
        Color::BLACK
    } else {
        Color::WHITE
    }
}
