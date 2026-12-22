//! Written pitches and the notation of a voice.

use std::collections::BTreeMap;

use crate::{Bar, Fraction, Fret, Key, Note, Ottava, Tuning, Voice};

/// In ascending diatonic order, C = 0.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Letter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

/// Absolute alteration of a natural letter, in semitones.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i8)]
pub enum Accidental {
    DoubleFlat = -2,
    Flat = -1,
    Natural = 0,
    Sharp = 1,
    DoubleSharp = 2,
}

impl Accidental {
    pub(crate) fn from_semitones(semitones: i16) -> Option<Self> {
        match semitones {
            -2 => Some(Self::DoubleFlat),
            -1 => Some(Self::Flat),
            0 => Some(Self::Natural),
            1 => Some(Self::Sharp),
            2 => Some(Self::DoubleSharp),
            _ => None,
        }
    }
}

impl Letter {
    pub(crate) fn natural_semitone(self) -> i16 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 1,
            Self::E => 2,
            Self::F => 3,
            Self::G => 4,
            Self::A => 5,
            Self::B => 6,
        }
    }
}

/// Written scientific pitch; C4 is middle C.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WrittenPitch {
    pub letter: Letter,
    pub octave: i8,
    pub alteration: Accidental,
}

impl WrittenPitch {
    /// Diatonic steps down from written F5. B4 = 4, E4 = 8, A5 = -2.
    pub fn staff_step(self) -> i16 {
        38 - (7 * i16::from(self.octave) + i16::from(self.letter.index()))
    }
}

/// One tab string's notation. A mute has neither pitch nor accidental.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NotatedNote {
    pub string: u8,
    pub pitch: Option<WrittenPitch>,
    /// Printed sign only. Some(Natural) cancels a previous alteration.
    pub accidental: Option<Accidental>,
}

/// One entry per beat, in time order; rests are empty. Notes retain notes() order.
/// Starts with the key signature on every call.
///
/// # Panics
///
/// Panics if a numbered note has a string outside `1..=6` or a sounding pitch outside
/// MIDI `0..=127`.
pub fn notate_voice(voice: &Voice, tuning: Tuning, key: Key) -> Vec<Vec<NotatedNote>> {
    let mut positions = BTreeMap::new();
    voice
        .beats
        .iter()
        .map(|beat| notate_chord(beat.content.notes(), tuning, (key, 0), &mut positions))
        .collect()
}

/// The spelling of one beat: its grace notes, then its own notes in notes() order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BeatNotation {
    pub grace: Vec<NotatedNote>,
    pub notes: Vec<NotatedNote>,
}

/// Spell the voices of one bar together, in time order, so that an accidental holds for every
/// voice on the staff, at the height it is written at: under an octave sign that is not the
/// sounding one. Beats that start together are one chord. One entry per voice and beat.
///
/// # Panics
///
/// As `notate_voice`.
pub fn notate_voices(bar: &Bar, tuning: Tuning, key: Key) -> Vec<Vec<BeatNotation>> {
    let voices = bar.voices.as_slice();
    let mut beats: Vec<(Fraction, usize, usize)> = Vec::new();
    for (voice, data) in voices.iter().enumerate() {
        let starts = data.starts().into_iter().enumerate();
        beats.extend(starts.map(|(beat, start)| (start, voice, beat)));
    }
    beats.sort_unstable();
    let mut notated: Vec<Vec<BeatNotation>> = voices
        .iter()
        .map(|voice| vec![BeatNotation::default(); voice.beats.len()])
        .collect();
    let mut positions = BTreeMap::new();
    for together in beats.chunk_by(|a, b| a.0 == b.0) {
        let octaves = bar
            .octave_at(together[0].0)
            .map_or(0, Ottava::written_octaves);
        for &(_, voice, beat) in together {
            notated[voice][beat].grace = voices[voice].beats[beat]
                .marks
                .grace
                .iter()
                .flat_map(|grace| {
                    let note = Note::new(grace.string.get(), grace.fret);
                    notate_chord(
                        std::iter::once(note),
                        tuning,
                        (key, octaves),
                        &mut positions,
                    )
                })
                .collect();
        }
        let chord = together
            .iter()
            .flat_map(|&(_, voice, beat)| voices[voice].beats[beat].content.notes());
        let mut spelled = notate_chord(chord, tuning, (key, octaves), &mut positions).into_iter();
        for &(_, voice, beat) in together {
            let count = voices[voice].beats[beat].content.notes().count();
            notated[voice][beat].notes = spelled.by_ref().take(count).collect();
        }
    }
    notated
}

#[derive(Default)]
struct PositionState {
    active: Option<Accidental>,
    ambiguous: bool,
}

