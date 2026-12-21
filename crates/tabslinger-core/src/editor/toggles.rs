//! The technique keys: toggles and cycles on the cursor's note or on every selected note,
//! and the keys that open a lens.

use super::edits::{beat_at, beat_position};
use super::{EditError, EditorSession, KeyEffect};
use crate::{
    Accent, Address, Attack, Author, Beat, BeatContent, BeatPosition, ClearMark, ClearTechnique,
    Command, Fret, FretNumber, Hairpin, MAX_FRET, Mark, MarkKind, Note, NoteInput, NotePosition,
    SetMark, SetNote, SetTechnique, Strum, Technique, TechniqueKind, Tremolo, TrillSpeed, Vibrato,
    WriteBeat, next_note,
};

/// A technique key that changes the song at once.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Toggle {
    /// H.
    HammerPull,
    /// V: slight, wide, off.
    Vibrato,
    /// Shift+T.
    Trill,
    /// A, K and Shift+K.
    Attack(Attack),
    /// P.
    PalmMute,
    /// L.
    LetRing,
    /// X: mute the string, or give it its fret back.
    Dead,
    /// O.
    Ghost,
    /// `>`: normal, heavy, off.
    Accent,
    /// `'`.
    Staccato,
    /// Shift+R: 1/32, 1/16, 1/8, off.
    TremoloPicking,
    /// U: down, up, off.
    Strum,
    /// `<`, on a selection: crescendo, diminuendo, off.
    Hairpin,
    /// M.
    Fermata,
}

/// A panel next to the note, for techniques with settings.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum LensKind {
    Slide,
    Bend,
    Whammy,
    Grace,
    Harmonic,
    Rasgueado,
    LeftFinger,
    RightFinger,
    Dynamic,
    Tuplet,
}

impl LensKind {
    /// True when the lens works on one note, not on the beat.
    fn needs_note(self) -> bool {
        matches!(
            self,
            LensKind::Slide
                | LensKind::Bend
                | LensKind::Harmonic
                | LensKind::LeftFinger
                | LensKind::RightFinger
        )
    }
}

/// A note or beat the key works on.
struct Target<T> {
    at: BeatPosition,
    value: T,
}

impl EditorSession {
    pub(super) fn open_lens(&self, lens: LensKind) -> KeyEffect {
        let Some(beat) = self.current_beat() else {
            return KeyEffect::Nothing;
        };
        let applies = if lens.needs_note() {
            self.cursor_note().is_some()
        } else {
            beat.content != BeatContent::Rest
                || matches!(lens, LensKind::Dynamic | LensKind::Tuplet)
        };
        if applies {
            KeyEffect::OpenLens {
                lens,
                at: self.cursor.note_position(),
            }
        } else {
            KeyEffect::Nothing
        }
    }

    pub(super) fn press_toggle(&mut self, toggle: Toggle) -> Result<KeyEffect, EditError> {
        let (label, commands) = match toggle {
            Toggle::HammerPull => ("Hammer-on or pull-off", self.hammer_pull()),
            Toggle::Vibrato => ("Vibrato", self.vibrato()),
            Toggle::Trill => ("Trill", self.trill()),
            Toggle::Attack(attack) => (attack_label(attack), self.attack(attack)),
            Toggle::PalmMute => (
                "Palm mute",
                self.flag(Technique::PalmMute, |note| note.marks.palm_mute),
            ),
            Toggle::LetRing => (
                "Let ring",
                self.flag(Technique::LetRing, |note| note.marks.let_ring),
            ),
            Toggle::Ghost => (
                "Ghost note",
                self.flag(Technique::Ghost, |note| note.marks.ghost),
            ),
            Toggle::Staccato => (
                "Staccato",
                self.flag(Technique::Staccato, |note| note.marks.staccato),
            ),
            Toggle::Accent => ("Accent", self.accent()),
            Toggle::Dead => return self.dead(),
            Toggle::TremoloPicking => ("Tremolo picking", self.tremolo()),
            Toggle::Strum => ("Strum", self.strum()),
            Toggle::Hairpin => ("Hairpin", self.hairpin()),
            Toggle::Fermata => ("Fermata", self.fermata()),
        };
        self.apply_commands(label, &commands)
    }

