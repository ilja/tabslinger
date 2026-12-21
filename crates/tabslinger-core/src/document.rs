//! The open song with revisions and undo/redo history.

use crate::history::{Patch, Step};
use crate::{
    Author, BeatPosition, Command, CommandError, FillWarning, Replaced, Revision, Song, StepInfo,
    Touched, diff_touched, execute, fill_warnings,
};

/// The open song, its revision and its history. Pure: no clock, no I/O.
#[derive(Clone, Debug)]
pub struct Document {
    song: Song,
    revision: Revision,
    steps: Vec<Step>,
    applied: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outcome {
    /// Revision after the call; unchanged when `changed` is false.
    pub revision: Revision,
    /// False when the song came out equal: no step, no revision bump.
    pub changed: bool,
    pub touched: Touched, // Bars(vec![]) when unchanged
    pub created: Vec<BeatPosition>,
    pub replaced: Vec<Replaced>,
    /// Fill warnings for the touched bars, on the new song.
    pub warnings: Vec<FillWarning>,
}

/// A batch step failed; nothing was applied.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("step {index} ({tool}): {error}")]
pub struct StepError {
    pub index: usize,
    pub tool: &'static str,
    pub error: CommandError,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum HistoryError {
    #[error("Nothing to undo.")]
    NothingToUndo,
    #[error("Nothing to redo.")]
    NothingToRedo,
}

impl Document {
    pub const HISTORY_LIMIT: usize = 500;

    /// Revision 0, empty history.
    pub fn new(song: Song) -> Self {
        Self {
            song,
            revision: 0,
            steps: Vec::new(),
            applied: 0,
        }
    }

