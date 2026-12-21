//! Note length, tie, rest and delete, on the cursor's beat or on every selected beat.

use super::{Cursor, EditError, EditorSession, KeyEffect};
use crate::{
    Address, Author, Bar, Beat, BeatPosition, Command, DeleteBeat, DeleteNote, Fraction, Note,
    NotePosition, NoteValue, Replaced, SetDuration, SetTie, Song, Tuplets, WriteBeat, tie_source,
};

impl EditorSession {
    pub(super) fn current_beat(&self) -> Option<&Beat> {
        let index = self.beat_index()?;
        let bar = self.bar()?;
        bar.voices.get(self.cursor.voice)?.beats.get(index)
    }

    pub(super) fn cursor_note(&self) -> Option<Note> {
        let index = self.beat_index()?;
        let bar = self.bar()?;
        bar.voices
            .get(self.cursor.voice)?
            .beats
            .get(index)?
            .content
            .notes()
            .find(|note| note.string == self.cursor.string)
    }

    fn source_value(&self) -> NoteValue {
        self.current_beat()
            .map_or(self.value, |beat| value_of(beat, self.value))
    }

    pub(super) fn apply_edit(
        &mut self,
        label: &str,
        command: &Command,
    ) -> Result<KeyEffect, EditError> {
        let outcome = self.document.apply(Author::User, label, command)?;
        self.normalize_cursor();
        Ok(KeyEffect::Edited(outcome))
    }

    pub(super) fn press_note_length(&mut self, k: u8) -> Result<KeyEffect, EditError> {
        if !(1..=8).contains(&k) {
            return Ok(KeyEffect::Nothing);
        }
        let value = NoteValue::plain(1_i64 << (k - 1));
        if self.selection.is_some() {
            self.value = value;
            return self.edit_selection(
                |count| format!("Set {} to {}", beats(count), value.length),
                |at, beat| set_duration(at, beat, Some(value)),
            );
        }
        self.set_value_and_duration(value, "Set note length")
    }

    pub(super) fn press_halve_double(&mut self, double: bool) -> Result<KeyEffect, EditError> {
        let verb = if double { "Double" } else { "Halve" };
        if self.selection.is_some() {
            let fallback = self.value;
            return self.edit_selection(
                |count| format!("{verb} {}", beats(count)),
                |at, beat| set_duration(at, beat, scaled(value_of(beat, fallback), double)),
            );
        }
        let Some(value) = scaled(self.source_value(), double) else {
            return Ok(KeyEffect::Nothing);
        };
        self.set_value_and_duration(value, &format!("{verb} note"))
    }

    pub(super) fn press_dot(&mut self) -> Result<KeyEffect, EditError> {
        if self.selection.is_some() {
            let fallback = self.value;
            return self.edit_selection(
                |count| format!("Dot {}", beats(count)),
                |at, beat| set_duration(at, beat, Some(dotted(value_of(beat, fallback)))),
            );
        }
        self.set_value_and_duration(dotted(self.source_value()), "Dot note")
    }

    pub(super) fn press_tie(&mut self) -> Result<KeyEffect, EditError> {
        if self.selection.is_some() {
            return self.tie_selection();
        }
        let Some(note) = self.cursor_note() else {
            return Ok(KeyEffect::Nothing);
        };
        let tied = !note.tied;
        let label = if tied { "Tie" } else { "Untie" };
        let command = Command::SetTie(SetTie {
            at: self.cursor.note_position(),
            tied,
        });
        self.apply_edit(label, &command)
    }

    pub(super) fn press_rest(&mut self) -> Result<KeyEffect, EditError> {
        if self.selection.is_some() {
            return self.clear_selected_beats("Rest");
        }
        let command = if self.beat_index().is_some() {
            Command::DeleteBeat(DeleteBeat {
                at: self.cursor.beat_position(),
            })
        } else {
            Command::WriteBeat(WriteBeat {
                at: self.cursor.beat_position(),
                value: self.value,
                notes: Vec::new(),
            })
        };
        self.apply_edit("Rest", &command)
    }

    pub(super) fn press_delete(&mut self) -> Result<KeyEffect, EditError> {
        if self.selection.is_some() {
            return self.clear_selected_beats("Delete");
        }
        if self.cursor_note().is_none() {
            return Ok(KeyEffect::Nothing);
        }
        let command = Command::DeleteNote(DeleteNote {
            at: self.cursor.note_position(),
        });
        self.apply_edit("Delete note", &command)
    }

    fn set_value_and_duration(
        &mut self,
        value: NoteValue,
        label: &str,
    ) -> Result<KeyEffect, EditError> {
        if let Some(beat) = self.current_beat() {
            let command = Command::SetDuration(SetDuration {
                at: self.cursor.beat_position(),
                value: in_tuplet_of(beat, value),
            });
            let outcome = self.document.apply(Author::User, label, &command)?;
            self.value = value;
            self.normalize_cursor();
            Ok(KeyEffect::Edited(outcome))
        } else {
            self.value = value;
            Ok(KeyEffect::Cursor)
        }
    }

