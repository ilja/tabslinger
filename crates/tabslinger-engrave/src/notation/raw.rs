//! One voice's beat before its column is laid out: the value and the spelled heads.

use tabslinger_core::{Beat, BeatContent, NotatedNote};

use crate::bravura;
use crate::note_layout::RawHead;

use super::graphics_index;

pub(super) struct RawBeat {
    pub(super) graphics: usize,
    pub(super) dots: u8,
    /// None for a rest.
    pub(super) heads: Option<Vec<RawHead>>,
}

impl RawBeat {
    pub(super) fn steps(&self) -> Vec<i16> {
        let heads = self.heads.iter().flatten();
        heads.map(|head| head.step).collect()
    }
}

pub(super) fn raw_beat(beat: &Beat, notated: &[NotatedNote]) -> RawBeat {
    let graphics = graphics_index(beat.duration.base);
    let heads = match &beat.content {
        BeatContent::Rest => None,
        BeatContent::Notes { .. } => Some(
            notated
                .iter()
                .map(|note| {
                    let harmonic = beat
                        .content
                        .notes()
                        .any(|own| own.string == note.string && own.marks.harmonic.is_some());
                    raw_head(*note, graphics, harmonic)
                })
                .collect(),
        ),
    };
    RawBeat {
        graphics,
        dots: beat.duration.dots,
        heads,
    }
}

fn raw_head(note: NotatedNote, graphics: usize, harmonic: bool) -> RawHead {
    match note.pitch {
        None => RawHead {
            string: note.string,
            step: 8,
            glyph: bravura::NOTEHEAD_X_BLACK,
            printed: None,
            alteration: None,
        },
        Some(pitch) => {
            let glyph = match (graphics, harmonic) {
                (0, false) => bravura::NOTEHEAD_WHOLE,
                (1, false) => bravura::NOTEHEAD_HALF,
                (_, false) => bravura::NOTEHEAD_BLACK,
                (0, true) => bravura::NOTEHEAD_DIAMOND_WHOLE,
                (1, true) => bravura::NOTEHEAD_DIAMOND_HALF,
                (_, true) => bravura::NOTEHEAD_DIAMOND_BLACK,
            };
            RawHead {
                string: note.string,
                step: pitch.staff_step(),
                glyph,
                printed: note.accidental,
                alteration: Some(pitch.alteration),
            }
        }
    }
}
