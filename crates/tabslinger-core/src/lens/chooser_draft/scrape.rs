//! The pick scrape of the chooser: it writes its muted note where there is none.

use super::{ChooserDraft, ChooserValue};
use crate::{
    ClearTechnique, Command, Fret, LensTargets, NoteMarks, NotePosition, SetNote, SetTechnique,
    TargetNote, Technique, TechniqueKind,
};

/// The note the chooser shows: on a selection the first wound one.
pub(super) fn written(targets: &LensTargets) -> Option<&TargetNote> {
    targets.notes.iter().find(|target| {
        target.note.string >= NoteMarks::FIRST_WOUND_STRING
            && (targets.selection || target.note.string == targets.cursor_string())
    })
}

impl ChooserDraft {
    /// Where the scrape goes: the wound notes of a selection, else the cursor's string, with
    /// its note if it has one.
    fn scraped(&self) -> Vec<(NotePosition, Option<&TargetNote>)> {
        let at = |target: &TargetNote| NotePosition {
            beat: target.at,
            string: target.note.string,
        };
        if self.targets.selection {
            return self
                .targets
                .notes
                .iter()
                .filter(|target| target.note.string >= NoteMarks::FIRST_WOUND_STRING)
                .map(|target| (at(target), Some(target)))
                .collect();
        }
        let string = self.targets.cursor_string();
        let Some(beat) = self.targets.beat() else {
            return Vec::new();
        };
        let at = NotePosition {
            beat: beat.at,
            string,
        };
        let note = self.targets.notes.iter().find(|t| t.note.string == string);
        (string >= NoteMarks::FIRST_WOUND_STRING)
            .then_some((at, note))
            .into_iter()
            .collect()
    }

    pub(super) fn set_scrape(&self) -> Vec<Command> {
        let ChooserValue::Scrape(direction) = self.chosen().value else {
            return Vec::new();
        };
        let Some(direction) = direction else {
            return self.remove_scrape();
        };
        self.scraped()
            .into_iter()
            .filter(|(_, note)| {
                note.is_none_or(|note| note.note.marks.pick_scrape != Some(direction))
            })
            .flat_map(|(at, note)| {
                let muted = note.is_some_and(|note| note.note.fret == Fret::Muted);
                let write = (!muted).then_some(Command::SetNote(SetNote {
                    at,
                    fret: Fret::Muted,
                }));
                write
                    .into_iter()
                    .chain([Command::SetTechnique(SetTechnique {
                        at: at.beat,
                        string: Some(at.string),
                        to: None,
                        technique: Technique::PickScrape { direction },
                    })])
            })
            .collect()
    }

    pub(super) fn remove_scrape(&self) -> Vec<Command> {
        self.scraped()
            .into_iter()
            .filter(|(_, note)| note.is_some_and(|note| note.note.marks.pick_scrape.is_some()))
            .map(|(at, _)| {
                Command::ClearTechnique(ClearTechnique {
                    at: at.beat,
                    string: Some(at.string),
                    to: None,
                    kind: TechniqueKind::PickScrape,
                })
            })
            .collect()
    }
}
