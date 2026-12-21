//! The ink boxes of the Bravura glyphs the engraver draws, from the same metadata as
//! `bravura`: `[left, top, right, bottom]` from the pen position, in staff spaces at the
//! normal size, y down.

pub(crate) const GLYPH_BOXES: [(char, [f64; 4]); 56] = [
    ('\u{E052}', [0.0, -4.392, 2.684, 3.512]),    // gClef8vb
    ('\u{E06D}', [-0.012, -3.056, 1.632, 2.992]), // 6stringTabClef
    ('\u{E080}', [0.08, -1.004, 1.8, 1.0]),       // timeSig0
    ('\u{E081}', [0.08, -1.004, 1.256, 1.0]),     // timeSig1
    ('\u{E082}', [0.08, -1.016, 1.704, 1.028]),   // timeSig2
    ('\u{E083}', [0.08, -0.996, 1.604, 1.004]),   // timeSig3
    ('\u{E084}', [0.08, -1.004, 1.8, 1.0]),       // timeSig4
    ('\u{E085}', [0.08, -0.984, 1.532, 1.004]),   // timeSig5
    ('\u{E086}', [0.08, -1.004, 1.656, 0.996]),   // timeSig6
    ('\u{E087}', [0.08, -0.996, 1.684, 1.0]),     // timeSig7
    ('\u{E088}', [0.08, -1.036, 1.664, 1.036]),   // timeSig8
    ('\u{E089}', [0.08, -1.004, 1.656, 0.996]),   // timeSig9
    ('\u{E0A2}', [0.0, -0.5, 1.688, 0.5]),        // noteheadWhole
    ('\u{E0A3}', [0.0, -0.5, 1.18, 0.5]),         // noteheadHalf
    ('\u{E0A4}', [0.0, -0.5, 1.18, 0.5]),         // noteheadBlack
    ('\u{E0A9}', [0.0, -0.5, 1.16, 0.5]),         // noteheadXBlack
    ('\u{E0D8}', [0.001, -0.564, 1.666, 0.564]),  // noteheadDiamondWhole
    ('\u{E0D9}', [0.0, -0.564, 0.98, 0.564]),     // noteheadDiamondHalf
    ('\u{E0DB}', [0.0, -0.564, 0.98, 0.564]),     // noteheadDiamondBlack
    ('\u{E1E7}', [0.0, -0.2, 0.4, 0.2]),          // augmentationDot
    ('\u{E240}', [0.0, -0.036, 1.056, 3.24]),     // flag8thUp
    ('\u{E241}', [0.0, -3.232, 1.224, 0.056]),    // flag8thDown
    ('\u{E242}', [0.0, -0.008, 1.116, 3.252]),    // flag16thUp
    ('\u{E243}', [0.0, -3.248, 1.164, 0.036]),    // flag16thDown
    ('\u{E244}', [0.0, -0.596, 1.044, 3.248]),    // flag32ndUp
    ('\u{E245}', [0.0, -3.248, 1.092, 0.688]),    // flag32ndDown
    ('\u{E246}', [0.0, -1.388, 1.044, 3.248]),    // flag64thUp
    ('\u{E247}', [0.0, -3.248, 1.092, 1.504]),    // flag64thDown
    ('\u{E248}', [0.0, -2.132, 1.044, 3.248]),    // flag128thUp
    ('\u{E249}', [0.0, -3.248, 1.092, 2.32]),     // flag128thDown
    ('\u{E260}', [0.0, -1.756, 0.904, 0.7]),      // accidentalFlat
    ('\u{E261}', [0.0, -1.364, 0.672, 1.34]),     // accidentalNatural
    ('\u{E262}', [0.0, -1.4, 0.996, 1.392]),      // accidentalSharp
    ('\u{E263}', [0.0, -0.508, 0.988, 0.5]),      // accidentalDoubleSharp
    ('\u{E264}', [0.0, -1.748, 1.644, 0.7]),      // accidentalDoubleFlat
    ('\u{E4E3}', [0.0, -0.036, 1.128, 0.54]),     // restWhole
    ('\u{E4E4}', [0.0, -0.568, 1.128, 0.008]),    // restHalf
    ('\u{E4E5}', [0.004, -1.492, 1.08, 1.5]),     // restQuarter
    ('\u{E4E6}', [0.0, -0.696, 0.988, 1.004]),    // rest8th
    ('\u{E4E7}', [0.0, -0.716, 1.28, 2.0]),       // rest16th
    ('\u{E4E8}', [0.0, -1.704, 1.452, 2.0]),      // rest32nd
    ('\u{E4E9}', [0.0, -1.72, 1.692, 3.012]),     // rest64th
    ('\u{E4EA}', [0.0, -2.756, 1.94, 3.0]),       // rest128th
    ('\u{E520}', [-0.356, -1.096, 1.464, 0.568]), // dynamicPiano
    ('\u{E522}', [-0.564, -1.776, 1.456, 0.608]), // dynamicForte
    ('\u{E52A}', [-0.368, -1.096, 4.292, 0.568]), // dynamicPPP
    ('\u{E52B}', [-0.328, -1.096, 2.912, 0.568]), // dynamicPP
    ('\u{E52C}', [-0.08, -1.096, 3.3, 0.568]),    // dynamicMP
    ('\u{E52D}', [-0.08, -1.724, 3.272, 0.66]),   // dynamicMF
    ('\u{E52F}', [-0.54, -1.776, 2.44, 0.608]),   // dynamicFF
    ('\u{E530}', [-0.62, -1.776, 3.32, 0.608]),   // dynamicFFF
    ('\u{E566}', [0.0, -1.56, 2.084, 0.04]),      // ornamentTrill
    ('\u{EAA4}', [-0.144, -0.836, 1.08, -0.392]), // wiggleTrill
    ('\u{EAB2}', [-0.056, -0.476, 0.668, 0.0]),   // guitarVibratoStroke
    ('\u{EAB3}', [-0.096, -0.896, 0.908, 0.0]),   // guitarWideVibratoStroke
    ('\u{ECA5}', [0.0, -2.752, 1.328, 0.564]),    // metNoteQuarterUp
];
