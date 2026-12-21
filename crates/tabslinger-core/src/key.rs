//! Song key signatures, labels, and accidental spelling.

mod text;

pub use text::ParseKeyError;

use crate::pitch::{Accidental, Letter, WrittenPitch};

/// Relative major and minor share a signature.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Major,
    Minor,
}

/// Signed circle-of-fifths position: flats negative, sharps positive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Key {
    fifths: i8,
    mode: Mode,
}

impl Key {
    pub const C_MAJOR: Self = Self {
        fifths: 0,
        mode: Mode::Major,
    };

    /// One sharp, relative minor of G major.
    pub const E_MINOR: Self = Self {
        fifths: 1,
        mode: Mode::Minor,
    };

    /// Reject signatures outside seven flats through seven sharps.
    pub fn new(fifths: i8, mode: Mode) -> Option<Self> {
        (-7..=7).contains(&fifths).then_some(Self { fifths, mode })
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn mode(self) -> Mode {
        self.mode
    }

    /// Display name, e.g. "E minor" or "D♭ major".
    pub fn label(self) -> String {
        const MAJOR_TONICS: [&str; 15] = [
            "C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯",
        ];
        const MINOR_TONICS: [&str; 15] = [
            "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯", "G♯", "D♯", "A♯",
        ];
        let index =
            usize::try_from(i16::from(self.fifths) + 7).expect("key fifths stay within -7..=7");
        let (tonic, mode) = match self.mode {
            Mode::Major => (MAJOR_TONICS[index], "major"),
            Mode::Minor => (MINOR_TONICS[index], "minor"),
        };
        format!("{tonic} {mode}")
    }

    /// The signature's alteration for this letter in any octave.
    pub fn alteration(self, letter: Letter) -> Accidental {
        use Accidental::{Flat, Natural, Sharp};
        const SHARP_ORDER: [Letter; 7] = [
            Letter::F,
            Letter::C,
            Letter::G,
            Letter::D,
            Letter::A,
            Letter::E,
            Letter::B,
        ];
        const FLAT_ORDER: [Letter; 7] = [
            Letter::B,
            Letter::E,
            Letter::A,
            Letter::D,
            Letter::G,
            Letter::C,
            Letter::F,
        ];
        let (order, alteration) = if self.fifths > 0 {
            (SHARP_ORDER, Sharp)
        } else if self.fifths < 0 {
            (FLAT_ORDER, Flat)
        } else {
            return Natural;
        };
        let count = usize::from(self.fifths.unsigned_abs());
        if order.iter().take(count).any(|&affected| affected == letter) {
            alteration
        } else {
            Natural
        }
    }

    /// Spell a sounding MIDI pitch one octave higher for guitar notation.
    pub fn spell(self, midi: u8) -> WrittenPitch {
        use Letter::{A, B, C, D, E, F, G};
        const LETTERS: [Letter; 7] = [C, G, D, A, E, B, F];
        const OFFSETS: [i16; 7] = [14, 15, 16, 17, 18, 19, 13];
        let midi = i16::from(midi);
        let fifths = i16::from(self.fifths);
        let pc = midi % 12;
        let lo = 11 + fifths;
        let t = lo + (7 * pc + 2 - lo).rem_euclid(12);
        let index =
            usize::try_from((t - 14).rem_euclid(7)).expect("circle-of-fifths index stays 0..=6");
        let letter = LETTERS[index];
        let alteration_semitones = (t - OFFSETS[index]) / 7;
        let alteration = Accidental::from_semitones(alteration_semitones)
            .expect("circle-of-fifths spelling stays within double accidentals");
        let octave = i8::try_from(
            (midi + 12 - letter.natural_semitone() - alteration_semitones).div_euclid(12) - 1,
        )
        .expect("written octave fits i8");
        WrittenPitch {
            letter,
            octave,
            alteration,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use Accidental::{DoubleFlat, DoubleSharp, Flat, Natural, Sharp};
    use Letter::{A, B, C, D, E, F, G};
    use Mode::{Major, Minor};

    const LETTERS: [Letter; 7] = [C, D, E, F, G, A, B];

    fn natural_semitone(letter: Letter) -> i16 {
        match letter {
            C => 0,
            D => 2,
            E => 4,
            F => 5,
            G => 7,
            A => 9,
            B => 11,
        }
    }

    fn alteration_semitones(alteration: Accidental) -> i16 {
        i16::from(alteration as i8)
    }

    #[test]
    fn c_major_is_empty_and_labels_as_expected() {
        let key = Key::C_MAJOR;
        assert_eq!(key.fifths(), 0);
        assert_eq!(key.mode(), Major);
        assert_eq!(key.label(), "C major");
        for letter in LETTERS {
            assert_eq!(key.alteration(letter), Natural);
        }
    }

    #[test]
    fn e_minor_is_one_sharp_and_labels_as_expected() {
        let key = Key::E_MINOR;
        assert_eq!(key.fifths(), 1);
        assert_eq!(key.mode(), Minor);
        assert_eq!(key.label(), "E minor");
        assert_eq!(key.alteration(F), Sharp);
        for letter in [C, D, E, G, A, B] {
            assert_eq!(key.alteration(letter), Natural, "{letter:?}");
        }
    }

    #[test]
    fn accepts_seven_flats_through_seven_sharps_only() {
        for fifths in -7..=7 {
            for mode in [Major, Minor] {
                let key = Key::new(fifths, mode).expect("valid signature");
                assert_eq!(key.fifths(), fifths);
                assert_eq!(key.mode(), mode);
            }
        }
        assert_eq!(Key::new(-8, Major), None);
        assert_eq!(Key::new(8, Minor), None);
        assert_eq!(Key::new(i8::MIN, Major), None);
        assert_eq!(Key::new(i8::MAX, Minor), None);
    }

    #[test]
    fn labels_cover_major_and_minor_circle_of_fifths() {
        let major = [
            "C♭ major",
            "G♭ major",
            "D♭ major",
            "A♭ major",
            "E♭ major",
            "B♭ major",
            "F major",
            "C major",
            "G major",
            "D major",
            "A major",
            "E major",
            "B major",
            "F♯ major",
            "C♯ major",
        ];
        let minor = [
            "A♭ minor",
            "E♭ minor",
            "B♭ minor",
            "F minor",
            "C minor",
            "G minor",
            "D minor",
            "A minor",
            "E minor",
            "B minor",
            "F♯ minor",
            "C♯ minor",
            "G♯ minor",
            "D♯ minor",
            "A♯ minor",
        ];
        for (index, fifths) in (-7..=7).enumerate() {
            assert_eq!(Key::new(fifths, Major).unwrap().label(), major[index]);
            assert_eq!(Key::new(fifths, Minor).unwrap().label(), minor[index]);
        }
    }

    #[test]
    fn alterations_follow_sharp_and_flat_signature_order() {
        let sharp_order = [F, C, G, D, A, E, B];
        let flat_order = [B, E, A, D, G, C, F];
        for fifths in 1..=7 {
            let count = usize::try_from(fifths).unwrap();
            for mode in [Major, Minor] {
                let key = Key::new(fifths, mode).unwrap();
                for (index, letter) in sharp_order.into_iter().enumerate() {
                    let expected = if index < count { Sharp } else { Natural };
                    assert_eq!(key.alteration(letter), expected, "{fifths} {letter:?}");
                }
            }
        }
        for fifths in -7..=-1 {
            let count = usize::try_from(-fifths).unwrap();
            for mode in [Major, Minor] {
                let key = Key::new(fifths, mode).unwrap();
                for (index, letter) in flat_order.into_iter().enumerate() {
                    let expected = if index < count { Flat } else { Natural };
                    assert_eq!(key.alteration(letter), expected, "{fifths} {letter:?}");
                }
            }
        }
        for mode in [Major, Minor] {
            let key = Key::new(0, mode).unwrap();
            for letter in LETTERS {
                assert_eq!(key.alteration(letter), Natural);
            }
        }
    }

    #[test]
    fn e_minor_spells_the_chromatic_scale_as_expected() {
        let expected = [
            (C, Natural),
            (C, Sharp),
            (D, Natural),
            (D, Sharp),
            (E, Natural),
            (F, Natural),
            (F, Sharp),
            (G, Natural),
            (G, Sharp),
            (A, Natural),
            (B, Flat),
            (B, Natural),
        ];
        for (pc, (letter, alteration)) in expected.into_iter().enumerate() {
            let midi = 60 + u8::try_from(pc).unwrap();
            let pitch = Key::E_MINOR.spell(midi);
            assert_eq!(
                pitch,
                WrittenPitch {
                    letter,
                    octave: 5,
                    alteration
                },
                "pc {pc}"
            );
        }
    }

    #[test]
    fn extreme_signatures_spell_doubles_and_enharmonic_neighbours() {
        let sharps = Key::new(7, Major).unwrap();
        let flats = Key::new(-7, Minor).unwrap();
        let sharp_b = sharps.spell(48);
        assert_eq!(
            sharp_b,
            WrittenPitch {
                letter: B,
                octave: 3,
                alteration: Sharp
            }
        );
        assert_eq!(sharp_b.staff_step(), 11);
        let flat_c = flats.spell(59);
        assert_eq!(
            flat_c,
            WrittenPitch {
                letter: C,
                octave: 5,
                alteration: Flat
            }
        );
        assert_eq!(flat_c.staff_step(), 3);
        assert_eq!(
            sharps.spell(62),
            WrittenPitch {
                letter: C,
                octave: 5,
                alteration: DoubleSharp
            }
        );
        assert_eq!(
            flats.spell(62),
            WrittenPitch {
                letter: E,
                octave: 5,
                alteration: DoubleFlat
            }
        );
    }

    #[test]
    fn every_signature_spells_back_its_own_degrees() {
        for fifths in -7..=7 {
            for mode in [Major, Minor] {
                let key = Key::new(fifths, mode).unwrap();
                for letter in LETTERS {
                    let alteration = key.alteration(letter);
                    for octave in 0..=9 {
                        let sounding = 12 * i16::from(octave)
                            + natural_semitone(letter)
                            + alteration_semitones(alteration);
                        let Ok(midi) = u8::try_from(sounding) else {
                            continue;
                        };
                        if midi > 127 {
                            continue;
                        }
                        assert_eq!(
                            key.spell(midi),
                            WrittenPitch {
                                letter,
                                octave,
                                alteration
                            },
                            "fifths {fifths} mode {mode:?} {letter:?}{octave} midi {midi}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn all_midi_pitches_round_trip_through_every_signature() {
        for fifths in -7..=7 {
            for mode in [Major, Minor] {
                let key = Key::new(fifths, mode).unwrap();
                for midi in 0..=127 {
                    let pitch = key.spell(midi);
                    let sounding = 12 * i16::from(pitch.octave)
                        + natural_semitone(pitch.letter)
                        + alteration_semitones(pitch.alteration);
                    assert_eq!(
                        sounding,
                        i16::from(midi),
                        "fifths {fifths} mode {mode:?} midi {midi} spelled {pitch:?}"
                    );
                    assert!((-2..=2).contains(&alteration_semitones(pitch.alteration)));
                }
            }
        }
    }

    #[test]
    fn mode_changes_label_and_signature_name_not_spelling() {
        for fifths in -7..=7 {
            let major = Key::new(fifths, Major).unwrap();
            let minor = Key::new(fifths, Minor).unwrap();
            assert_ne!(major.label(), minor.label());
            for letter in LETTERS {
                assert_eq!(major.alteration(letter), minor.alteration(letter));
            }
            for midi in 0..=127 {
                assert_eq!(major.spell(midi), minor.spell(midi));
            }
        }
    }
}