    pub fn song(&self) -> &Song {
        &self.song
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Oldest first, including undone steps.
    pub fn history(&self) -> Vec<StepInfo> {
        self.steps
            .iter()
            .enumerate()
            .map(|(index, step)| StepInfo {
                revision: step.revision,
                author: step.author,
                label: step.label.clone(),
                touched: step.touched.clone(),
                applied: index < self.applied,
            })
            .collect()
    }

    pub fn can_undo(&self) -> bool {
        self.applied > 0
    }

    pub fn can_redo(&self) -> bool {
        self.applied < self.steps.len()
    }

    /// One command as one step on a working copy. On error nothing changes.
    pub fn apply(
        &mut self,
        author: Author,
        label: &str,
        command: &Command,
    ) -> Result<Outcome, CommandError> {
        let mut working = self.song.clone();
        let applied = execute(&mut working, command)?;
        Ok(self.commit(author, label, working, applied.created, applied.replaced))
    }

    /// Commands in order on one working copy (each sees the earlier ones), committed as one
    /// step; the first error drops the copy. This is M4's `batch` and `dry_run` base.
    pub fn apply_all(
        &mut self,
        author: Author,
        label: &str,
        commands: &[Command],
    ) -> Result<Outcome, StepError> {
        let mut working = self.song.clone();
        let mut created = Vec::new();
        let mut replaced = Vec::new();
        for (index, command) in commands.iter().enumerate() {
            match execute(&mut working, command) {
                Ok(applied) => {
                    created.extend(applied.created);
                    replaced.extend(applied.replaced);
                }
                Err(error) => {
                    return Err(StepError {
                        index,
                        tool: command.tool(),
                        error,
                    });
                }
            }
        }
        Ok(self.commit(author, label, working, created, replaced))
    }

    /// Like `apply`, but when the newest step is applied and by `author`, fold the change into
    /// it (one undo removes both) with `label`; otherwise exactly `apply`. Used for the second
    /// digit of a two-digit fret.
    pub fn amend_last(
        &mut self,
        author: Author,
        label: &str,
        command: &Command,
    ) -> Result<Outcome, CommandError> {
        let foldable = self.applied > 0
            && self.applied == self.steps.len()
            && self.steps.last().is_some_and(|step| step.author == author);
        if !foldable {
            return self.apply(author, label, command);
        }
        let mut working = self.song.clone();
        let applied = execute(&mut working, command)?;
        if working == self.song {
            return Ok(Outcome {
                revision: self.revision,
                changed: false,
                touched: Touched::Bars(Vec::new()),
                created: applied.created,
                replaced: applied.replaced,
                warnings: Vec::new(),
            });
        }
        let step = self.steps.last().expect("foldable step exists");
        let before_patch = step.before.clone();
        let old_touched = step.touched.clone();
        let mut base = self.song.clone();
        before_patch.apply(&mut base);
        if working == base {
            self.song = working;
            self.revision += 1;
            self.steps.pop();
            self.applied -= 1;
            let revision = self.revision;
            let warnings = fill_warnings(&self.song, &old_touched);
            return Ok(Outcome {
                revision,
                changed: true,
                touched: old_touched,
                created: applied.created,
                replaced: applied.replaced,
                warnings,
            });
        }
        let touched = diff_touched(&base, &working);
        let (before, after) = patches_for(&base, &working, &touched);
        self.revision += 1;
        let revision = self.revision;
        let replacement = Step {
            revision,
            author,
            label: label.to_string(),
            touched: touched.clone(),
            before,
            after,
        };
        if let Some(slot) = self.steps.last_mut() {
            *slot = replacement;
        }
        self.song = working;
        let warnings = fill_warnings(&self.song, &touched);
        Ok(Outcome {
            revision,
            changed: true,
            touched,
            created: applied.created,
            replaced: applied.replaced,
            warnings,
        })
    }

    /// Step back over the newest applied step, whoever made it. Revision + 1.
    pub fn undo(&mut self) -> Result<Outcome, HistoryError> {
        if self.applied == 0 {
            return Err(HistoryError::NothingToUndo);
        }
        let index = self.applied - 1;
        let step = &self.steps[index];
        let before = step.before.clone();
        let touched = step.touched.clone();
        before.apply(&mut self.song);
        self.applied = index;
        self.revision += 1;
        let revision = self.revision;
        let warnings = fill_warnings(&self.song, &touched);
        Ok(Outcome {
            revision,
            changed: true,
            touched,
            created: Vec::new(),
            replaced: Vec::new(),
            warnings,
        })
    }

    /// Re-apply the newest undone step. Revision + 1.
    pub fn redo(&mut self) -> Result<Outcome, HistoryError> {
        if self.applied >= self.steps.len() {
            return Err(HistoryError::NothingToRedo);
        }
        let index = self.applied;
        let step = &self.steps[index];
        let after = step.after.clone();
        let touched = step.touched.clone();
        after.apply(&mut self.song);
        self.applied = index + 1;
        self.revision += 1;
        let revision = self.revision;
        let warnings = fill_warnings(&self.song, &touched);
        Ok(Outcome {
            revision,
            changed: true,
            touched,
            created: Vec::new(),
            replaced: Vec::new(),
            warnings,
        })
    }

    fn commit(
        &mut self,
        author: Author,
        label: &str,
        working: Song,
        created: Vec<BeatPosition>,
        replaced: Vec<Replaced>,
    ) -> Outcome {
        if working == self.song {
            return Outcome {
                revision: self.revision,
                changed: false,
                touched: Touched::Bars(Vec::new()),
                created,
                replaced,
                warnings: Vec::new(),
            };
        }
        let touched = diff_touched(&self.song, &working);
        let (before, after) = patches_for(&self.song, &working, &touched);
        self.revision += 1;
        let revision = self.revision;
        let step = Step {
            revision,
            author,
            label: label.to_string(),
            touched: touched.clone(),
            before,
            after,
        };
        self.steps.truncate(self.applied);
        self.steps.push(step);
        self.applied = self.steps.len();
        if self.steps.len() > Self::HISTORY_LIMIT {
            let excess = self.steps.len() - Self::HISTORY_LIMIT;
            self.steps.drain(..excess);
            self.applied = self.steps.len();
        }
        self.song = working;
        let warnings = fill_warnings(&self.song, &touched);
        Outcome {
            revision,
            changed: true,
            touched,
            created,
            replaced,
            warnings,
        }
    }
}

fn patches_for(before: &Song, after: &Song, touched: &Touched) -> (Patch, Patch) {
    match touched {
        Touched::Bars(refs) => {
            let before_bars = refs
                .iter()
                .map(|&bar_ref| {
                    (
                        bar_ref,
                        before.tracks[bar_ref.track].bars[bar_ref.bar].clone(),
                    )
                })
                .collect();
            let after_bars = refs
                .iter()
                .map(|&bar_ref| {
                    (
                        bar_ref,
                        after.tracks[bar_ref.track].bars[bar_ref.bar].clone(),
                    )
                })
                .collect();
            (Patch::Bars(before_bars), Patch::Bars(after_bars))
        }
        Touched::AllBars => (
            Patch::Song(Box::new(before.clone())),
            Patch::Song(Box::new(after.clone())),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BarRef, ClearRange, Command, Fraction, Fret, Note, NoteInput, NotePosition, NoteValue,
        SetNote, SetTie, StepError, Touched, WriteBeat, new_document_song, sample_song,
    };

    fn at(bar: u32, pos: Fraction) -> BeatPosition {
        BeatPosition {
            track: 1,
            bar,
            voice: 1,
            pos,
        }
    }

    fn note_pos(bar: u32, pos: Fraction, string: u8) -> NotePosition {
        NotePosition {
            beat: at(bar, pos),
            string,
        }
    }

    fn write_beat(bar: u32, pos: Fraction, fret: u8) -> Command {
        Command::WriteBeat(WriteBeat {
            at: at(bar, pos),
            value: NoteValue::plain(4),
            notes: vec![NoteInput { string: 1, fret }],
        })
    }

    #[test]
    fn history_revisions_undo_redo_and_truncation() {
        let sample = sample_song();
        let mut doc = Document::new(sample.clone());
        assert_eq!(doc.revision(), 0);
        assert!(doc.history().is_empty());
        assert!(!doc.can_undo());
        assert!(!doc.can_redo());
        assert_eq!(doc.undo().unwrap_err(), HistoryError::NothingToUndo);
        assert_eq!(doc.redo().unwrap_err(), HistoryError::NothingToRedo);

        let command = Command::SetNote(SetNote {
            at: note_pos(1, Fraction::ZERO, 5),
            fret: 12,
        });
        let outcome = doc.apply(Author::User, "Set fret 12", &command).unwrap();
        assert_eq!(outcome.revision, 1);
        assert!(outcome.changed);
        assert_eq!(
            outcome.touched,
            Touched::Bars(vec![BarRef { track: 0, bar: 0 }])
        );
        let history = doc.history();
        assert_eq!(history.len(), 1);
        assert_eq!(
            history[0],
            StepInfo {
                revision: 1,
                author: Author::User,
                label: "Set fret 12".into(),
                touched: Touched::Bars(vec![BarRef { track: 0, bar: 0 }]),
                applied: true,
            }
        );
        assert!(doc.can_undo());
        assert!(!doc.can_redo());

        let outcome = doc.undo().unwrap();
        assert_eq!(outcome.revision, 2);
        assert!(outcome.changed);
        assert_eq!(outcome.touched, history[0].touched);
        assert!(outcome.created.is_empty());
        assert!(outcome.replaced.is_empty());
        assert_eq!(doc.revision(), 2);
        assert_eq!(doc.song(), &sample);
        assert!(!doc.can_undo());
        assert!(doc.can_redo());
        assert!(!doc.history()[0].applied);

        let outcome = doc.redo().unwrap();
        assert_eq!(outcome.revision, 3);
        assert!(outcome.changed);
        assert_eq!(doc.revision(), 3);
        assert_ne!(doc.song(), &sample);
        assert!(doc.can_undo());
        assert!(!doc.can_redo());
        assert!(doc.history()[0].applied);

        doc.undo().unwrap();
        assert!(doc.can_redo());
        let outcome = doc
            .apply(
                Author::User,
                "Set fret 7",
                &Command::SetNote(SetNote {
                    at: note_pos(1, Fraction::ZERO, 5),
                    fret: 7,
                }),
            )
            .unwrap();
        assert_eq!(outcome.revision, 5);
        assert_eq!(doc.history().len(), 1);
        assert!(!doc.can_redo());
        assert_eq!(doc.history()[0].revision, 5);
        assert_eq!(doc.history()[0].label, "Set fret 7");
        assert!(doc.history()[0].applied);
    }

    #[test]
    fn unchanged_command_creates_no_step_or_revision() {
        let mut doc = Document::new(sample_song());
        let outcome = doc
            .apply(
                Author::User,
                "Untie",
                &Command::SetTie(SetTie {
                    at: note_pos(1, Fraction::ZERO, 5),
                    tied: false,
                }),
            )
            .unwrap();
        assert!(!outcome.changed);
        assert_eq!(outcome.revision, 0);
        assert_eq!(outcome.touched, Touched::Bars(vec![]));
        assert!(outcome.warnings.is_empty());
        assert_eq!(doc.revision(), 0);
        assert!(doc.history().is_empty());
    }

    #[test]
    fn apply_all_is_atomic_and_commits_one_step() {
        let sample = sample_song();
        let mut doc = Document::new(sample.clone());
        let first = write_beat(1, Fraction::ZERO, 0);
        let second = write_beat(2, Fraction::ZERO, 1);
        let bad = write_beat(9, Fraction::ZERO, 0);
        let error = doc
            .apply_all(Author::User, "Batch", &[first.clone(), bad])
            .unwrap_err();
        assert_eq!(
            error,
            StepError {
                index: 1,
                tool: "write_beat",
                error: CommandError::NoBar { bar: 9, bars: 8 },
            }
        );
        assert_eq!(doc.song(), &sample);
        assert_eq!(doc.revision(), 0);
        assert!(doc.history().is_empty());

        let outcome = doc
            .apply_all(Author::User, "Batch", &[first, second])
            .unwrap();
        assert_eq!(outcome.revision, 1);
        assert!(outcome.changed);
        assert_eq!(
            outcome.created,
            vec![at(1, Fraction::ZERO), at(2, Fraction::ZERO)]
        );
        assert_eq!(doc.history().len(), 1);
        assert_eq!(doc.history()[0].label, "Batch");
    }

    #[test]
    fn amend_last_folds_two_digit_frets_and_removes_reverted_steps() {
        let mut doc = Document::new(new_document_song());
        let first = write_beat(1, Fraction::ZERO, 1);
        let outcome = doc.apply(Author::User, "Write fret 1", &first).unwrap();
        assert_eq!(outcome.revision, 1);
        assert_eq!(doc.history().len(), 1);

        let second = Command::SetNote(SetNote {
            at: note_pos(1, Fraction::ZERO, 1),
            fret: 10,
        });
        let outcome = doc
            .amend_last(Author::User, "Write fret 10", &second)
            .unwrap();
        assert_eq!(outcome.revision, 2);
        assert!(outcome.changed);
        assert_eq!(doc.revision(), 2);
        assert_eq!(doc.history().len(), 1);
        assert_eq!(doc.history()[0].revision, 2);
        assert_eq!(doc.history()[0].label, "Write fret 10");
        let beat = &doc.song().tracks[0].bars[0].voices[0].beats[0];
        assert_eq!(
            beat.content.notes().next().unwrap(),
            Note::new(1, Fret::Number(10))
        );
        let outcome = doc.undo().unwrap();
        assert_eq!(outcome.revision, 3);
        assert_eq!(doc.revision(), 3);
        assert_eq!(doc.song(), &new_document_song());

        let mut doc = Document::new(new_document_song());
        doc.apply(Author::User, "Write fret 1", &first).unwrap();
        let outcome = doc
            .amend_last(
                Author::User,
                "Clear",
                &Command::ClearRange(ClearRange {
                    track: 1,
                    voice: 1,
                    first_bar: 1,
                    last_bar: 1,
                }),
            )
            .unwrap();
        assert_eq!(outcome.revision, 2);
        assert!(outcome.changed);
        assert_eq!(doc.song(), &new_document_song());
        assert!(doc.history().is_empty());
        assert!(!doc.can_undo());
        assert_eq!(doc.undo().unwrap_err(), HistoryError::NothingToUndo);
    }
}
