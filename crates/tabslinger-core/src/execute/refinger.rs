//! New strings and frets for a retuned track, so that its notes keep their sounding pitch.

use std::collections::BTreeMap;

use crate::{
    Bar, BeatContent, BeatPosition, Fret, FretNumber, GraceNote, Harmonic, MAX_FRET, MAX_VOICES,
    Note, NotePosition, STRING_COUNT, StringNumber, Tuning,
};

/// Where the notes of the beat before moved: old string to new string.
type Moves = BTreeMap<u8, u8>;

/// Move every note from tuning `old` to `new`. A note stays on its string when the fret allows,
/// else takes a string that is free in its beat, else keeps its fret and is returned. Grace,
/// trill and tapped frets move by the same pitch rule.
pub(super) fn keep_pitches(
    bars: &mut [Bar],
    track: u32,
    old: Tuning,
    new: Tuning,
) -> Vec<NotePosition> {
    let mut unfit = Vec::new();
    for voice in 0..MAX_VOICES {
        let mut previous = Moves::new();
        for (bar_index, bar) in bars.iter_mut().enumerate() {
            let Some(data) = bar.voices.get_mut(voice as usize) else {
                previous.clear();
                continue;
            };
            let starts = data.starts();
            for (beat, pos) in data.beats.iter_mut().zip(starts) {
                let mut notes: Vec<Note> = beat.content.notes().collect();
                let (moves, mut lost) = move_beat(&mut notes, &previous, old, new);
                lost.extend(move_grace(&mut beat.marks.grace, old, new));
                lost.sort_unstable();
                lost.dedup();
                unfit.extend(lost.into_iter().map(|string| NotePosition {
                    beat: BeatPosition {
                        track,
                        bar: u32::try_from(bar_index).expect("bar index fits u32") + 1,
                        voice: voice + 1,
                        pos,
                    },
                    string,
                }));
                let mut notes = notes.into_iter();
                if let Some(first) = notes.next() {
                    beat.content = BeatContent::Notes {
                        first,
                        others: notes.collect(),
                    };
                }
                previous = moves;
            }
        }
    }
    unfit
}

/// Move the notes of one beat. Returns the moves and the strings of the notes that did not fit.
fn move_beat(notes: &mut [Note], previous: &Moves, old: Tuning, new: Tuning) -> (Moves, Vec<u8>) {
    // Every note holds its old string until it moves, so no two notes end up on one string.
    let mut taken: Vec<u8> = notes.iter().map(|note| note.string).collect();
    let mut moves = Moves::new();
    let mut lost = Vec::new();
    // Notes that can stay go first, so that a moving note never takes their place.
    let mut order: Vec<usize> = (0..notes.len()).collect();
    order.sort_by_key(|&index| fret_on(new, notes[index].string, old, notes[index]).is_none());
    for index in order {
        let note = notes[index];
        if note.fret == Fret::Muted {
            moves.insert(note.string, note.string);
            continue;
        }
        let free = |string: u8| string == note.string || !taken.contains(&string);
        // A tied note follows the note it is tied from.
        let followed = previous.get(&note.string).copied().filter(|_| note.tied);
        let target = followed
            .into_iter()
            .chain(nearest_strings(note.string))
            .filter(|&string| free(string))
            .find_map(|string| Some((string, fret_on(new, string, old, note)?)));
        let Some((string, fret)) = target else {
            moves.insert(note.string, note.string);
            lost.push(note.string);
            continue;
        };
        moves.insert(note.string, string);
        if let Some(held) = taken.iter_mut().find(|held| **held == note.string) {
            *held = string;
        }
        let mut moved = Note {
            string,
            fret: Fret::Number(fret),
            // A tie holds only on the string of its source.
            tied: note.tied && followed.is_none_or(|source| source == string),
            ..note
        };
        if !move_mark_frets(&mut moved, note.string, old, new) {
            lost.push(string);
        }
        notes[index] = moved;
    }
    (moves, lost)
}

/// Move the trill and tapped-harmonic frets of a note that was on `from`. False when one of
/// them does not fit; it keeps its fret.
fn move_mark_frets(note: &mut Note, from: u8, old: Tuning, new: Tuning) -> bool {
    let trill = note.marks.trill.as_mut().map(|trill| &mut trill.fret);
    let tapped = match note.marks.harmonic.as_mut() {
        Some(Harmonic::Tapped { fret }) => Some(fret),
        _ => None,
    };
    let mut fits = true;
    for fret in trill.into_iter().chain(tapped) {
        match moved_fret(new, note.string, old, from, fret.get()).and_then(FretNumber::new) {
            Some(moved) => *fret = moved,
            None => fits = false,
        }
    }
    fits
}

/// Move the grace notes, which sound one after the other. Returns the strings of those that
/// did not fit.
fn move_grace(grace: &mut [GraceNote], old: Tuning, new: Tuning) -> Vec<u8> {
    let mut lost = Vec::new();
    for note in grace {
        let Fret::Number(fret) = note.fret else {
            continue;
        };
        let from = note.string.get();
        let target = nearest_strings(from)
            .into_iter()
            .find_map(|string| Some((string, moved_fret(new, string, old, from, fret)?)));
        match target.and_then(|(string, fret)| Some((StringNumber::new(string)?, fret))) {
            Some((string, fret)) => {
                note.string = string;
                note.fret = Fret::Number(fret);
            }
            None => lost.push(from),
        }
    }
    lost
}

/// All strings, nearest to `string` first.
fn nearest_strings(string: u8) -> Vec<u8> {
    let mut strings: Vec<u8> = (1..=STRING_COUNT).collect();
    strings.sort_by_key(|&other| (other.abs_diff(string), other));
    strings
}