    fn apply_commands(
        &mut self,
        label: &str,
        commands: &[Command],
    ) -> Result<KeyEffect, EditError> {
        if commands.is_empty() {
            return Ok(KeyEffect::Nothing);
        }
        let outcome = self.document.apply_all(Author::User, label, commands)?;
        self.normalize_cursor();
        Ok(if outcome.changed {
            KeyEffect::Edited(outcome)
        } else {
            KeyEffect::Nothing
        })
    }

    /// Every note of the selected beats, or the note under the cursor.
    fn notes(&self) -> Vec<Target<(Address, Note)>> {
        if self.selection.is_none() {
            let note = self.cursor_note().map(|note| Target {
                at: self.cursor.beat_position(),
                value: (self.cursor_address(), note),
            });
            return note.into_iter().collect();
        }
        let song = self.document.song();
        self.selected_beats()
            .flat_map(|address| {
                let bars = &song.tracks[address.track].bars;
                let at = beat_position(bars, address);
                let beat = &bars[address.bar].voices[address.voice].beats[address.beat];
                beat.content.notes().map(move |note| Target {
                    at,
                    value: (address, note),
                })
            })
            .collect()
    }

    /// The notes a key can mark. A single note is taken as it is, so that the command can say
    /// why it cannot; in a selection the others are passed over.
    fn eligible_notes(&self, eligible: impl Fn(Address, Note) -> bool) -> Vec<Target<Note>> {
        let selection = self.selection.is_some();
        self.notes()
            .into_iter()
            .filter(|target| !selection || eligible(target.value.0, target.value.1))
            .map(|target| Target {
                at: target.at,
                value: target.value.1,
            })
            .collect()
    }

    /// The selected beats that play something, or with `rests` all of them; else the
    /// cursor's beat.
    fn beats(&self, rests: bool) -> Vec<Target<Beat>> {
        let targets: Vec<BeatPosition> = if self.selection.is_some() {
            let song = self.document.song();
            self.selected_beats()
                .map(|address| beat_position(&song.tracks[address.track].bars, address))
                .collect()
        } else {
            vec![self.cursor.beat_position()]
        };
        targets
            .into_iter()
            .filter_map(|at| {
                let value = beat_at(self.document.song(), at)?;
                (rests || value.content != BeatContent::Rest).then_some(Target { at, value })
            })
            .collect()
    }

    fn hammer_pull(&self) -> Vec<Command> {
        let notes = self.eligible_notes(|address, note| {
            let bars = &self.document.song().tracks[address.track].bars;
            let next = next_note(bars, address.bar, address.voice, address.beat, note.string);
            note.marks.legato || (note.fret != Fret::Muted && next.is_some())
        });
        toggled(&notes, Technique::Legato, |note| note.marks.legato)
    }

    fn vibrato(&self) -> Vec<Command> {
        let notes = self.eligible_notes(|_, note| note.fret != Fret::Muted);
        let next = match uniform(&notes, |note| note.marks.vibrato) {
            Some(Some(Vibrato::Slight)) => Some(Vibrato::Wide),
            Some(Some(Vibrato::Wide)) => None,
            _ => Some(Vibrato::Slight),
        };
        match next {
            Some(width) => set_all(&notes, |_| Some(Technique::Vibrato { width })),
            None => clear_all(&notes, TechniqueKind::Vibrato),
        }
    }

    fn trill(&self) -> Vec<Command> {
        let notes = self.eligible_notes(|_, note| note.fret != Fret::Muted);
        if notes.iter().all(|note| note.value.marks.trill.is_some()) {
            return clear_all(&notes, TechniqueKind::Trill);
        }
        set_all(&notes, |note| {
            if note.marks.trill.is_some() {
                return None;
            }
            // Two frets up; a muted string gets the command's refusal.
            let fret = match note.fret {
                Fret::Number(fret) => fret.saturating_add(2).min(MAX_FRET),
                Fret::Muted => 0,
            };
            Some(Technique::Trill {
                fret: FretNumber::new(fret)?,
                speed: TrillSpeed::default(),
            })
        })
    }

