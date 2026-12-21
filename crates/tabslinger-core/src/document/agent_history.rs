//! Agent undo and redo as new history entries.

use super::{Document, undone_in};
use crate::{Author, Outcome, Revision, StepInfo, StepKind, Touched};

/// What an agent undo or redo did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistoryOutcome {
    pub outcome: Outcome,
    /// The edit undone or redone.
    pub target: Revision,
    /// Label of the new entry: "Undo <target label>" or "Redo <target label>".
    pub label: String,
}

/// Why an agent undo or redo did nothing.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum AgentHistoryError {
    #[error("There is no agent edit to undo.")]
    NothingToUndo,
    #[error("There is no undone agent edit to redo.")]
    NothingToRedo,
    #[error("Revision {revision} is not an applied step in the history.")]
    UnknownStep { revision: Revision, redo: bool },
    #[error("Revision {revision} is a user step; the agent can only undo and redo its own edits.")]
    UserStep { revision: Revision, redo: bool },
    #[error("Revision {revision} is an undo or redo entry; pass the revision of the edit itself.")]
    NotAnEdit { revision: Revision, redo: bool },
    #[error("Revision {revision} is already undone; use redo.")]
    AlreadyUndone { revision: Revision },
    #[error("Revision {revision} is not undone; there is nothing to redo.")]
    NotUndone { revision: Revision },
    #[error("Revision {} ({}: {}) changed the same bars after revision {target}. Nothing changed.",
            later.revision, later.author, later.label)]
    Conflict { target: Revision, later: StepInfo },
}

impl AgentHistoryError {
    /// "nothing_to_undo" (NothingToUndo, AlreadyUndone, and the others with redo == false),
    /// "nothing_to_redo" (NothingToRedo, NotUndone, and the others with redo == true),
    /// "conflict".
    pub fn code(&self) -> &'static str {
        match self {
            AgentHistoryError::NothingToUndo | AgentHistoryError::AlreadyUndone { .. } => {
                "nothing_to_undo"
            }
            AgentHistoryError::NothingToRedo | AgentHistoryError::NotUndone { .. } => {
                "nothing_to_redo"
            }
            AgentHistoryError::UnknownStep { redo, .. }
            | AgentHistoryError::UserStep { redo, .. }
            | AgentHistoryError::NotAnEdit { redo, .. } => {
                if *redo {
                    "nothing_to_redo"
                } else {
                    "nothing_to_undo"
                }
            }
            AgentHistoryError::Conflict { .. } => "conflict",
        }
    }
}

impl Document {
    /// Revert one agent edit by applying its before-state as a new Agent entry
    /// (kind Undo { of: target }). User steps are never touched.
    pub fn agent_undo(
        &mut self,
        target: Option<Revision>,
    ) -> Result<HistoryOutcome, AgentHistoryError> {
        let resolved = match target {
            None => {
                let applied = &self.steps[..self.applied];
                applied
                    .iter()
                    .rev()
                    .find(|step| {
                        step.author == Author::Agent
                            && matches!(step.kind, StepKind::Edit)
                            && !undone_in(applied, step.revision)
                    })
                    .map(|step| step.revision)
                    .ok_or(AgentHistoryError::NothingToUndo)?
            }
            Some(revision) => revision,
        };
        let index = self.validate_agent_target(resolved, false)?;
        let target_touched = self.steps[index].touched.clone();
        let mut anchor = index;
        for (candidate_index, step) in self.steps[..self.applied].iter().enumerate() {
            if matches!(step.kind, StepKind::Redo { of } if of == resolved) {
                anchor = candidate_index;
            }
        }
        if let Some(error) = self.first_conflict(resolved, &target_touched, anchor) {
            return Err(error);
        }
        let before = self.steps[index].before.clone();
        let label = format!("Undo {}", self.steps[index].label);
        let mut working = self.song.clone();
        before.apply(&mut working);
        let outcome = self.commit(
            Author::Agent,
            &label,
            working,
            Vec::new(),
            Vec::new(),
            StepKind::Undo { of: resolved },
        );
        Ok(HistoryOutcome {
            outcome,
            target: resolved,
            label,
        })
    }

    /// Re-apply an agent-undone edit as a new Agent entry (kind Redo { of: target }).
    pub fn agent_redo(
        &mut self,
        target: Option<Revision>,
    ) -> Result<HistoryOutcome, AgentHistoryError> {
        let resolved = match target {
            None => {
                let applied = &self.steps[..self.applied];
                applied
                    .iter()
                    .rev()
                    .find_map(|step| match step.kind {
                        StepKind::Undo { of }
                            if undone_in(applied, of)
                                && applied.iter().any(|candidate| candidate.revision == of) =>
                        {
                            Some(of)
                        }
                        _ => None,
                    })
                    .ok_or(AgentHistoryError::NothingToRedo)?
            }
            Some(revision) => revision,
        };
        let index = self.validate_agent_target(resolved, true)?;
        let target_touched = self.steps[index].touched.clone();
        let mut anchor = index;
        for (candidate_index, step) in self.steps[..self.applied].iter().enumerate() {
            if matches!(step.kind, StepKind::Undo { of } if of == resolved) {
                anchor = candidate_index;
            }
        }
        if let Some(error) = self.first_conflict(resolved, &target_touched, anchor) {
            return Err(error);
        }
        let after = self.steps[index].after.clone();
        let label = format!("Redo {}", self.steps[index].label);
        let mut working = self.song.clone();
        after.apply(&mut working);
        let outcome = self.commit(
            Author::Agent,
            &label,
            working,
            Vec::new(),
            Vec::new(),
            StepKind::Redo { of: resolved },
        );
        Ok(HistoryOutcome {
            outcome,
            target: resolved,
            label,
        })
    }

    fn applied_index(&self, revision: Revision) -> Option<usize> {
        self.steps[..self.applied]
            .iter()
            .position(|step| step.revision == revision)
    }

    fn validate_agent_target(
        &self,
        revision: Revision,
        redo: bool,
    ) -> Result<usize, AgentHistoryError> {
        let Some(index) = self.applied_index(revision) else {
            return Err(AgentHistoryError::UnknownStep { revision, redo });
        };
        let step = &self.steps[index];
        if step.author == Author::User {
            return Err(AgentHistoryError::UserStep { revision, redo });
        }
        if !matches!(step.kind, StepKind::Edit) {
            return Err(AgentHistoryError::NotAnEdit { revision, redo });
        }
        let undone = undone_in(&self.steps[..self.applied], revision);
        if redo && !undone {
            return Err(AgentHistoryError::NotUndone { revision });
        }
        if !redo && undone {
            return Err(AgentHistoryError::AlreadyUndone { revision });
        }
        Ok(index)
    }

    fn first_conflict(
        &self,
        target: Revision,
        target_touched: &Touched,
        anchor: usize,
    ) -> Option<AgentHistoryError> {
        for index in (anchor + 1)..self.applied {
            if self.steps[index].touched.overlaps(target_touched) {
                return Some(AgentHistoryError::Conflict {
                    target,
                    later: self.step_info(index),
                });
            }
        }
        None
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
}