fn notate_chord(
    chord: impl Iterator<Item = Note>,
    tuning: Tuning,
    (key, octaves): (Key, i8),
    positions: &mut BTreeMap<i16, PositionState>,
) -> Vec<NotatedNote> {
    let mut notes = Vec::new();
    let mut groups: BTreeMap<i16, Vec<usize>> = BTreeMap::new();
    for note in chord {
        match note.fret {
            Fret::Muted => notes.push(NotatedNote {
                string: note.string,
                pitch: None,
                accidental: None,
            }),
            Fret::Number(_) => {
                let midi = tuning
                    .sounding_midi(note)
                    .expect("numbered note has a valid string and sounding pitch");
                let mut pitch = key.spell(midi);
                pitch.octave += octaves;
                let index = notes.len();
                groups.entry(pitch.staff_step()).or_default().push(index);
                notes.push(NotatedNote {
                    string: note.string,
                    pitch: Some(pitch),
                    accidental: None,
                });
            }
        }
    }
    for (step, indices) in groups {
        let alterations: Vec<Accidental> = indices
            .iter()
            .map(|&index| {
                notes[index]
                    .pitch
                    .expect("group holds pitched notes")
                    .alteration
            })
            .collect();
        let mut distinct = Vec::new();
        for &alteration in &alterations {
            if !distinct.contains(&alteration) {
                distinct.push(alteration);
            }
        }
        let state = positions.entry(step).or_default();
        if distinct.len() > 1 {
            let mut printed = Vec::new();
            for (&index, &alteration) in indices.iter().zip(&alterations) {
                if !printed.contains(&alteration) {
                    notes[index].accidental = Some(alteration);
                    printed.push(alteration);
                }
            }
            state.active = alterations.last().copied();
            state.ambiguous = true;
        } else {
            let letter = notes[indices[0]]
                .pitch
                .expect("group holds pitched notes")
                .letter;
            let alteration = distinct[0];
            let active = state.active.unwrap_or_else(|| key.alteration(letter));
            if state.ambiguous || active != alteration {
                notes[indices[0]].accidental = Some(alteration);
            }
            state.active = Some(alteration);
            state.ambiguous = false;
        }
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{Beat, BeatContent, Duration, Fret, Key, Note, Tuning, Voice, sample_song};

    use Accidental::{Flat, Natural, Sharp};
    use Letter::{C, D, F};

    const OPEN_ZERO: Tuning = Tuning { open_midi: [0; 6] };

    fn numbered(string: u8, midi: u8) -> Note {
        Note::new(string, Fret::Number(midi))
    }

    fn beat(notes: &[Note]) -> Beat {
        let mut iter = notes.iter().copied();
        let first = iter.next().expect("a test beat needs a note");
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first,
                others: iter.collect(),
            },
            marks: Default::default(),
        }
    }

    fn single_beat(midi: u8) -> Beat {
        beat(&[numbered(1, midi)])
    }

    fn rest_beat() -> Beat {
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Rest,
            marks: Default::default(),
        }
    }

    fn voice(beats: Vec<Beat>) -> Voice {
        Voice { beats }
    }

    fn accidental_glyph(alteration: Accidental) -> &'static str {
        match alteration {
            Accidental::DoubleFlat => "𝄫",
            Flat => "♭",
            Natural => "♮",
            Sharp => "♯",
            Accidental::DoubleSharp => "𝄪",
        }
    }

    fn pitch_name(pitch: WrittenPitch) -> String {
        let letter = match pitch.letter {
            Letter::C => "C",
            D => "D",
            Letter::E => "E",
            F => "F",
            Letter::G => "G",
            Letter::A => "A",
            Letter::B => "B",
        };
        let sign = match pitch.alteration {
            Natural => "",
            alteration => accidental_glyph(alteration),
        };
        format!("{letter}{sign}{}", pitch.octave)
    }

    #[test]
    fn sample_song_matches_the_notation_oracle() {
        let song = sample_song();
        let track = &song.tracks[0];
        let expected = [
            (
                "F♯4 A4 C5 F5 G4 B4 D♯5 F♯5",
                "7 5 3 0 6 4 2 0",
                "4:♮ 7:♯ 8:♯",
            ),
            ("[E4 B4 E5 G5] D5 E5 G5", "[8 4 1 -1] 2 1 -1", "-"),
            ("B4 G5 A5 G5 E5 F♯5 E5", "4 -1 -2 -1 1 0 1", "-"),
            ("B4 D♯5 E5 G5", "4 2 1 -1", "2:♯"),
            ("E4 E4 G4 X A4 E4 B4 A4", "8 8 6 X 5 8 4 5", "-"),
            ("E5 A5 G5", "1 -2 -1", "-"),
            ("E4 B4 E5 G5 B5 G5 E5 B4", "8 4 1 -1 -3 -1 1 4", "-"),
            ("[E4 B4 E5]", "[8 4 1]", "-"),
        ];
        let mut sign_addresses = Vec::new();
        for (bar_index, bar) in track.bars.iter().enumerate() {
            let beats = notate_voice(&bar.voices[0], track.tuning, song.bars[bar_index].key);
            let mut pitches = Vec::new();
            let mut steps = Vec::new();
            let mut signs = Vec::new();
            for (beat_index, notes) in beats.iter().enumerate() {
                let mut beat_pitches = Vec::new();
                let mut beat_steps = Vec::new();
                let chord = notes.len() > 1;
                for note in notes {
                    match note.pitch {
                        Some(pitch) => {
                            beat_pitches.push(pitch_name(pitch));
                            beat_steps.push(pitch.staff_step().to_string());
                        }
                        None => {
                            beat_pitches.push("X".to_string());
                            beat_steps.push("X".to_string());
                        }
                    }
                    if let Some(alteration) = note.accidental {
                        signs.push(format!(
                            "{}:{}",
                            beat_index + 1,
                            accidental_glyph(alteration)
                        ));
                        sign_addresses.push((bar_index, beat_index, note.string));
                    }
                }
                let wrap = |items: Vec<String>| {
                    if chord {
                        format!("[{}]", items.join(" "))
                    } else {
                        items.join(" ")
                    }
                };
                pitches.push(wrap(beat_pitches));
                steps.push(wrap(beat_steps));
            }
            let signs = if signs.is_empty() {
                "-".to_string()
            } else {
                signs.join(" ")
            };
            let (expected_pitches, expected_steps, expected_signs) = expected[bar_index];
            assert_eq!(
                pitches.join(" "),
                expected_pitches,
                "bar {} pitches",
                bar_index + 1
            );
            assert_eq!(
                steps.join(" "),
                expected_steps,
                "bar {} steps",
                bar_index + 1
            );
            assert_eq!(signs, expected_signs, "bar {} signs", bar_index + 1);
        }
        assert_eq!(
            sign_addresses,
            vec![(0, 3, 3), (0, 6, 3), (0, 7, 2), (3, 1, 3)]
        );
        let bar1_midi: Vec<u8> = track.bars[0].voices[0]
            .beats
            .iter()
            .map(|beat| {
                let note = beat.content.notes().next().expect("bar 1 has notes");
                track
                    .tuning
                    .sounding_midi(note)
                    .expect("valid numbered note")
            })
            .collect();
        assert_eq!(bar1_midi, vec![54, 57, 60, 65, 55, 59, 63, 66]);
    }

    #[test]
    fn staff_steps_count_down_from_f5() {
        let pitch = |letter, octave, alteration| WrittenPitch {
            letter,
            octave,
            alteration,
        };
        assert_eq!(pitch(F, 5, Natural).staff_step(), 0);
        assert_eq!(pitch(Letter::B, 4, Natural).staff_step(), 4);
        assert_eq!(pitch(Letter::E, 4, Natural).staff_step(), 8);
        assert_eq!(pitch(Letter::A, 5, Natural).staff_step(), -2);
        assert_eq!(pitch(D, 5, Sharp).staff_step(), 2);
        assert_eq!(pitch(C, 4, Natural).staff_step(), 10);
    }

    #[test]
    fn active_alterations_repeat_cancel_restore_and_separate_octaves() {
        // Sounding 53 = F♮4, 54 = F♯4, 66 = F♯5 in E minor.
        let notes = voice(vec![
            single_beat(53),
            single_beat(66),
            single_beat(54),
            single_beat(54),
            single_beat(53),
            single_beat(53),
            single_beat(54),
            single_beat(54),
        ]);
        let result = notate_voice(&notes, OPEN_ZERO, Key::E_MINOR);
        let signs: Vec<Option<Accidental>> = result.iter().map(|beat| beat[0].accidental).collect();
        assert_eq!(
            signs,
            vec![
                Some(Natural),
                None,
                Some(Sharp),
                None,
                Some(Natural),
                None,
                Some(Sharp),
                None,
            ]
        );
        assert_eq!(
            result[0][0].pitch,
            Some(WrittenPitch {
                letter: F,
                octave: 4,
                alteration: Natural
            })
        );
        assert_eq!(
            result[1][0].pitch,
            Some(WrittenPitch {
                letter: F,
                octave: 5,
                alteration: Sharp
            })
        );
    }

    #[test]
    fn each_call_starts_from_the_key_signature() {
        let notes = voice(vec![single_beat(53), single_beat(54)]);
        let first = notate_voice(&notes, OPEN_ZERO, Key::E_MINOR);
        let second = notate_voice(&notes, OPEN_ZERO, Key::E_MINOR);
        assert_eq!(first, second);
        let signs: Vec<Option<Accidental>> = first.iter().map(|beat| beat[0].accidental).collect();
        assert_eq!(signs, vec![Some(Natural), Some(Sharp)]);
    }

    #[test]
    fn equal_unisons_in_a_chord_print_once() {
        // Sounding 51 = D♯4; E minor has D natural.
        let chord = beat(&[numbered(1, 51), numbered(2, 51)]);
        let result = notate_voice(
            &voice(vec![chord, single_beat(51)]),
            OPEN_ZERO,
            Key::E_MINOR,
        );
        let expected_pitch = WrittenPitch {
            letter: D,
            octave: 4,
            alteration: Sharp,
        };
        assert_eq!(
            result[0],
            vec![
                NotatedNote {
                    string: 1,
                    pitch: Some(expected_pitch),
                    accidental: Some(Sharp),
                },
                NotatedNote {
                    string: 2,
                    pitch: Some(expected_pitch),
                    accidental: None,
                },
            ]
        );
        assert_eq!(result[1][0].accidental, None);
    }

    #[test]
    fn different_alterations_at_one_position_print_both_and_force_the_next_sign() {
        // Sounding 53 = F♮4, 54 = F♯4.
        let natural = numbered(1, 53);
        let sharp = numbered(2, 54);
        let notes = voice(vec![
            beat(&[natural, sharp]),
            single_beat(54),
            single_beat(54),
            beat(&[sharp, natural]),
            single_beat(53),
            single_beat(53),
        ]);
        let result = notate_voice(&notes, OPEN_ZERO, Key::E_MINOR);
        assert_eq!(result[0].len(), 2);
        assert_eq!(result[0][0].accidental, Some(Natural));
        assert_eq!(result[0][1].accidental, Some(Sharp));
        assert_eq!(result[1][0].accidental, Some(Sharp));
        assert_eq!(result[2][0].accidental, None);
        assert_eq!(result[3].len(), 2);
        assert_eq!(result[3][0].accidental, Some(Sharp));
        assert_eq!(result[3][1].accidental, Some(Natural));
        assert_eq!(result[4][0].accidental, Some(Natural));
        assert_eq!(result[5][0].accidental, None);
    }

    #[test]
    fn rests_and_mutes_leave_active_and_ambiguous_state_intact() {
        let muted = Note::new(3, Fret::Muted);
        let notes = voice(vec![
            single_beat(53),
            rest_beat(),
            beat(&[muted]),
            single_beat(54),
        ]);
        let result = notate_voice(&notes, OPEN_ZERO, Key::E_MINOR);
        assert_eq!(result[0][0].accidental, Some(Natural));
        assert!(result[1].is_empty());
        assert_eq!(
            result[2],
            vec![NotatedNote {
                string: 3,
                pitch: None,
                accidental: None,
            }]
        );
        assert_eq!(result[3][0].accidental, Some(Sharp));

        let ambiguous = voice(vec![
            beat(&[numbered(1, 53), numbered(2, 54)]),
            rest_beat(),
            beat(&[muted]),
            single_beat(54),
        ]);
        let result = notate_voice(&ambiguous, OPEN_ZERO, Key::E_MINOR);
        assert_eq!(result[3][0].accidental, Some(Sharp));
    }

    #[test]
    #[should_panic]
    fn invalid_numbered_note_panics_instead_of_becoming_muted() {
        let bad = Note::new(7, Fret::Number(0));
        let _ = notate_voice(&voice(vec![beat(&[bad])]), Tuning::STANDARD, Key::E_MINOR);
    }

    #[test]
    fn voices_of_a_bar_share_their_accidentals_in_time_order() {
        let quarter = |fret| Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: Note::new(1, Fret::Number(fret)),
                others: Vec::new(),
            },
            marks: Default::default(),
        };
        // Voice 2 plays F natural first, so voice 1 prints the sharp of its F after it.
        // Both play the same G together.
        let voices = [
            Voice {
                beats: vec![quarter(3), quarter(2), quarter(3)],
            },
            Voice {
                beats: vec![quarter(1), quarter(5), quarter(3)],
            },
        ];
        let printed: Vec<Vec<Option<Accidental>>> = notate_voices(
            &Bar {
                voices: voices.to_vec(),
            },
            Tuning::STANDARD,
            Key::E_MINOR,
        )
        .into_iter()
        .map(|voice| {
            let notes = voice.into_iter().map(|beat| beat.notes[0].accidental);
            notes.collect()
        })
        .collect();
        assert_eq!(printed[0], [None, Some(Sharp), None]);
        assert_eq!(printed[1], [Some(Natural), None, None]);
    }
}
