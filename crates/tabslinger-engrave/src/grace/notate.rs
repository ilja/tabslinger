//! The grace notes of a beat and their places before it.

use tabslinger_core::{Beat, NotatedNote};

use crate::beat_spacing::mask_width;
use crate::grace;
use crate::notation::PreparedBeat;
use crate::techniques::extra_room;

/// Give `prepared` the grace notes of `beat`, spelled as `notated`. See [`grace::place`]
/// for `inner`.
pub(crate) fn add_grace(
    prepared: &mut PreparedBeat,
    beat: &Beat,
    notated: Vec<NotatedNote>,
    inner: Option<f64>,
) {
    let notes = beat.marks.grace.iter().copied().zip(notated).collect();
    let mask = beat
        .content
        .notes()
        .map(|note| mask_width(note.fret))
        .fold(0.0_f64, f64::max);
    let before = prepared.left.max(mask / 2.0 + extra_room(beat).0);
    (prepared.grace, prepared.grace_left) = grace::place(notes, before, inner);
}
