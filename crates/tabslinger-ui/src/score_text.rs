//! Music glyphs and text leaves placed by their baseline.

use rune::tok::{Family, TextStyle};
use rune::{Color, El};

/// Serif face for the paper's words, with fallbacks.
pub(crate) const HEADER_FONT: Family = Family::Named("Iowan Old Style, Palatino, Georgia, serif");

/// Offset from a text leaf's top to its baseline, in logical points. The style is measured at
/// the display scale so the returned offset matches the quantized line box Rune lays out.
pub(crate) fn baseline_offset(text: &str, style: TextStyle, scale: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let scaled = TextStyle {
        size: style.size * scale,
        line_height: style.line_height * scale,
        ..style
    };
    rune::text::measure_line_metrics(text, scaled, None)
        .first()
        .map(|line| line.baseline / scale)
        .unwrap_or(0.0)
}

/// Left edge that centres a token of width `advance` on `center_x`.
pub(crate) fn centred_left(center_x: f32, advance: f32) -> f32 {
    center_x - advance * 0.5
}

/// A left-aligned text leaf whose baseline sits at `baseline_y`.
pub(crate) fn placed_text(
    value: &str,
    x: f32,
    baseline_y: f32,
    style: TextStyle,
    scale: f32,
    color: Color,
) -> El {
    let top = baseline_y - baseline_offset(value, style, scale);
    rune::text(value.to_string())
        .absolute(x, top)
        .font(style)
        .color(color)
}

/// A text leaf kept to `width`, ending in an ellipsis when it is longer.
pub(crate) fn cut_text(text: El, width: f32) -> El {
    text.w(width.max(0.0)).truncate()
}

/// A text leaf centred on `center_x` with its baseline at `baseline_y`.
pub(crate) fn centred_text(
    value: &str,
    center_x: f32,
    baseline_y: f32,
    style: TextStyle,
    scale: f32,
    color: Color,
) -> El {
    let left = centred_left(center_x, rune::text::advance(value, style));
    placed_text(value, left, baseline_y, style, scale, color)
}

/// A Bravura glyph leaf whose pen sits at `(x, y)` on the baseline.
pub(crate) fn music_glyph(c: char, x: f32, y: f32, em: f32, scale: f32, ink: Color) -> El {
    let style = TextStyle::new(em, 400.0)
        .family(crate::MUSIC_FONT)
        .lh(2.0 * em);
    let baseline = (style.line_height * scale * 0.5).floor() / scale;
    rune::text(c.to_string())
        .absolute(x, y - baseline)
        .font(style)
        .color(ink)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centres_a_token_on_its_anchor() {
        assert_eq!(centred_left(100.0, 8.0), 96.0);
        assert_eq!(centred_left(100.0, 7.0), 96.5);
        assert_eq!(centred_left(20.5, 0.0), 20.5);
    }
}
