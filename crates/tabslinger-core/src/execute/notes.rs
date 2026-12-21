//! set_note, delete_note and set_tie.

use super::{
    Applied, Replaced, find_beat, no_beat_at, resolve_bar_voice, validate_fret, validate_string,
};
use crate::{
    Address, BeatContent, CommandError, DeleteNote, Fret, Note, SetNote, SetTie, Song, tie_source,
};

pub(super) fn execute_set_note(
    song: &mut Song,
    command: &SetNote,
) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at.beat)?;
    let bar_data = &mut song.tracks[track].bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, command.at.beat.pos) else {
        return Err(no_beat_at(command.at.beat, bar_data, voice));
    };
    validate_string(command.at.string)?;
    validate_fret(command.fret)?;
    let beat = &mut bar_data.voices[voice].beats[beat_index];
    let new_note = Note::new(command.at.string, command.fret);
    let mut replaced = Vec::new();
    if beat.content == BeatContent::Rest {
        beat.content = BeatContent::Notes {
            first: new_note,
            others: Vec::new(),
        };
    } else if let BeatContent::Notes { first, others } = &mut beat.content {
        if first.string == command.at.string {
            let previous = *first;
            replaced.push(Replaced::Note {
                at: command.at,
                note: previous,
            });
            *first = refretted(previous, command.fret);
        } else if let Some(note) = others
            .iter_mut()
            .find(|note| note.string == command.at.string)
        {
            let previous = *note;
            replaced.push(Replaced::Note {
                at: command.at,
                note: previous,
            });
            *note = refretted(previous, command.fret);
        } else {
            others.push(new_note);
        }
    }
    Ok(Applied {
        created: Vec::new(),
        unfit: Vec::new(),
        replaced,
    })
}

pub(super) fn execute_delete_note(
    song: &mut Song,
    command: &DeleteNote,
) -> Result<Applied, CommandError> {
    let beat_position = command.at.beat;
    let (track, bar, voice) = resolve_bar_voice(song, beat_position)?;
    let bar_data = &mut song.tracks[track].bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, beat_position.pos) else {
        return Err(no_beat_at(beat_position, bar_data, voice));
    };
    let beat = &mut bar_data.voices[voice].beats[beat_index];
    let mut become_rest = false;
    let removed = match &mut beat.content {
        BeatContent::Rest => false,
        BeatContent::Notes { first, others } => {
            if first.string == command.at.string {
                if others.is_empty() {
                    become_rest = true;
                } else {
                    *first = others.remove(0);
                }
                true
            } else if let Some(index) = others
                .iter()
                .position(|note| note.string == command.at.string)
            {
                others.remove(index);
                true
            } else {
                false
            }
        }
    };
    if !removed {
        return Err(CommandError::NoNoteAt {
            bar: beat_position.bar,
            pos: beat_position.pos,
            voice: beat_position.voice,
            string: command.at.string,
        });
    }
    if become_rest {
        beat.content = BeatContent::Rest;
        beat.marks = std::mem::take(&mut beat.marks).without_playing();
    }
    Ok(Applied::default())
}

/// `note` with a new fret: untied, with the marks the new fret can carry.
fn refretted(note: Note, fret: Fret) -> Note {
    let marks = if note.marks.fits(fret) {
        note.marks
    } else {
        note.marks.without_pitch_marks()
    };
    Note {
        marks,
        ..Note::new(note.string, fret)
    }
}

fn fret_token(fret: Fret) -> String {
    match fret {
        Fret::Number(number) => number.to_string(),
        Fret::Muted => "x".to_string(),
    }
}

pub(super) fn execute_set_tie(song: &mut Song, command: &SetTie) -> Result<Applied, CommandError> {
    let beat_position = command.at.beat;
    let (track, bar, voice) = resolve_bar_voice(song, beat_position)?;
    let bars = &song.tracks[track].bars;
    let bar_data = &bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, beat_position.pos) else {
        return Err(no_beat_at(beat_position, bar_data, voice));
    };
    let note = bar_data.voices[voice].beats[beat_index]
        .content
        .notes()
        .find(|note| note.string == command.at.string);
    let Some(note) = note else {
        return Err(CommandError::NoNoteAt {
            bar: beat_position.bar,
            pos: beat_position.pos,
            voice: beat_position.voice,
            string: command.at.string,
        });
    };
    if command.tied {
        let address = Address {
            track,
            bar,
            voice,
            beat: beat_index,
            string: Some(command.at.string),
        };
        if tie_source(bars, address).is_none() {
            return Err(CommandError::NoTieSource {
                bar: beat_position.bar,
                pos: beat_position.pos,
                voice: beat_position.voice,
                string: command.at.string,
                fret: fret_token(note.fret),
            });
        }
    }
    let content = &mut song.tracks[track].bars[bar].voices[voice].beats[beat_index].content;
    if let BeatContent::Notes { first, others } = content {
        if first.string == command.at.string {
            first.tied = command.tied;
        } else if let Some(note) = others
            .iter_mut()
            .find(|note| note.string == command.at.string)
        {
            note.tied = command.tied;
        }
    }
    Ok(Applied::default())
}
