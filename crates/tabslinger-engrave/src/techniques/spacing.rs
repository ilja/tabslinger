//! The room a beat's techniques need beside its column, past the fret numbers.

use tabslinger_core::{Beat, Note, SlideOut};

use crate::techniques::bends::TIER_SHIFT;
use crate::techniques::gestures::{ARPEGGIO_ROOM, SCRAPE_ROOM};
use crate::techniques::tab_signs::sign_room;

/// Room a slide line needs between two numbers.
const SLIDE_LINE: f64 = 2.3;
/// Room of the short slide before or after a number.
const SLIDE_STUB: f64 = 1.5;
/// Room for the arc and its letter between two numbers.
const LEGATO: f64 = 1.2;
const BEND: f64 = 3.6;
const WHAMMY: f64 = 3.0;
const STRUM: f64 = 1.2;

/// The room left and right of the fret numbers of `beat`.
pub(crate) fn extra_room(beat: &Beat) -> (f64, f64) {
    // Lines start past the widest signs of the beat, so the two add up over its notes.
    let (mut left, mut signs, mut lines) = (0.0_f64, 0.0_f64, 0.0_f64);
    for note in beat.content.notes() {
        let (signs_before, signs_after) = sign_room(note);
        let (lead_in, lead_out) = line_room(note);
        left = left.max(signs_before + lead_in);
        signs = signs.max(signs_after);
        lines = lines.max(lead_out);
    }
    let mut right = signs + lines;
    // Each further curve of a chord peaks beside the one before.
    let mut curves: Vec<_> = beat
        .content
        .notes()
        .filter_map(|note| note.marks.bend)
        .collect();
    curves.dedup();
    right += TIER_SHIFT * curves.len().saturating_sub(1) as f64;
    if beat.marks.strum.is_some() {
        left += STRUM;
    }
    if beat.marks.arpeggio.is_some() {
        left += ARPEGGIO_ROOM;
    }
    if beat
        .content
        .notes()
        .any(|note| note.marks.pick_scrape.is_some())
    {
        right = right.max(SCRAPE_ROOM);
    }
    if beat.marks.whammy.is_some() {
        right = right.max(WHAMMY);
    }
    (left, right)
}

/// The room of the lines that lead into and away from a number.
fn line_room(note: Note) -> (f64, f64) {
    let marks = note.marks;
    let lead_in = marks.slide_in.map_or(0.0, |_| SLIDE_STUB);
    let slide = match marks.slide_out {
        Some(SlideOut::Shift | SlideOut::Legato) => SLIDE_LINE,
        Some(SlideOut::Down | SlideOut::Up) => SLIDE_STUB,
        None => 0.0,
    };
    let legato = if marks.legato { LEGATO } else { 0.0 };
    let bend = marks.bend.map_or(0.0, |_| BEND);
    (lead_in, slide.max(legato).max(bend))
}
