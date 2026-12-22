//! The marks of the chooser that run over the selection or go on each of its beats.

use super::{ChooserDraft, clear_mark};
use crate::{
    ClearMark, Command, Mark, MarkKind, Ottava, SetMark, Swell, TargetBeat, TrackSound, Wah,
};

impl ChooserDraft {
    /// Without a selection the sound holds from the beat on; on one it covers the selection.
    pub(super) fn set_sound(&self, sound: Option<TrackSound>) -> Vec<Command> {
        let Some(first) = self.targets.beats.first() else {
            return Vec::new();
        };
        let to = self.targets.selection_end();
        if to.is_none() && first.sound_mark == sound {
            return Vec::new();
        }
        vec![match sound {
            Some(sound) => Command::SetMark(SetMark {
                at: first.at,
                to,
                mark: Mark::Sound { sound },
            }),
            None => Command::ClearMark(ClearMark {
                at: first.at,
                to,
                kind: MarkKind::Sound,
            }),
        }]
    }

    /// An octave sign covers the selection, or the one beat.
    pub(super) fn set_octave(&self, sign: Option<Ottava>) -> Vec<Command> {
        let beats = &self.targets.beats;
        // None takes what the staff shows, whichever voice holds it.
        let written = |target: &TargetBeat| match sign {
            Some(_) => target.beat.marks.octave == sign,
            None => target.staff_octave.is_none(),
        };
        if beats.iter().all(written) {
            return Vec::new();
        }
        let Some(first) = beats.first() else {
            return Vec::new();
        };
        let to = self.targets.selection_end();
        vec![match sign {
            Some(shift) => Command::SetMark(SetMark {
                at: first.at,
                to,
                mark: Mark::Octave { shift },
            }),
            None => Command::ClearMark(ClearMark {
                at: first.at,
                to,
                kind: MarkKind::Octave,
            }),
        }]
    }

    /// A swell runs over the selection, or the one beat.
    pub(super) fn set_swell(&self, shape: Option<Swell>) -> Vec<Command> {
        let beats = &self.targets.beats;
        // None takes what the staff shows, whichever voice holds it.
        let joined = |(index, target): (usize, &TargetBeat)| {
            let marks = &target.beat.marks;
            match shape {
                Some(_) => marks.swell == shape && (index == 0 || marks.swell_joined),
                None => target.staff_swell.is_none(),
            }
        };
        if beats.iter().enumerate().all(joined) {
            return Vec::new();
        }
        let Some(first) = beats.first() else {
            return Vec::new();
        };
        let to = self.targets.selection_end();
        vec![match shape {
            Some(shape) => Command::SetMark(SetMark {
                at: first.at,
                to,
                mark: Mark::Swell { shape },
            }),
            None => Command::ClearMark(ClearMark {
                at: first.at,
                to,
                kind: MarkKind::Swell,
            }),
        }]
    }

    /// The pedal mark goes on every target beat.
    pub(super) fn set_wah(&self, pedal: Option<Wah>) -> Vec<Command> {
        self.targets
            .beats
            .iter()
            .filter(|target| match pedal {
                Some(_) => target.beat.marks.wah != pedal,
                None => target.staff_wah.is_some(),
            })
            .map(|target| match pedal {
                Some(pedal) => Command::SetMark(SetMark {
                    at: target.at,
                    to: None,
                    mark: Mark::Wah { pedal },
                }),
                None => clear_mark(target, MarkKind::Wah),
            })
            .collect()
    }
}
