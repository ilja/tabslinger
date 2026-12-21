//! How wide a piece of text is, for layout without font metrics. The estimates lean wide,
//! so that marks keep clear of each other with any of the fallback faces.

use crate::draw_item::TextRole;

/// The width of `value` at `size`, in staff spaces.
pub(crate) fn text_width(role: TextRole, value: &str, size: f64) -> f64 {
    let weight = match role {
        TextRole::Fret
        | TextRole::Label
        | TextRole::BoldItalic
        | TextRole::Chord
        | TextRole::SectionLetter => 1.08,
        TextRole::BarNumber => 1.1,
        TextRole::SectionName | TextRole::Tempo | TextRole::Italic => 1.0,
    };
    value.chars().map(advance).sum::<f64>() * size * weight
}

/// The advance of one character as a share of the size.
fn advance(character: char) -> f64 {
    match character {
        'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.3,
        ' ' | 'f' | 'r' | 't' | 'I' | '(' | ')' => 0.4,
        'm' | 'w' | 'M' | 'W' => 0.9,
        'A'..='Z' | '\u{2014}' => 0.72,
        _ => 0.54,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_letters_take_less_room_than_wide_ones() {
        let width = |value| text_width(TextRole::Italic, value, 1.0);
        assert!(width("iiii") < width("aaaa"));
        assert!(width("aaaa") < width("MMMM"));
        assert!(width("P.M.") < width("let ring"));
    }
}
