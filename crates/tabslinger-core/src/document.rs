//! The open song with revisions and undo/redo history.

mod agent_history;

pub use agent_history::{AgentHistoryError, HistoryOutcome};

use crate::changed_bars::BarOrigins;
use crate::history::{Patch, Step};
use crate::{
    Author, BeatPosition, Command, CommandError, FillWarning, NotePosition, PlayabilityWarning,
    Replaced, Revision, Song, StepInfo, StepKind, Touched, diff_touched, execute, fill_warnings,
    playability_warnings,
};

/// The open song, its revision and its history. Pure: no clock, no I/O.
#[derive(Clone, Debug)]
pub struct Document {
    song: Song,
    revision: Revision,
    steps: Vec<Step>,
    applied: usize,
    /// One entry per revision bump, oldest first, at most HISTORY_LIMIT: (new revision, touched).
    changes: Vec<(Revision, Touched)>,
    /// One id per track, so that a track can be followed when tracks are added or reordered.
    track_ids: Vec<u64>,
    next_track_id: u64,
}

/// A working copy of the song at one revision, with what its commands did so far.
#[derive(Clone, Debug)]
pub struct Plan {
    base: Revision,
    song: Song,
    created: Vec<BeatPosition>,
    replaced: Vec<Replaced>,
    unfit: Vec<NotePosition>,
    origins: BarOrigins,
    tracks: Vec<u32>,
}

impl Plan {
    /// The working song: later steps and batch reads see earlier steps.
    pub fn song(&self) -> &Song {
        &self.song
    }

    /// Beats and notes the commands so far wrote over.
    pub fn replaced(&self) -> &[Replaced] {
        &self.replaced
    }

