//! What happens next when an action would throw away the open song's unsaved changes.

use std::path::PathBuf;

/// An action that leaves the open song.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Pending {
    NewSong,
    /// Ask which file to open.
    Browse,
    OpenFile(PathBuf),
    CloseWindow,
    Quit,
}

/// The user's answer to "Save changes?".
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Answer {
    Save,
    Discard,
    Cancel,
}

/// What the shell does now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Step {
    /// Show the "Save changes?" question.
    Ask,
    /// Write the song, then report the result with `saved`.
    Save,
    Run(Pending),
    Stay,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum UnsavedGuard {
    #[default]
    Idle,
    Asking(Pending),
    Saving(Pending),
    /// The user settled a close or quit; the close and quit hooks that follow pass.
    Leaving,
}

impl UnsavedGuard {
    pub fn is_asking(&self) -> bool {
        matches!(self, Self::Asking(_))
    }

    /// `action` was asked for; `dirty` says whether the song has unsaved changes. A newer
    /// action takes the place of one that still waits for an answer.
    pub fn request(&mut self, action: Pending, dirty: bool) -> Step {
        match self {
            Self::Saving(_) => Step::Stay,
            Self::Leaving => Step::Run(action),
            Self::Idle | Self::Asking(_) if dirty => {
                *self = Self::Asking(action);
                Step::Ask
            }
            Self::Idle | Self::Asking(_) => {
                *self = Self::Idle;
                Step::Run(action)
            }
        }
    }

    pub fn answer(&mut self, answer: Answer) -> Step {
        let Self::Asking(action) = self else {
            return Step::Stay;
        };
        let action = action.clone();
        match answer {
            Answer::Save => {
                *self = Self::Saving(action);
                Step::Save
            }
            Answer::Discard => Step::Run(self.proceed(action)),
            Answer::Cancel => {
                *self = Self::Idle;
                Step::Stay
            }
        }
    }

    /// The save the answer asked for ended. Only a success continues the waiting action.
    pub fn saved(&mut self, success: bool) -> Option<Pending> {
        let Self::Saving(action) = self else {
            return None;
        };
        let action = action.clone();
        if success {
            Some(self.proceed(action))
        } else {
            *self = Self::Idle;
            None
        }
    }

    fn proceed(&mut self, action: Pending) -> Pending {
        *self = match action {
            Pending::CloseWindow | Pending::Quit => Self::Leaving,
            Pending::NewSong | Pending::Browse | Pending::OpenFile(_) => Self::Idle,
        };
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asking(action: Pending) -> UnsavedGuard {
        let mut guard = UnsavedGuard::default();
        assert_eq!(guard.request(action, true), Step::Ask);
        guard
    }

    #[test]
    fn a_clean_song_runs_the_action_at_once() {
        let mut guard = UnsavedGuard::default();
        assert_eq!(
            guard.request(Pending::NewSong, false),
            Step::Run(Pending::NewSong)
        );
        assert_eq!(guard, UnsavedGuard::Idle);
    }

    #[test]
    fn save_continues_once_and_only_after_success() {
        let mut guard = asking(Pending::Browse);
        assert_eq!(guard.answer(Answer::Save), Step::Save);
        assert_eq!(guard.request(Pending::NewSong, true), Step::Stay);
        assert_eq!(guard.saved(true), Some(Pending::Browse));
        assert_eq!(guard.saved(true), None);

        let mut guard = asking(Pending::Browse);
        guard.answer(Answer::Save);
        assert_eq!(guard.saved(false), None);
        assert_eq!(guard, UnsavedGuard::Idle);
    }

    #[test]
    fn cancel_drops_the_action() {
        let mut guard = asking(Pending::Quit);
        assert_eq!(guard.answer(Answer::Cancel), Step::Stay);
        assert_eq!(guard.answer(Answer::Discard), Step::Stay);
        assert_eq!(guard.request(Pending::Quit, true), Step::Ask);
    }

    #[test]
    fn a_settled_quit_is_not_asked_again() {
        for action in [Pending::Quit, Pending::CloseWindow] {
            let mut guard = asking(action.clone());
            assert_eq!(guard.answer(Answer::Discard), Step::Run(action));
            assert_eq!(guard.request(Pending::Quit, true), Step::Run(Pending::Quit));
        }
    }

    #[test]
    fn discarding_for_another_song_keeps_guarding_the_next_one() {
        let mut guard = asking(Pending::NewSong);
        assert_eq!(guard.answer(Answer::Discard), Step::Run(Pending::NewSong));
        assert_eq!(guard.request(Pending::Quit, true), Step::Ask);
    }

    #[test]
    fn the_newest_action_is_the_one_answered() {
        let mut guard = asking(Pending::NewSong);
        assert_eq!(guard.request(Pending::Quit, true), Step::Ask);
        assert_eq!(guard.answer(Answer::Discard), Step::Run(Pending::Quit));
    }
}
