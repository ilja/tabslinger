//! The open-string pitches of a six-string guitar.

use crate::{Fret, Note};

/// Open-string MIDI pitches, from string 1 (the highest, drawn on top) to string 6.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tuning {
    pub open_midi: [u8; 6],
}

impl Tuning {
    /// E A D G B E, listed here from the high e down.
    pub const STANDARD: Self = Self {
        open_midi: [64, 59, 55, 50, 45, 40],
    };

    /// Sounding MIDI 0..=127. None for a mute, invalid string or out-of-range sum.
    pub fn sounding_midi(self, note: Note) -> Option<u8> {
        let Fret::Number(fret) = note.fret else {
            return None;
        };
        let string = note.string.checked_sub(1)?;
        let open = *self.open_midi.get(usize::from(string))?;
        let sum = u16::from(open) + u16::from(fret);
        u8::try_from(sum).ok().filter(|&midi| midi <= 127)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{Fret, Note};

    const ZERO_TUNING: Tuning = Tuning { open_midi: [0; 6] };

    fn note(string: u8, fret: Fret) -> Note {
        Note::new(string, fret)
    }

    #[test]
    fn standard_open_strings_and_fretted_notes_sound_as_documented() {
        assert_eq!(Tuning::STANDARD.open_midi, [64, 59, 55, 50, 45, 40]);
        assert_eq!(
            Tuning::STANDARD.sounding_midi(note(1, Fret::Number(0))),
            Some(64)
        );
        assert_eq!(
            Tuning::STANDARD.sounding_midi(note(6, Fret::Number(0))),
            Some(40)
        );
        assert_eq!(
            Tuning::STANDARD.sounding_midi(note(1, Fret::Number(12))),
            Some(76)
        );
    }

    #[test]
    fn alternate_tunings_add_the_fret_to_the_open_pitch() {
        let drop_d = Tuning {
            open_midi: [62, 62, 55, 50, 45, 38],
        };
        assert_eq!(drop_d.sounding_midi(note(1, Fret::Number(3))), Some(65));
        assert_eq!(drop_d.sounding_midi(note(6, Fret::Number(0))), Some(38));
        assert_eq!(
            ZERO_TUNING.sounding_midi(note(3, Fret::Number(127))),
            Some(127)
        );
    }

    #[test]
    fn mutes_and_invalid_strings_have_no_pitch() {
        for string in [0, 7, 255] {
            assert_eq!(
                Tuning::STANDARD.sounding_midi(note(string, Fret::Number(0))),
                None,
                "string {string}"
            );
        }
        assert_eq!(Tuning::STANDARD.sounding_midi(note(1, Fret::Muted)), None);
        assert_eq!(Tuning::STANDARD.sounding_midi(note(0, Fret::Muted)), None);
    }

    #[test]
    fn out_of_range_sums_are_rejected_not_wrapped_or_clamped() {
        let high = Tuning {
            open_midi: [127, 0, 0, 0, 0, 0],
        };
        assert_eq!(high.sounding_midi(note(1, Fret::Number(0))), Some(127));
        assert_eq!(high.sounding_midi(note(1, Fret::Number(1))), None);
        assert_eq!(high.sounding_midi(note(1, Fret::Number(255))), None);
        assert_eq!(ZERO_TUNING.sounding_midi(note(1, Fret::Number(128))), None);
    }
}
