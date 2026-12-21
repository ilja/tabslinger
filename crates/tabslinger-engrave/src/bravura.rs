//! Bravura 1.482 metrics, in staff spaces.
//!
//! Numbers come from `redist/Bravura.json` (`engravingDefaults`, `glyphBBoxes`,
//! `glyphAdvanceWidths`, `glyphsWithAnchors`); code points follow SMuFL's `glyphnames.json`.
//! All glyphs draw at one em per four staff spaces, so `EM` is four.

/// Font size of every glyph, in staff spaces.
pub(crate) const EM: f64 = 4.0;

/// Thickness of one staff line.
pub(crate) const STAFF_LINE_THICKNESS: f64 = 0.13;
/// Thickness of a stem.
pub(crate) const STEM_THICKNESS: f64 = 0.12;
/// Thickness of a thin barline.
pub(crate) const THIN_BARLINE_THICKNESS: f64 = 0.16;
/// Thickness of a beam.
pub(crate) const BEAM_THICKNESS: f64 = 0.50;
/// Vertical distance between two beams.
pub(crate) const BEAM_SPACING: f64 = 0.25;
/// Thickness of a ledger line.
pub(crate) const LEGER_LINE_THICKNESS: f64 = 0.16;
/// How far a ledger line reaches past a notehead on each side.
pub(crate) const LEGER_LINE_EXTENSION: f64 = 0.40;

/// A glyph's code point and the width of its ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) codepoint: char,
    pub(crate) ink_width: f64,
}

/// A notehead and its stem anchors: stem-up south-east and stem-down north-west.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Notehead {
    pub(crate) glyph: Glyph,
    pub(crate) stem_up_se: Option<(f64, f64)>,
    pub(crate) stem_down_nw: Option<(f64, f64)>,
}

/// A whole notehead.
pub(crate) const NOTEHEAD_WHOLE: Notehead = Notehead {
    glyph: Glyph {
        codepoint: '\u{E0A2}',
        ink_width: 1.688,
    },
    stem_up_se: None,
    stem_down_nw: None,
};

/// A half notehead.
pub(crate) const NOTEHEAD_HALF: Notehead = Notehead {
    glyph: Glyph {
        codepoint: '\u{E0A3}',
        ink_width: 1.180,
    },
    stem_up_se: Some((1.18, 0.168)),
    stem_down_nw: Some((0.0, -0.168)),
};

/// A black notehead.
pub(crate) const NOTEHEAD_BLACK: Notehead = Notehead {
    glyph: Glyph {
        codepoint: '\u{E0A4}',
        ink_width: 1.180,
    },
    stem_up_se: Some((1.18, 0.168)),
    stem_down_nw: Some((0.0, -0.168)),
};

/// The cross notehead of a muted string.
pub(crate) const NOTEHEAD_X_BLACK: Notehead = Notehead {
    glyph: Glyph {
        codepoint: '\u{E0A9}',
        ink_width: 1.160,
    },
    stem_up_se: Some((1.16, 0.444)),
    stem_down_nw: Some((0.0, -0.440)),
};

/// The guitar clef, with the 8 below the staff.
pub(crate) const G_CLEF_8VB: Glyph = Glyph {
    codepoint: '\u{E052}',
    ink_width: 2.684,
};

/// The six-string tab clef.
pub(crate) const TAB_CLEF: Glyph = Glyph {
    codepoint: '\u{E06D}',
    ink_width: 1.644,
};

/// An augmentation dot.
pub(crate) const AUGMENTATION_DOT: Glyph = Glyph {
    codepoint: '\u{E1E7}',
    ink_width: 0.400,
};

/// A flat sign.
pub(crate) const ACCIDENTAL_FLAT: Glyph = Glyph {
    codepoint: '\u{E260}',
    ink_width: 0.904,
};

/// A natural sign.
pub(crate) const ACCIDENTAL_NATURAL: Glyph = Glyph {
    codepoint: '\u{E261}',
    ink_width: 0.672,
};

/// A sharp sign.
pub(crate) const ACCIDENTAL_SHARP: Glyph = Glyph {
    codepoint: '\u{E262}',
    ink_width: 0.996,
};

/// A double sharp sign.
pub(crate) const ACCIDENTAL_DOUBLE_SHARP: Glyph = Glyph {
    codepoint: '\u{E263}',
    ink_width: 0.988,
};

/// A double flat sign.
pub(crate) const ACCIDENTAL_DOUBLE_FLAT: Glyph = Glyph {
    codepoint: '\u{E264}',
    ink_width: 1.644,
};

/// The code point of the digit zero; the digits nine onward follow it.
const TIME_SIGNATURE_ZERO: char = '\u{E080}';