/// The fret on `string` of tuning `new` that sounds like `note` does in tuning `old`.
fn fret_on(new: Tuning, string: u8, old: Tuning, note: Note) -> Option<u8> {
    let Fret::Number(fret) = note.fret else {
        return None;
    };
    moved_fret(new, string, old, note.string, fret)
}

/// The fret on `string` of tuning `new` that sounds like `fret` on `from` of tuning `old`.
fn moved_fret(new: Tuning, string: u8, old: Tuning, from: u8, fret: u8) -> Option<u8> {
    let pitch = old.sounding_midi(Note::new(from, Fret::Number(fret)))?;
    let open = new.open_midi[usize::from(string - 1)];
    pitch.checked_sub(open).filter(|&fret| fret <= MAX_FRET)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beat, BeatMarks, Duration, NoteMarks, Trill, Voice, tuning_preset};

    fn note(string: u8, fret: u8) -> Note {
        Note::new(string, Fret::Number(fret))
    }

    fn moved(mut notes: Vec<Note>, previous: &Moves, new: &str) -> (Vec<Note>, Vec<u8>) {
        let new = tuning_preset(new).unwrap();
        let (_, lost) = move_beat(&mut notes, previous, Tuning::STANDARD, new);
        (notes, lost)
    }

    #[test]
    fn a_note_stays_on_its_string_when_the_fret_allows() {
        let (notes, lost) = moved(vec![note(6, 3), note(5, 2)], &Moves::new(), "drop_d");
        assert_eq!(notes, [note(6, 5), note(5, 2)]);
        assert!(lost.is_empty());
    }

    #[test]
    fn a_note_below_the_new_open_string_takes_a_free_string() {
        // Open E raises string 5 from A2 to B2.
        let (notes, lost) = moved(vec![note(5, 0)], &Moves::new(), "open_e");
        assert_eq!(notes, [note(6, 5)]);
        assert!(lost.is_empty());
    }

    #[test]
    fn a_note_with_no_free_string_keeps_its_fret_and_is_reported() {
        let chord = vec![note(5, 0), note(6, 0)];
        let (notes, lost) = moved(chord.clone(), &Moves::new(), "open_e");
        assert_eq!(notes, chord);
        assert_eq!(lost, [5]);
    }

    #[test]
    fn a_tied_note_follows_the_note_before_it() {
        let tied = |string, fret| Note {
            tied: true,
            ..note(string, fret)
        };
        let (notes, _) = moved(vec![tied(3, 0)], &Moves::from([(3, 4)]), "standard");
        assert_eq!(notes, [tied(4, 5)]);
    }

    fn retuned_to_drop_d(beat: Beat) -> (Beat, Vec<u8>) {
        let mut bars = [Bar {
            voices: vec![Voice { beats: vec![beat] }],
        }];
        let new = tuning_preset("drop_d").unwrap();
        let unfit = keep_pitches(&mut bars, 1, Tuning::STANDARD, new);
        let beat = bars[0].voices[0].beats.remove(0);
        (beat, unfit.into_iter().map(|at| at.string).collect())
    }

    fn marked(fret: u8, marks: NoteMarks, grace: Vec<GraceNote>) -> Beat {
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: Note {
                    marks,
                    ..note(6, fret)
                },
                others: Vec::new(),
            },
            marks: BeatMarks {
                grace,
                ..BeatMarks::default()
            },
        }
    }

    fn grace(string: u8, fret: u8) -> GraceNote {
        GraceNote {
            string: StringNumber::new(string).unwrap(),
            fret: Fret::Number(fret),
            length: Default::default(),
            transition: None,
        }
    }

    fn trill(fret: u8) -> NoteMarks {
        NoteMarks {
            trill: Some(Trill {
                fret: FretNumber::new(fret).unwrap(),
                speed: Default::default(),
            }),
            ..NoteMarks::NONE
        }
    }

    fn tapped(fret: u8) -> NoteMarks {
        NoteMarks {
            harmonic: Some(Harmonic::Tapped {
                fret: FretNumber::new(fret).unwrap(),
            }),
            ..NoteMarks::NONE
        }
    }

    #[test]
    fn grace_trill_and_tapped_frets_move_with_the_tuning() {
        // Drop D lowers string 6 by two semitones.
        let (beat, unfit) = retuned_to_drop_d(marked(3, trill(5), vec![grace(6, 1), grace(1, 4)]));
        assert_eq!(beat, marked(5, trill(7), vec![grace(6, 3), grace(1, 4)]));
        assert!(unfit.is_empty());
        let (beat, _) = retuned_to_drop_d(marked(3, tapped(12), Vec::new()));
        assert_eq!(beat, marked(5, tapped(14), Vec::new()));
    }

    #[test]
    fn a_mark_fret_that_does_not_fit_stays_and_is_reported() {
        let (beat, unfit) = retuned_to_drop_d(marked(3, trill(23), Vec::new()));
        assert_eq!(beat, marked(5, trill(23), Vec::new()));
        assert_eq!(unfit, [6]);
    }

    #[test]
    fn a_tied_note_that_cannot_follow_its_source_is_no_longer_tied() {
        // The source moved to string 4, which another note of the beat holds.
        let tied = Note {
            tied: true,
            ..note(3, 0)
        };
        let (notes, _) = moved(vec![tied, note(4, 2)], &Moves::from([(3, 4)]), "standard");
        assert_eq!(notes, [note(3, 0), note(4, 2)]);
    }
}