    fn attack(&self, attack: Attack) -> Vec<Command> {
        let notes = self.eligible_notes(|_, _| true);
        toggled(&notes, Technique::Attack { attack }, |note| {
            note.marks.attack == Some(attack)
        })
    }

    fn flag(&self, technique: Technique, has: impl Fn(Note) -> bool) -> Vec<Command> {
        let notes = self.eligible_notes(|_, _| true);
        toggled(&notes, technique, has)
    }

    fn accent(&self) -> Vec<Command> {
        let notes = self.eligible_notes(|_, _| true);
        let next = match uniform(&notes, |note| note.marks.accent) {
            Some(Some(Accent::Normal)) => Some(Accent::Heavy),
            Some(Some(Accent::Heavy)) => None,
            _ => Some(Accent::Normal),
        };
        match next {
            Some(strength) => set_all(&notes, |_| Some(Technique::Accent { strength })),
            None => clear_all(&notes, TechniqueKind::Accent),
        }
    }

    fn tremolo(&self) -> Vec<Command> {
        let beats = self.beats(false);
        let next = match uniform(&beats, |beat| beat.marks.tremolo) {
            Some(Some(Tremolo::ThirtySecond)) => Some(Tremolo::Sixteenth),
            Some(Some(Tremolo::Sixteenth)) => Some(Tremolo::Eighth),
            Some(Some(Tremolo::Eighth)) => None,
            _ => Some(Tremolo::ThirtySecond),
        };
        let technique = next.map(|speed| Technique::TremoloPicking { speed });
        beat_technique(&beats, technique, TechniqueKind::TremoloPicking)
    }

    fn strum(&self) -> Vec<Command> {
        let beats = self.beats(false);
        let next = match uniform(&beats, |beat| beat.marks.strum) {
            Some(Some(Strum::Down)) => Some(Strum::Up),
            Some(Some(Strum::Up)) => None,
            _ => Some(Strum::Down),
        };
        let technique = next.map(|direction| Technique::Strum { direction });
        beat_technique(&beats, technique, TechniqueKind::Strum)
    }

    fn hairpin(&self) -> Vec<Command> {
        if self.selection.is_none() {
            return Vec::new();
        }
        let beats = self.beats(true);
        let next = match uniform(&beats, |beat| beat.marks.hairpin) {
            Some(Some(Hairpin::Crescendo)) => Some(Hairpin::Diminuendo),
            Some(Some(Hairpin::Diminuendo)) => None,
            _ => Some(Hairpin::Crescendo),
        };
        let mark = next.map(|direction| Mark::Hairpin { direction });
        beat_mark(&beats, mark, MarkKind::Hairpin)
    }

    fn fermata(&self) -> Vec<Command> {
        let beats = self.beats(true);
        let mark = (!beats.iter().all(|beat| beat.value.marks.fermata)).then_some(Mark::Fermata);
        beat_mark(&beats, mark, MarkKind::Fermata)
    }

    /// Mute the strings, or when they are all muted give them their frets back. An empty
    /// string gets a muted note.
    fn dead(&mut self) -> Result<KeyEffect, EditError> {
        let notes = self.eligible_notes(|_, _| true);
        if notes.is_empty() {
            return self.write_muted();
        }
        let unmute = notes.iter().all(|note| note.value.fret == Fret::Muted);
        let mut muted = Vec::new();
        let commands: Vec<Command> = notes
            .iter()
            .filter(|note| unmute || note.value.fret != Fret::Muted)
            .map(|note| {
                let at = NotePosition {
                    beat: note.at,
                    string: note.value.string,
                };
                let fret = match note.value.fret {
                    Fret::Number(fret) => {
                        muted.push((at, fret));
                        Fret::Muted
                    }
                    Fret::Muted => Fret::Number(self.muted_fret(at)),
                };
                Command::SetNote(SetNote { at, fret })
            })
            .collect();
        let effect = self.apply_commands("Dead note", &commands)?;
        for (at, fret) in muted {
            self.muted.retain(|&(known, _)| known != at);
            self.muted.push((at, fret));
        }
        Ok(effect)
    }

