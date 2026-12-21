//! Typing fret numbers, one or two digits.

use super::{Cursor, EditError, EditorSession, KeyEffect};
use crate::{Author, Command, Fret, MAX_FRET, NoteInput, Revision, SetNote, WriteBeat};

/// The fret number being typed at one spot, until another key is pressed.
#[derive(Clone, Debug)]
pub(super) struct DigitRun {
    pub(super) cursor: Cursor,
    pub(super) fret: u8,
    /// A second digit may still follow.
    extends: bool,
    /// The revision before the first digit: every later step is part of this typing.
    pub(super) start: Revision,
    pub(super) revision: Revision,
    folds: bool,
    command: Command,
}

fn command_with_fret(command: &Command, fret: u8) -> Command {
    match command {
        Command::WriteBeat(command) => {
            let mut command = command.clone();
            command
                .notes
                .first_mut()
                .expect("digit write has a note")
                .fret = Fret::Number(fret);
            Command::WriteBeat(command)
        }
        Command::SetNote(command) => Command::SetNote(SetNote {
            at: command.at,
            fret: Fret::Number(fret),
        }),
        other => other.clone(),
    }
}

impl EditorSession {
    pub(super) fn press_digit(&mut self, digit: u8) -> Result<KeyEffect, EditError> {
        if digit > 9 {
            return Ok(KeyEffect::Nothing);
        }
        self.selection = None;
        let current = self.document.revision();
        let run = self
            .digit
            .take()
            .filter(|run| run.cursor == self.cursor && run.revision == current);
        let start = run.as_ref().map_or(current, |run| run.start);
        if let Some(run) = run
            && run.extends
            && (run.fret == 1 || run.fret == 2)
        {
            let fret = 10 * run.fret + digit;
            if fret <= MAX_FRET {
                let label = format!("Write fret {fret}");
                let command = command_with_fret(&run.command, fret);
                let outcome = if run.folds {
                    self.document.amend_last(Author::User, &label, &command)?
                } else {
                    self.document.apply(Author::User, &label, &command)?
                };
                self.normalize_cursor();
                self.digit = Some(DigitRun {
                    cursor: self.cursor,
                    fret,
                    extends: false,
                    start,
                    revision: outcome.revision,
                    folds: false,
                    command,
                });
                return Ok(KeyEffect::Edited(outcome));
            }
        }
        let label = format!("Write fret {digit}");
        let command = if self.beat_index().is_some() {
            Command::SetNote(SetNote {
                at: self.cursor.note_position(),
                fret: Fret::Number(digit),
            })
        } else {
            Command::WriteBeat(WriteBeat {
                at: self.cursor.beat_position(),
                value: self.value,
                notes: vec![NoteInput {
                    string: self.cursor.string,
                    fret: Fret::Number(digit),
                }],
            })
        };
        let outcome = self.document.apply(Author::User, &label, &command)?;
        self.normalize_cursor();
        self.digit = Some(DigitRun {
            cursor: self.cursor,
            fret: digit,
            extends: true,
            start,
            revision: outcome.revision,
            folds: outcome.changed,
            command,
        });
        Ok(KeyEffect::Edited(outcome))
    }
}
