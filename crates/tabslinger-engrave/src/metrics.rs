//! Where the staves and the bar number line sit in a system, in staff spaces.

use crate::bravura;

/// Vertical distance between two strings.
pub(crate) const TAB_STEP: f64 = 1.375;
/// Number of strings on the instrument.
pub(crate) const STRING_COUNT: u8 = 6;
/// Top line of the notation staff.
pub(crate) const T: f64 = 5.75;
/// Bottom line of the notation staff.
pub(crate) const STAFF_BOTTOM: f64 = T + 4.0;
/// Middle staff line: baseline of non-whole rests and minimum stem reach.
pub(crate) const M: f64 = T + 2.0;
/// Top string line.
pub(crate) const TOP: f64 = T + 11.5;
/// Bottom string line.
pub(crate) const BOTTOM: f64 = TOP + 5.0 * TAB_STEP;
/// Height of a system without the gap below it.
pub(crate) const BODY: f64 = 25.75;
/// Thickness of a string line.
pub(crate) const STRING_THICKNESS: f64 = 0.125;
/// Thickness of a barline.
pub(crate) const BAR_THICKNESS: f64 = bravura::THIN_BARLINE_THICKNESS;
/// Offset of a bar number from the bar's left edge.
pub(crate) const BAR_OFFSET: f64 = 0.375;
/// Baseline height of a bar number.
pub(crate) const BAR_NUMBER_Y: f64 = T - 4.25;
/// Size of a bar number.
pub(crate) const NUMBER_SIZE: f64 = 1.4375;
/// Height of the paper mask behind a fret token.
pub(crate) const MASK_HEIGHT: f64 = 1.5;
/// Size of the fret digits.
pub(crate) const FRET_SIZE: f64 = 1.5625;
/// Baseline offset below a string line for fret text.
pub(crate) const BASELINE_DELTA: f64 = 0.55;

/// The y of a string line, string 1 on top.
pub(crate) fn string_y(string: u8) -> f64 {
    TOP + (f64::from(string) - 1.0) * TAB_STEP
}