    /// Run one command on the working copy. Consumes the plan: on error the copy may be
    /// partly changed, so the caller has nothing left to commit.
    pub fn run(mut self, command: &Command) -> Result<Plan, CommandError> {
        let applied = execute(&mut self.song, command)?;
        self.created.extend(applied.created);
        self.replaced.extend(applied.replaced);
        self.unfit.extend(applied.unfit);
        self.tracks.extend(applied.track);
        self.origins.follow(command);
        Ok(self)
    }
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
    /// Notes a retune could not keep at their pitch.
    pub unfit: Vec<NotePosition>,
    /// The numbers added or moved tracks got, in command order.
    pub tracks: Vec<u32>,
    /// Fill warnings for the bars whose content or meter changed, on the new song.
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
        let tracks = song.tracks.len() as u64;
        Self {
            track_ids: (0..tracks).collect(),
            next_track_id: tracks,
            song,
            revision: 0,
            steps: Vec::new(),
            applied: 0,
            changes: Vec::new(),
        }
    }

    pub fn song(&self) -> &Song {
        &self.song
    }

    /// An id per track, in track order. A track keeps its id when others are added, removed
    /// or reordered.
    pub(crate) fn track_ids(&self) -> &[u64] {
        &self.track_ids
    }

    fn follow_tracks(&mut self, origins: &BarOrigins) {
        let ids = origins.tracks().iter().map(|origin| match origin {
            Some(origin) => self.track_ids[*origin],
            None => {
                self.next_track_id += 1;
                self.next_track_id - 1
            }
        });
        self.track_ids = ids.collect();
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    /// Oldest first, including undone steps.
    pub fn history(&self) -> Vec<StepInfo> {
        (0..self.steps.len())
            .map(|index| self.step_info(index))
            .collect()
    }

    fn step_info(&self, index: usize) -> StepInfo {
        let step = &self.steps[index];
        let is_applied = index < self.applied;
        StepInfo {
            revision: step.revision,
            author: step.author,
            label: step.label.clone(),
            touched: step.touched.clone(),
            applied: is_applied,
            kind: step.kind,
            undone: is_applied
                && step.author == Author::Agent
                && matches!(step.kind, StepKind::Edit)
                && undone_in(&self.steps[..self.applied], step.revision),
        }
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
        let plan = self.plan().run(command)?;
        Ok(self.commit_plan(author, label, plan))
    }

    /// Commands in order on one working copy (each sees the earlier ones), committed as one
    /// step; the first error drops the copy. This is M4's `batch` and `dry_run` base.
    pub fn apply_all(
        &mut self,
        author: Author,
        label: &str,
        commands: &[Command],
    ) -> Result<Outcome, StepError> {
        let mut plan = self.plan();
        for (index, command) in commands.iter().enumerate() {
            match plan.run(command) {
                Ok(next) => plan = next,
                Err(error) => {
                    return Err(StepError {
                        index,
                        tool: command.tool(),
                        error,
                    });
                }
            }
        }
        Ok(self.commit_plan(author, label, plan))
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
                unfit: applied.unfit,
                tracks: applied.track.into_iter().collect(),
                warnings: Vec::new(),
            });
        }
        let step = self.steps.last().expect("foldable step exists");
        let before_patch = step.before.clone();
        let old_touched = step.touched.clone();
        let old_kind = step.kind;
        let origins = BarOrigins::unmoved(&working);
        let warnings = fill_warnings(&working, &origins.changed(&self.song, &working));
        let mut base = self.song.clone();
        before_patch.apply(&mut base);
        if working == base {
            self.song = working;
            self.revision += 1;
            self.record_change(&old_touched);
            self.steps.pop();
            self.applied -= 1;
            let revision = self.revision;
            return Ok(Outcome {
                revision,
                changed: true,
                touched: old_touched,
                created: applied.created,
                replaced: applied.replaced,
                unfit: applied.unfit,
                tracks: applied.track.into_iter().collect(),
                warnings,
            });
        }
        let touched = diff_touched(&base, &working);
        let (before, after) = patches_for(&base, &working, &touched);
        self.revision += 1;
        self.record_change(&touched);
        let revision = self.revision;
        let replacement = Step {
            revision,
            author,
            label: label.to_string(),
            touched: touched.clone(),
            before,
            after,
            origins,
            kind: old_kind,
        };
        if let Some(slot) = self.steps.last_mut() {
            *slot = replacement;
        }
        self.song = working;
        Ok(Outcome {
            revision,
            changed: true,
            touched,
            created: applied.created,
            replaced: applied.replaced,
            unfit: applied.unfit,
            tracks: applied.track.into_iter().collect(),
            warnings,
        })
    }

    /// Take back the newest `count` applied steps and, as one step, run the command that
    /// `command_for` picks for the song before them. On error nothing changes.
    pub(crate) fn replace_newest(
        &mut self,
        count: usize,
        author: Author,
        label: &str,
        command_for: impl FnOnce(&Song) -> Command,
    ) -> Result<Outcome, CommandError> {
        let kept = self.applied - count;
        let taken_back = &self.steps[kept..self.applied];
        let touched = taken_back
            .iter()
            .fold(Touched::Bars(Vec::new()), |touched, step| {
                touched.union(&step.touched)
            });
        let mut base = self.song.clone();
        for step in taken_back.iter().rev() {
            step.before.apply(&mut base);
        }
        let command = command_for(&base);
        let current = std::mem::replace(&mut self.song, base);
        let plan = self.plan().run(&command);
        let mut plan = match plan {
            Ok(plan) => plan,
            Err(error) => {
                self.song = current;
                return Err(error);
            }
        };
        if count > 0 {
            self.steps.truncate(kept);
            self.applied = kept;
            self.revision += 1;
            self.record_change(&touched);
            plan.base = self.revision;
        }
        let mut outcome = self.commit_plan(author, label, plan);
        if count > 0 {
            outcome.changed = true;
            outcome.touched = outcome.touched.union(&touched);
        }
        Ok(outcome)
    }

    /// Step back over the newest applied step, whoever made it. Revision + 1.
    pub fn undo(&mut self) -> Result<Outcome, HistoryError> {
        if self.applied == 0 {
            return Err(HistoryError::NothingToUndo);
        }
        let index = self.applied - 1;
        let step = &self.steps[index];
        let before = step.before.clone();
        let origins = step.origins.clone();
        let touched = step.touched.clone();
        let edited = self.song.clone();
        before.apply(&mut self.song);
        let origins = origins.inverted(&self.song);
        self.follow_tracks(&origins);
        self.applied = index;
        self.revision += 1;
        self.record_change(&touched);
        let revision = self.revision;
        let warnings = fill_warnings(&self.song, &origins.changed(&edited, &self.song));
        Ok(Outcome {
            revision,
            changed: true,
            touched,
            created: Vec::new(),
            replaced: Vec::new(),
            unfit: Vec::new(),
            tracks: Vec::new(),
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
        let origins = step.origins.clone();
        let touched = step.touched.clone();
        let previous = self.song.clone();
        after.apply(&mut self.song);
        self.follow_tracks(&origins);
        self.applied = index + 1;
        self.revision += 1;
        self.record_change(&touched);
        let revision = self.revision;
        let warnings = fill_warnings(&self.song, &origins.changed(&previous, &self.song));
        Ok(Outcome {
            revision,
            changed: true,
            touched,
            created: Vec::new(),
            replaced: Vec::new(),
            unfit: Vec::new(),
            tracks: Vec::new(),
            warnings,
        })
    }

    /// Bars changed after `revision` up to now. `Bars(vec![])` when `revision` is current;
    /// `AllBars` when `revision` is ahead of the document or older than the log.
    pub fn changed_since(&self, revision: Revision) -> Touched {
        if revision == self.revision {
            return Touched::Bars(Vec::new());
        }
        if revision > self.revision {
            return Touched::AllBars;
        }
        let Some((first, _)) = self.changes.first() else {
            return Touched::AllBars;
        };
        if *first > revision.saturating_add(1) {
            return Touched::AllBars;
        }
        self.changes
            .iter()
            .filter(|(logged, _)| *logged > revision)
            .fold(Touched::Bars(Vec::new()), |acc, (_, touched)| {
                acc.union(touched)
            })
    }

    /// A working copy at the current revision.
    pub fn plan(&self) -> Plan {
        Plan {
            base: self.revision,
            song: self.song.clone(),
            created: Vec::new(),
            replaced: Vec::new(),
            unfit: Vec::new(),
            origins: BarOrigins::unmoved(&self.song),
            tracks: Vec::new(),
        }
    }

    /// What `commit_plan` would return, without changing anything: `revision` is the current
    /// one, `changed` tells whether the song differs, warnings are fill warnings of the changed
    /// bars on the working song. Used for `dry_run` and `require_complete`.
    pub fn preview(&self, plan: &Plan) -> Outcome {
        if plan.song == self.song {
            return Outcome {
                revision: self.revision,
                changed: false,
                touched: Touched::Bars(Vec::new()),
                created: plan.created.clone(),
                replaced: plan.replaced.clone(),
                unfit: plan.unfit.clone(),
                tracks: plan.tracks.clone(),
                warnings: Vec::new(),
            };
        }
        let touched = touched_by(&self.song, &plan.song, &plan.origins);
        let warnings = fill_warnings(&plan.song, &plan.origins.changed(&self.song, &plan.song));
        Outcome {
            revision: self.revision,
            changed: true,
            touched,
            created: plan.created.clone(),
            replaced: plan.replaced.clone(),
            unfit: plan.unfit.clone(),
            tracks: plan.tracks.clone(),
            warnings,
        }
    }

    /// Playability warnings for the bars `plan` changes, on the working song. Call before the
    /// plan is committed.
    pub fn playability_of(&self, plan: &Plan) -> Vec<PlayabilityWarning> {
        if plan.song == self.song {
            return Vec::new();
        }
        playability_warnings(&plan.song, &plan.origins.changed(&self.song, &plan.song))
    }

    /// Commit the plan as one step of kind `Edit` (no step and no bump when unchanged).
    /// Panics when `plan` was made at another revision.
    pub fn commit_plan(&mut self, author: Author, label: &str, plan: Plan) -> Outcome {
        assert!(
            plan.base == self.revision,
            "plan was made at another revision"
        );
        self.commit(author, label, plan, StepKind::Edit)
    }

    fn record_change(&mut self, touched: &Touched) {
        self.changes.push((self.revision, touched.clone()));
        if self.changes.len() > Self::HISTORY_LIMIT {
            let excess = self.changes.len() - Self::HISTORY_LIMIT;
            self.changes.drain(..excess);
        }
    }

    fn commit(&mut self, author: Author, label: &str, plan: Plan, kind: StepKind) -> Outcome {
        let Plan {
            song: working,
            created,
            replaced,
            unfit,
            origins,
            tracks,
            ..
        } = plan;
        if working == self.song {
            return Outcome {
                revision: self.revision,
                changed: false,
                touched: Touched::Bars(Vec::new()),
                created,
                replaced,
                unfit,
                tracks,
                warnings: Vec::new(),
            };
        }
        let touched = touched_by(&self.song, &working, &origins);
        self.follow_tracks(&origins);
        let (before, after) = patches_for(&self.song, &working, &touched);
        let warnings = fill_warnings(&working, &origins.changed(&self.song, &working));
        self.revision += 1;
        let revision = self.revision;
        self.record_change(&touched);
        let step = Step {
            revision,
            author,
            label: label.to_string(),
            touched: touched.clone(),
            before,
            after,
            origins,
            kind,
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
        Outcome {
            revision,
            changed: true,
            touched,
            created,
            replaced,
            unfit,
            tracks,
            warnings,
        }
    }
}

/// The bars a change affects for history: all of them when tracks were added, removed or
/// reordered, else those that differ.
fn touched_by(before: &Song, after: &Song, origins: &BarOrigins) -> Touched {
    if origins.tracks_moved(before.tracks.len()) {
        Touched::AllBars
    } else {
        diff_touched(before, after)
    }
}

fn undone_in(applied: &[Step], revision: Revision) -> bool {
    applied
        .iter()
        .rev()
        .find_map(|step| match step.kind {
            StepKind::Undo { of } if of == revision => Some(true),
            StepKind::Redo { of } if of == revision => Some(false),
            _ => None,
        })
        .unwrap_or(false)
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
        SetNote, SetTie, StepError, StepKind, Touched, WriteBeat, new_document_song, sample_song,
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
            notes: vec![NoteInput {
                string: 1,
                fret: Fret::Number(fret),
            }],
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
            fret: Fret::Number(12),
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
                kind: StepKind::Edit,
                undone: false,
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
                    fret: Fret::Number(7),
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
    fn agent_undo_redo_conflicts_and_changed_since() {
        let mut doc = Document::new(new_document_song());
        let wb = |bar: u32, fret: u8| write_beat(bar, Fraction::ZERO, fret);

        assert_eq!(
            doc.apply(Author::Agent, "a1", &wb(1, 1)).unwrap().revision,
            1
        );
        assert_eq!(
            doc.apply(Author::User, "u1", &wb(2, 2)).unwrap().revision,
            2
        );

        let result = doc.agent_undo(None).unwrap();
        assert_eq!(result.target, 1);
        assert_eq!(result.label, "Undo a1");
        assert_eq!(result.outcome.revision, 3);
        assert_eq!(
            doc.song().tracks[0].bars[0],
            new_document_song().tracks[0].bars[0]
        );
        let bar_two = &doc.song().tracks[0].bars[1];
        assert_eq!(
            bar_two.voices[0].beats[0]
                .content
                .notes()
                .next()
                .unwrap()
                .fret,
            crate::Fret::Number(2)
        );
        assert_eq!(doc.history()[2].kind, StepKind::Undo { of: 1 });
        assert_eq!(doc.history()[2].author, Author::Agent);
        assert!(doc.history()[0].undone);

        assert_eq!(
            doc.agent_undo(None).unwrap_err(),
            AgentHistoryError::NothingToUndo
        );
        let user_step = doc.agent_undo(Some(2)).unwrap_err();
        assert_eq!(
            user_step,
            AgentHistoryError::UserStep {
                revision: 2,
                redo: false
            }
        );
        assert_eq!(user_step.code(), "nothing_to_undo");
        assert_eq!(
            doc.agent_undo(Some(3)).unwrap_err(),
            AgentHistoryError::NotAnEdit {
                revision: 3,
                redo: false
            }
        );
        assert_eq!(
            doc.agent_undo(Some(1)).unwrap_err(),
            AgentHistoryError::AlreadyUndone { revision: 1 }
        );
        assert_eq!(
            doc.agent_undo(Some(9)).unwrap_err(),
            AgentHistoryError::UnknownStep {
                revision: 9,
                redo: false
            }
        );
        assert_eq!(doc.revision(), 3);

        let redo = doc.agent_redo(None).unwrap();
        assert_eq!(redo.target, 1);
        assert_eq!(redo.label, "Redo a1");
        assert_eq!(redo.outcome.revision, 4);
        assert_eq!(
            doc.song().tracks[0].bars[0].voices[0].beats[0]
                .content
                .notes()
                .next()
                .unwrap()
                .fret,
            crate::Fret::Number(1)
        );
        assert!(!doc.history()[0].undone);
        let not_undone = doc.agent_redo(Some(1)).unwrap_err();
        assert_eq!(not_undone, AgentHistoryError::NotUndone { revision: 1 });
        assert_eq!(not_undone.code(), "nothing_to_redo");

        let set_note = Command::SetNote(SetNote {
            at: note_pos(1, Fraction::ZERO, 1),
            fret: Fret::Number(5),
        });
        assert_eq!(
            doc.apply(Author::User, "u2", &set_note).unwrap().revision,
            5
        );
        let song_before = doc.song().clone();
        let conflict = doc.agent_undo(Some(1)).unwrap_err();
        assert_eq!(
            conflict,
            AgentHistoryError::Conflict {
                target: 1,
                later: StepInfo {
                    revision: 5,
                    author: Author::User,
                    label: "u2".into(),
                    touched: Touched::Bars(vec![BarRef { track: 0, bar: 0 }]),
                    applied: true,
                    kind: StepKind::Edit,
                    undone: false,
                },
            }
        );
        assert_eq!(conflict.code(), "conflict");
        assert_eq!(
            conflict.to_string(),
            "Revision 5 (user: u2) changed the same bars after revision 1. Nothing changed."
        );
        assert_eq!(doc.song(), &song_before);
        assert_eq!(doc.revision(), 5);

        assert_eq!(doc.undo().unwrap().revision, 6);
        let undo = doc.agent_undo(Some(1)).unwrap();
        assert_eq!(undo.target, 1);
        assert_eq!(undo.label, "Undo a1");
        assert_eq!(undo.outcome.revision, 7);
        assert_eq!(
            doc.history()
                .iter()
                .map(|step| step.revision)
                .collect::<Vec<_>>(),
            vec![1, 2, 3, 4, 7]
        );
        assert!(doc.history()[0].undone);

        assert_eq!(doc.changed_since(7), Touched::Bars(vec![]));
        assert_eq!(
            doc.changed_since(5),
            Touched::Bars(vec![BarRef { track: 0, bar: 0 }])
        );
        assert_eq!(
            doc.changed_since(1),
            Touched::Bars(vec![
                BarRef { track: 0, bar: 0 },
                BarRef { track: 0, bar: 1 }
            ])
        );
        assert_eq!(doc.changed_since(99), Touched::AllBars);
    }

    #[test]
    fn preview_and_commit_plan_work_without_changing_the_document() {
        let original = new_document_song();
        let mut doc = Document::new(original.clone());
        let plan = doc.plan().run(&write_beat(1, Fraction::ZERO, 3)).unwrap();
        let expected = Outcome {
            revision: 0,
            changed: true,
            touched: Touched::Bars(vec![BarRef { track: 0, bar: 0 }]),
            created: vec![at(1, Fraction::ZERO)],
            replaced: vec![],
            unfit: vec![],
            tracks: Vec::new(),
            warnings: vec![FillWarning {
                track: 1,
                bar: 1,
                voice: 1,
                delta: Fraction::new(-3, 4),
            }],
        };
        assert_eq!(doc.preview(&plan), expected);
        assert_eq!(doc.song(), &original);
        assert_eq!(doc.revision(), 0);
        assert!(doc.history().is_empty());

        let committed = Outcome {
            revision: 1,
            ..expected
        };
        assert_eq!(
            doc.commit_plan(Author::Agent, "write_beat", plan),
            committed
        );
        assert_eq!(doc.revision(), 1);
        assert_eq!(doc.history().len(), 1);
        assert_eq!(doc.history()[0].kind, StepKind::Edit);

        let mut empty = Document::new(new_document_song());
        let plan = empty
            .plan()
            .run(&Command::ClearRange(ClearRange {
                track: 1,
                voice: 1,
                first_bar: 1,
                last_bar: 1,
            }))
            .unwrap();
        let preview = empty.preview(&plan);
        assert!(!preview.changed);
        assert_eq!(preview.revision, 0);
        assert_eq!(preview.touched, Touched::Bars(vec![]));
        assert!(preview.warnings.is_empty());
        let outcome = empty.commit_plan(Author::Agent, "clear", plan);
        assert!(!outcome.changed);
        assert_eq!(outcome.revision, 0);
        assert!(empty.history().is_empty());
        assert_eq!(empty.revision(), 0);

        let error = empty
            .plan()
            .run(&write_beat(9, Fraction::ZERO, 0))
            .unwrap_err();
        assert_eq!(error, CommandError::NoBar { bar: 9, bars: 4 });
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
            fret: Fret::Number(10),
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

    #[test]
    fn warnings_cover_only_bars_whose_content_or_meter_changed() {
        let mut document = Document::new(new_document_song());
        let warned = |document: &mut Document, command: Command| -> Vec<u32> {
            let outcome = document.apply(Author::Agent, "edit", &command).unwrap();
            outcome.warnings.iter().map(|warning| warning.bar).collect()
        };
        let tempo = Command::SetTempo(crate::SetTempo { bar: 1, bpm: 90 });
        assert!(warned(&mut document, tempo).is_empty());
        let title = Command::SetSongInfo(crate::SetSongInfo {
            title: Some("Night".into()),
            ..Default::default()
        });
        assert!(warned(&mut document, title).is_empty());
        let insert = Command::InsertBars(crate::InsertBars { bar: 2, count: 1 });
        assert_eq!(warned(&mut document, insert), [2]);
        let delete = Command::DeleteBars(crate::DeleteBars { bar: 2, count: 1 });
        assert!(warned(&mut document, delete).is_empty());
        let undo = document.agent_undo(None).unwrap().outcome;
        assert_eq!(undo.warnings.iter().map(|w| w.bar).collect::<Vec<_>>(), [2]);
        assert!(document.undo().unwrap().warnings.is_empty());
    }

    #[test]
    fn a_batch_that_inserts_bars_still_warns_for_an_edited_bar_after_them() {
        let document = Document::new(new_document_song());
        let commands = [
            write_beat(3, Fraction::ZERO, 5),
            Command::InsertBars(crate::InsertBars { bar: 1, count: 1 }),
        ];
        let mut plan = document.plan();
        for command in &commands {
            plan = plan.run(command).unwrap();
        }
        let preview = document.preview(&plan);
        let bars: Vec<u32> = preview.warnings.iter().map(|warning| warning.bar).collect();
        assert_eq!(bars, [1, 4]);
    }
}
