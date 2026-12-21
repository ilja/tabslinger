//! write_beat, set_duration and delete_beat.

use super::place::{apply_pieces, plan_pieces};
use super::{
    Applied, Replaced, find_beat, no_beat_at, resolve_bar_voice, validate_notes, validate_pos,
};
use crate::{
    BeatContent, CommandError, DeleteBeat, Fret, Note, NoteInput, SetDuration, Song, WriteBeat,
};

fn notes_content(notes: &[NoteInput]) -> BeatContent {
    let mut notes = notes
        .iter()
        .map(|&input| Note::new(input.string, Fret::Number(input.fret)));
    let Some(first) = notes.next() else {
        return BeatContent::Rest;
    };
    BeatContent::Notes {
        first,
        others: notes.collect(),
    }
}

pub(super) fn execute_write_beat(
    song: &mut Song,
    command: &WriteBeat,
) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at)?;
    validate_pos(&song.bars, bar, command.at.bar, command.at.pos)?;
    validate_notes(&command.notes)?;
    let duration = command.value.duration()?;
    let pieces = plan_pieces(&song.bars, bar, command.at.pos, duration)?;
    let content = notes_content(&command.notes);
    Ok(apply_pieces(
        song,
        track,
        voice,
        command.at.track,
        command.at.voice,
        &pieces,
        &content,
    ))
}

pub(super) fn execute_set_duration(
    song: &mut Song,
    command: &SetDuration,
) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at)?;
    validate_pos(&song.bars, bar, command.at.bar, command.at.pos)?;
    let Some(beat_index) = find_beat(&song.tracks[track].bars[bar], voice, command.at.pos) else {
        return Err(no_beat_at(command.at, &song.tracks[track].bars[bar], voice));
    };
    let duration = command.value.duration()?;
    let pieces = plan_pieces(&song.bars, bar, command.at.pos, duration)?;
    let content = song.tracks[track].bars[bar].voices[voice].beats[beat_index]
        .content
        .clone();
    let mut applied = apply_pieces(
        song,
        track,
        voice,
        command.at.track,
        command.at.voice,
        &pieces,
        &content,
    );
    applied
        .replaced
        .retain(|replaced| !matches!(replaced, Replaced::Beat { at, .. } if *at == command.at));
    Ok(applied)
}

pub(super) fn execute_delete_beat(
    song: &mut Song,
    command: &DeleteBeat,
) -> Result<Applied, CommandError> {
    let (track, bar, voice) = resolve_bar_voice(song, command.at)?;
    let bar_data = &mut song.tracks[track].bars[bar];
    let Some(beat_index) = find_beat(bar_data, voice, command.at.pos) else {
        return Err(no_beat_at(command.at, bar_data, voice));
    };
    let beat = &mut bar_data.voices[voice].beats[beat_index];
    if beat.content == BeatContent::Rest {
        return Ok(Applied::default());
    }
    let previous = beat.clone();
    beat.content = BeatContent::Rest;
    Ok(Applied {
        created: Vec::new(),
        unfit: Vec::new(),
        replaced: vec![Replaced::Beat {
            at: command.at,
            beat: previous,
        }],
    })
}
