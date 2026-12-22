//! The technique keys: toggles and cycles on the cursor's note or on every selected note,
//! and the keys that open a lens.

use super::edits::{beat_at, beat_position};
use super::{EditError, EditorSession, KeyEffect};
use crate::{
    Accent, Address, Attack, Author, Beat, BeatContent, BeatPosition, ClearTechnique, Command,
    Fret, FretNumber, MAX_FRET, Note, SetTechnique, Technique, TechniqueKind, TrillSpeed, Vibrato,
    next_note,
};

mod beats;
mod dead;
pub(super) use dead::Muted;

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
    /// `<`: crescendo, diminuendo, off.
    Hairpin,
    /// M.
    Fermata,
    /// I: down, up, off.
    PickStroke,
    /// Shift+I: down on the beat and up between, or off when the beats already have that.
    AlternatePicking,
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
    Rake,
    /// The chord rolled string by string.
    Arpeggio,
    /// The pick dragged along a wound string.
    Scrape,
    /// The volume knob: fade in, out or both.
    Swell,
    /// Open, closed or off from this beat on.
    Wah,
    LeftFinger,
    RightFinger,
    Dynamic,
    /// Clean or distorted from this beat on.
    Sound,
    Tuplet,
    /// Full or half, at a fret.
    Barre,
    /// 8va, 8vb, 15ma or 15mb.
    Octave,
    /// Opened from the palette only.
    ChordName,
    /// Opened from the palette only.
    Text,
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

/// A trill goes this many frets above the note.
const TRILL_STEP: u8 = 2;

impl EditorSession {
    pub(super) fn open_lens(&self, lens: LensKind) -> KeyEffect {
        let Some(beat) = self.current_beat() else {
            return KeyEffect::Nothing;
        };
        let applies = if lens.needs_note() {
            self.cursor_note().is_some() || (self.selection.is_some() && !self.notes().is_empty())
        } else {
            beat.content != BeatContent::Rest
                || matches!(
                    lens,
                    LensKind::Dynamic
                        | LensKind::Sound
                        | LensKind::Scrape
                        | LensKind::Swell
                        | LensKind::Wah
                        | LensKind::Barre
                        | LensKind::Octave
                        | LensKind::Tuplet
                        | LensKind::ChordName
                        | LensKind::Text
                )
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
            Toggle::Trill => ("Trill", self.trill()?),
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
            Toggle::PickStroke => ("Pick stroke", self.pick_stroke()),
            Toggle::AlternatePicking => ("Alternate picking", self.alternate_picking()),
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

    fn trill(&self) -> Result<Vec<Command>, EditError> {
        let notes = self.eligible_notes(|_, note| note.fret != Fret::Muted);
        if notes.iter().all(|note| note.value.marks.trill.is_some()) {
            return Ok(clear_all(&notes, TechniqueKind::Trill));
        }
        let commands = set_all(&notes, |note| {
            if note.marks.trill.is_some() {
                return None;
            }
            // A muted string gets the command's refusal.
            let fret = match note.fret {
                Fret::Number(fret) => fret.saturating_add(TRILL_STEP),
                Fret::Muted => 0,
            };
            Some(Technique::Trill {
                fret: FretNumber::new(fret)?,
                speed: TrillSpeed::default(),
            })
        });
        let too_high = notes.iter().find_map(|note| match note.value.fret {
            Fret::Number(fret) if fret.saturating_add(TRILL_STEP) > MAX_FRET => Some(fret),
            _ => None,
        });
        match too_high {
            Some(fret) if commands.is_empty() => Err(EditError::NoTrillRoom { fret }),
            _ => Ok(commands),
        }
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

#[cfg(test)]
mod tests;
