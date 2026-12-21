//! New strings and frets for a retuned track, so that its notes keep their sounding pitch.

use std::collections::BTreeMap;

use crate::{
    Bar, BeatContent, BeatPosition, Fret, MAX_FRET, MAX_VOICES, Note, NotePosition, STRING_COUNT,
    Tuning,
};

/// Where the notes of the beat before moved: old string to new string.
type Moves = BTreeMap<u8, u8>;

/// Move every note from tuning `old` to `new`. A note stays on its string when the fret allows,
/// else takes a string that is free in its beat, else keeps its fret and is returned.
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
                let (moves, lost) = move_beat(&mut notes, &previous, old, new);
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
        let mut nearest: Vec<u8> = (1..=STRING_COUNT).collect();
        nearest.sort_by_key(|&string| (string.abs_diff(note.string), string));
        let target = followed
            .into_iter()
            .chain(nearest)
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
        notes[index] = Note {
            string,
            fret: Fret::Number(fret),
            ..note
        };
    }
    (moves, lost)
}

/// The fret on `string` of tuning `new` that sounds like `note` does in tuning `old`.
fn fret_on(new: Tuning, string: u8, old: Tuning, note: Note) -> Option<u8> {
    let pitch = old.sounding_midi(note)?;
    let open = new.open_midi[usize::from(string - 1)];
    pitch.checked_sub(open).filter(|&fret| fret <= MAX_FRET)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tuning_preset;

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
}
