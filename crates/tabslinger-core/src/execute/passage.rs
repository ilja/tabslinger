//! Keeping a barre or octave passage whole where a time edit puts new beats.

use crate::{Bar, Beat, BeatMarks};

/// Give `new` the barre and octave sign that the beats on both sides of it share.
pub(super) fn join_staff_signs(
    new: &mut [Beat],
    before: Option<&BeatMarks>,
    after: Option<&BeatMarks>,
) {
    let (Some(before), Some(after)) = (before, after) else {
        return;
    };
    let shared = BeatMarks {
        barre: before.barre.filter(|_| before.barre == after.barre),
        octave: before.octave.filter(|_| before.octave == after.octave),
        ..BeatMarks::default()
    };
    for beat in new {
        beat.marks.take_staff_signs(&shared);
    }
}

/// The marks of the last beat of `voice` before `bar`. An emptied bar ends no passage.
pub(super) fn marks_before(bars: &[Bar], bar: usize, voice: usize) -> Option<BeatMarks> {
    let mut earlier = bars[..bar].iter().rev();
    let beat = earlier.find_map(|bar| bar.voices.get(voice)?.beats.last())?;
    Some(beat.marks.clone())
}

/// The marks of the first beat of `voice` after `bar`.
pub(super) fn marks_after(bars: &[Bar], bar: usize, voice: usize) -> Option<BeatMarks> {
    let mut later = bars[bar + 1..].iter();
    let beat = later.find_map(|bar| bar.voices.get(voice)?.beats.first())?;
    Some(beat.marks.clone())
}