/// Advance widths of the time signature digits 0 through 9.
pub(crate) const TIME_SIGNATURE_ADVANCES: [f64; 10] = [
    1.880, 1.336, 1.784, 1.684, 1.880, 1.612, 1.736, 1.764, 1.744, 1.736,
];

/// The glyph of one decimal digit of a time signature.
pub(crate) fn time_signature_digit(digit: u8) -> char {
    char::from_u32(TIME_SIGNATURE_ZERO as u32 + u32::from(digit))
        .expect("time signature digits are contiguous")
}

/// A rest glyph and the distance from its left ink edge to its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rest {
    pub(crate) codepoint: char,
    pub(crate) ink_centre: f64,
}

/// Rests for a whole, half, quarter, 8th, 16th, 32nd, 64th and 128th note.
pub(crate) const RESTS: [Rest; 8] = [
    Rest {
        codepoint: '\u{E4E3}',
        ink_centre: 0.564,
    },
    Rest {
        codepoint: '\u{E4E4}',
        ink_centre: 0.564,
    },
    Rest {
        codepoint: '\u{E4E5}',
        ink_centre: 0.542,
    },
    Rest {
        codepoint: '\u{E4E6}',
        ink_centre: 0.494,
    },
    Rest {
        codepoint: '\u{E4E7}',
        ink_centre: 0.640,
    },
    Rest {
        codepoint: '\u{E4E8}',
        ink_centre: 0.726,
    },
    Rest {
        codepoint: '\u{E4E9}',
        ink_centre: 0.846,
    },
    Rest {
        codepoint: '\u{E4EA}',
        ink_centre: 0.970,
    },
];

/// One flag pair: up and down code points, ink widths and stem contact heights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Flag {
    pub(crate) up: char,
    pub(crate) down: char,
    pub(crate) up_ink_width: f64,
    pub(crate) down_ink_width: f64,
    pub(crate) stem_up_nw_y: f64,
    pub(crate) stem_down_sw_y: f64,
}

/// Flags for an 8th, 16th, 32nd, 64th and 128th note.
pub(crate) const FLAGS: [Flag; 5] = [
    Flag {
        up: '\u{E240}',
        down: '\u{E241}',
        up_ink_width: 1.056,
        down_ink_width: 1.224,
        stem_up_nw_y: -0.040,
        stem_down_sw_y: 0.132,
    },
    Flag {
        up: '\u{E242}',
        down: '\u{E243}',
        up_ink_width: 1.116,
        down_ink_width: 1.164,
        stem_up_nw_y: -0.088,
        stem_down_sw_y: 0.128,
    },
    Flag {
        up: '\u{E244}',
        down: '\u{E245}',
        up_ink_width: 1.044,
        down_ink_width: 1.092,
        stem_up_nw_y: 0.376,
        stem_down_sw_y: -0.448,
    },
    Flag {
        up: '\u{E246}',
        down: '\u{E247}',
        up_ink_width: 1.044,
        down_ink_width: 1.092,
        stem_up_nw_y: 1.172,
        stem_down_sw_y: -1.244,
    },
    Flag {
        up: '\u{E248}',
        down: '\u{E249}',
        up_ink_width: 1.044,
        down_ink_width: 1.092,
        stem_up_nw_y: 1.900,
        stem_down_sw_y: -2.076,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_signature_digits_are_contiguous() {
        assert_eq!(time_signature_digit(0), '\u{E080}');
        assert_eq!(time_signature_digit(4), '\u{E084}');
        assert_eq!(time_signature_digit(9), '\u{E089}');
    }

    #[test]
    fn the_table_keeps_bravura_ink_widths() {
        assert_eq!(NOTEHEAD_BLACK.glyph.ink_width, 1.180);
        assert_eq!(NOTEHEAD_WHOLE.glyph.ink_width, 1.688);
        assert_eq!(ACCIDENTAL_SHARP.ink_width, 0.996);
        assert_eq!(ACCIDENTAL_FLAT.ink_width, 0.904);
        assert_eq!(TAB_CLEF.ink_width, 1.644);
        assert_eq!(G_CLEF_8VB.ink_width, 2.684);
    }

    #[test]
    fn rests_and_flags_follow_their_value_order() {
        assert_eq!(RESTS[0].codepoint, '\u{E4E3}');
        assert_eq!(RESTS[7].codepoint, '\u{E4EA}');
        assert_eq!(RESTS[0].ink_centre, 0.564);
        assert_eq!(RESTS[7].ink_centre, 0.970);
        assert_eq!(FLAGS[0].up, '\u{E240}');
        assert_eq!(FLAGS[4].down, '\u{E249}');
        assert_eq!(FLAGS[4].stem_up_nw_y, 1.900);
        assert_eq!(FLAGS[4].stem_down_sw_y, -2.076);
    }
}