    fn write_muted(&mut self) -> Result<KeyEffect, EditError> {
        if self.selection.is_some() {
            return Ok(KeyEffect::Nothing);
        }
        let command = if self.current_beat().is_some() {
            Command::SetNote(SetNote {
                at: self.cursor.note_position(),
                fret: Fret::Muted,
            })
        } else {
            Command::WriteBeat(WriteBeat {
                at: self.cursor.beat_position(),
                value: self.value,
                notes: vec![NoteInput {
                    string: self.cursor.string,
                    fret: Fret::Muted,
                }],
            })
        };
        self.apply_commands("Dead note", &[command])
    }

    /// The fret the note at `at` had before X muted it, else the open string.
    fn muted_fret(&self, at: NotePosition) -> u8 {
        self.muted
            .iter()
            .find(|&&(known, _)| known == at)
            .map_or(0, |&(_, fret)| fret)
    }
}

fn attack_label(attack: Attack) -> &'static str {
    match attack {
        Attack::Tap => "Tap",
        Attack::Slap => "Slap",
        Attack::Pop => "Pop",
    }
}

/// The value every target has, or None when they differ or there is none.
fn uniform<T, V: PartialEq>(targets: &[Target<T>], value: impl Fn(&T) -> V) -> Option<V> {
    let mut values = targets.iter().map(|target| value(&target.value));
    let first = values.next()?;
    values.all(|other| other == first).then_some(first)
}

fn set_all(notes: &[Target<Note>], technique: impl Fn(Note) -> Option<Technique>) -> Vec<Command> {
    notes
        .iter()
        .filter_map(|note| {
            Some(Command::SetTechnique(SetTechnique {
                at: note.at,
                string: Some(note.value.string),
                to: None,
                technique: technique(note.value)?,
            }))
        })
        .collect()
}

fn clear_all(notes: &[Target<Note>], kind: TechniqueKind) -> Vec<Command> {
    notes
        .iter()
        .map(|note| {
            Command::ClearTechnique(ClearTechnique {
                at: note.at,
                string: Some(note.value.string),
                to: None,
                kind,
            })
        })
        .collect()
}

/// Set the mark on every note, or clear it when all have it.
fn toggled(
    notes: &[Target<Note>],
    technique: Technique,
    has: impl Fn(Note) -> bool,
) -> Vec<Command> {
    if notes.iter().all(|note| has(note.value)) {
        clear_all(notes, technique.kind())
    } else {
        set_all(notes, |note| (!has(note)).then(|| technique.clone()))
    }
}

/// Set `technique` on every beat, or clear `kind` when it is None.
fn beat_technique(
    beats: &[Target<Beat>],
    technique: Option<Technique>,
    kind: TechniqueKind,
) -> Vec<Command> {
    beats
        .iter()
        .map(|beat| match &technique {
            Some(technique) => Command::SetTechnique(SetTechnique {
                at: beat.at,
                string: None,
                to: None,
                technique: technique.clone(),
            }),
            None => Command::ClearTechnique(ClearTechnique {
                at: beat.at,
                string: None,
                to: None,
                kind,
            }),
        })
        .collect()
}

fn beat_mark(beats: &[Target<Beat>], mark: Option<Mark>, kind: MarkKind) -> Vec<Command> {
    beats
        .iter()
        .map(|beat| match &mark {
            Some(mark) => Command::SetMark(SetMark {
                at: beat.at,
                to: None,
                mark: mark.clone(),
            }),
            None => Command::ClearMark(ClearMark {
                at: beat.at,
                to: None,
                kind,
            }),
        })
        .collect()
}

#[cfg(test)]
mod tests;
