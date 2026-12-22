//! The draft of the barre lens: the fret the finger lies on, and whether it covers all the
//! strings. A new barre starts where the notes of the beats suggest.

use crate::{
    Barre, BarreFret, ClearMark, Command, LensDraft, LensKey, LensTargets, MAX_FRET, Mark,
    MarkKind, SetMark,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BarreDraft {
    targets: LensTargets,
    barre: Barre,
    /// The last key was a digit, so the next one may extend the fret.
    typing: bool,
    /// The user picked a fret or a kind.
    picked: bool,
}

impl BarreDraft {
    /// None without a beat.
    pub fn open(targets: LensTargets) -> Option<Self> {
        let written = targets.beat()?.beat.marks.barre;
        let beats = targets.beats.iter().map(|target| &target.beat);
        let barre = written.unwrap_or_else(|| Barre::suggested(beats));
        Some(Self {
            targets,
            barre,
            typing: false,
            picked: false,
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn barre(&self) -> Barre {
        self.barre
    }

    pub fn pick_fret(&mut self, fret: u8) -> bool {
        let Some(fret) = BarreFret::new(fret) else {
            return false;
        };
        self.barre.fret = fret;
        self.typing = false;
        self.picked = true;
        true
    }

    pub fn pick_half(&mut self, half: bool) {
        self.barre.half = half;
        self.picked = true;
    }

    /// A digit starts a new fret, or makes two digits with the one just typed.
    fn type_digit(&mut self, digit: u8) {
        let two = (self.typing)
            .then(|| self.barre.fret.get() * 10 + digit)
            .filter(|&fret| fret <= MAX_FRET);
        if self.pick_fret(two.unwrap_or(digit)) {
            self.typing = two.is_none();
        }
    }

    fn step(&mut self, up: bool) {
        let fret = self.barre.fret.get();
        let next = if up {
            fret % MAX_FRET + 1
        } else {
            (fret + MAX_FRET - 2) % MAX_FRET + 1
        };
        self.pick_fret(next);
    }

    /// True when the staff shows a barre over one of the beats.
    fn marked(&self) -> bool {
        let mut beats = self.targets.beats.iter();
        beats.any(|target| target.staff_barre.is_some())
    }
}

impl LensDraft for BarreDraft {
    fn label(&self) -> &'static str {
        "Barre"
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Right | LensKey::Up => self.step(true),
            LensKey::Left | LensKey::Down => self.step(false),
            LensKey::Tab | LensKey::BackTab => self.pick_half(!self.barre.half),
            LensKey::Char('h') => self.pick_half(true),
            LensKey::Char('f') => self.pick_half(false),
            LensKey::Char(typed) => {
                let Some(digit) = typed.to_digit(10) else {
                    return false;
                };
                self.type_digit(u8::try_from(digit).expect("a digit"));
            }
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        let written = self
            .targets
            .beats
            .iter()
            .all(|target| target.beat.marks.barre == Some(self.barre));
        // Unpicked, beats that all have a barre keep theirs.
        let kept = !self.picked
            && self
                .targets
                .beats
                .iter()
                .all(|target| target.beat.marks.barre.is_some());
        let Some(first) = self.targets.beats.first().filter(|_| !written && !kept) else {
            return Vec::new();
        };
        vec![Command::SetMark(SetMark {
            at: first.at,
            to: self.targets.selection_end(),
            mark: Mark::Barre {
                fret: self.barre.fret,
                half: self.barre.half,
            },
        })]
    }

    fn removal(&self) -> Vec<Command> {
        let Some(first) = self.targets.beats.first().filter(|_| self.marked()) else {
            return Vec::new();
        };
        vec![Command::ClearMark(ClearMark {
            at: first.at,
            to: self.targets.selection_end(),
            kind: MarkKind::Barre,
        })]
    }

    fn edited(&self) -> bool {
        self.picked
    }

    fn retarget(&mut self, targets: LensTargets) {
        self.targets = targets;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fraction;
    use crate::lens::test_song::{second_voice_mark, session_after, session_at, song_after};
    use serde_json::json;

    #[test]
    fn typed_digits_set_the_fret_and_h_makes_it_half() {
        // Bar 6 beat 2: the half note on string 2.
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        let mut draft = BarreDraft::open(targets).expect("a beat");
        assert_eq!(draft.barre().label(), "½C X");
        assert!(draft.press(LensKey::Char('1')));
        assert!(draft.press(LensKey::Char('2')));
        assert!(draft.press(LensKey::Char('f')));
        assert_eq!(draft.barre().label(), "C XII");
        let song = song_after(&draft.commands());
        let marks = &song.tracks[0].bars[5].voices[0].beats[1].marks;
        assert_eq!(marks.barre, Some(draft.barre()));
        assert!(draft.press(LensKey::Char('3')));
        assert_eq!(draft.barre().fret.get(), 3);
    }

    #[test]
    fn a_barre_on_the_cursor_beat_extends_over_the_selection() {
        let marked = json!({"tool": "set_mark", "bar": 1, "pos": "0",
                            "mark": {"type": "barre", "fret": 7}});
        let mut session = session_after(&[marked], 0, Fraction::ZERO);
        let focus = session.cursor();
        session.select_range(session.cursor_at(0, 1, None), focus);
        let draft = BarreDraft::open(LensTargets::of(&session)).expect("a beat");
        let commands = draft.commands();
        assert!(
            matches!(commands.as_slice(), [Command::SetMark(set)] if set.to.is_some()),
            "{commands:?}"
        );
    }

    #[test]
    fn remove_takes_the_barre_of_the_other_voice() {
        let commands = second_voice_mark(json!({"type": "barre", "fret": 7}));
        let session = session_after(&commands, 0, Fraction::ZERO);
        let draft = BarreDraft::open(LensTargets::of(&session)).expect("a beat");
        let mut song = session.document().song().clone();
        for command in draft.removal() {
            crate::execute(&mut song, &command).expect("a lens writes valid commands");
        }
        assert_eq!(song.tracks[0].bars[0].barre_at(Fraction::ZERO), None);
    }
}