    fn clear_selected_beats(&mut self, verb: &str) -> Result<KeyEffect, EditError> {
        self.edit_selection(
            |count| format!("{verb} {}", beats(count)),
            |at, _| vec![Command::DeleteBeat(DeleteBeat { at })],
        )
    }

    /// Tie every selected note that has something to tie from, or untie them all when they
    /// already are.
    fn tie_selection(&mut self) -> Result<KeyEffect, EditError> {
        let Some(bars) = self
            .document
            .song()
            .tracks
            .get(self.cursor.track)
            .map(|track| &track.bars)
        else {
            return Ok(KeyEffect::Nothing);
        };
        let targets: Vec<(BeatPosition, Note)> = self
            .selected_beats()
            .flat_map(|address| {
                let at = beat_position(bars, address);
                let beat = &bars[address.bar].voices[address.voice].beats[address.beat];
                beat.content.notes().filter_map(move |note| {
                    let note_address = Address {
                        string: Some(note.string),
                        ..address
                    };
                    (note.tied || tie_source(bars, note_address).is_some()).then_some((at, note))
                })
            })
            .collect();
        let tied = targets.iter().any(|(_, note)| !note.tied);
        let verb = if tied { "Tie" } else { "Untie" };
        self.edit_selection(
            |count| format!("{verb} {}", beats(count)),
            |at, _| {
                targets
                    .iter()
                    .filter(|(target, note)| *target == at && note.tied != tied)
                    .map(|&(_, note)| {
                        Command::SetTie(SetTie {
                            at: NotePosition {
                                beat: at,
                                string: note.string,
                            },
                            tied,
                        })
                    })
                    .collect()
            },
        )
    }

    /// Run `commands_for` on each selected beat, left to right, as one step. A beat that an
    /// earlier command wrote over is skipped.
    fn edit_selection(
        &mut self,
        label: impl FnOnce(usize) -> String,
        commands_for: impl Fn(BeatPosition, &Beat) -> Vec<Command>,
    ) -> Result<KeyEffect, EditError> {
        let song = self.document.song();
        let targets: Vec<BeatPosition> = self
            .selected_beats()
            .map(|address| beat_position(&song.tracks[address.track].bars, address))
            .collect();
        let mut plan = self.document.plan();
        for &at in &targets {
            let written_over = plan
                .replaced()
                .iter()
                .any(|replaced| matches!(replaced, Replaced::Beat { at: gone, .. } if *gone == at));
            if written_over {
                continue;
            }
            let Some(beat) = beat_at(plan.song(), at) else {
                continue;
            };
            for command in commands_for(at, &beat) {
                plan = plan.run(&command)?;
            }
        }
        let outcome = self
            .document
            .commit_plan(Author::User, &label(targets.len()), plan);
        self.normalize_cursor();
        Ok(if outcome.changed {
            KeyEffect::Edited(outcome)
        } else {
            KeyEffect::Nothing
        })
    }
}

fn beats(count: usize) -> String {
    match count {
        1 => "1 beat".to_string(),
        _ => format!("{count} beats"),
    }
}

/// The written value of a beat without its tuplet, or `fallback` when it has no note value.
fn value_of(beat: &Beat, fallback: NoteValue) -> NoteValue {
    NoteValue::of_duration(beat.duration).map_or(fallback, |value| NoteValue {
        tuplet: Tuplets::NONE,
        ..value
    })
}

/// Twice or half the length, when that is still a note value.
fn scaled(from: NoteValue, double: bool) -> Option<NoteValue> {
    let two = Fraction::new(2, 1);
    let length = if double {
        from.length * two
    } else {
        from.length / two
    };
    (Fraction::new(1, 128)..=Fraction::new(1, 1))
        .contains(&length)
        .then_some(NoteValue { length, ..from })
}

fn dotted(from: NoteValue) -> NoteValue {
    let dots = match from.dots {
        0 => 1,
        1 => 2,
        _ => 0,
    };
    NoteValue { dots, ..from }
}

/// The written value `value` with the tuplets of `beat`.
fn in_tuplet_of(beat: &Beat, value: NoteValue) -> NoteValue {
    NoteValue {
        tuplet: beat.duration.tuplets,
        ..value
    }
}

fn set_duration(at: BeatPosition, beat: &Beat, value: Option<NoteValue>) -> Vec<Command> {
    value
        .map(|value| {
            let value = in_tuplet_of(beat, value);
            Command::SetDuration(SetDuration { at, value })
        })
        .into_iter()
        .collect()
}

/// The command position of the beat at `address`.
pub(super) fn beat_position(bars: &[Bar], address: Address) -> BeatPosition {
    let pos = bars[address.bar].voices[address.voice].starts()[address.beat];
    Cursor {
        track: address.track,
        bar: address.bar,
        voice: address.voice,
        pos,
        string: 1,
    }
    .beat_position()
}

pub(super) fn beat_at(song: &Song, at: BeatPosition) -> Option<Beat> {
    let bar = song
        .tracks
        .get(usize::try_from(at.track).ok()? - 1)?
        .bars
        .get(usize::try_from(at.bar).ok()? - 1)?;
    let voice = bar.voices.get(usize::try_from(at.voice).ok()? - 1)?;
    voice.beats.get(voice.beat_at(at.pos)?).cloned()
}
