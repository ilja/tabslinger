//! The draft of the slide lens: one of six slides.

use crate::{
    ClearTechnique, Command, LensDraft, LensKey, LensTargets, NoteMarks, SetTechnique, SlideIn,
    SlideOut, TargetNote, Technique, TechniqueKind,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlideChoice {
    Shift,
    Legato,
    InBelow,
    InAbove,
    OutDown,
    OutUp,
}

impl SlideChoice {
    /// In the order of the number keys.
    pub const ALL: [Self; 6] = [
        Self::Shift,
        Self::Legato,
        Self::InBelow,
        Self::InAbove,
        Self::OutDown,
        Self::OutUp,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Shift => "Shift",
            Self::Legato => "Legato",
            Self::InBelow => "In below",
            Self::InAbove => "In above",
            Self::OutDown => "Out down",
            Self::OutUp => "Out up",
        }
    }

    fn technique(self) -> Technique {
        match self {
            Self::Shift => Technique::SlideOut {
                slide: SlideOut::Shift,
            },
            Self::Legato => Technique::SlideOut {
                slide: SlideOut::Legato,
            },
            Self::InBelow => Technique::SlideIn {
                from: SlideIn::Below,
            },
            Self::InAbove => Technique::SlideIn {
                from: SlideIn::Above,
            },
            Self::OutDown => Technique::SlideOut {
                slide: SlideOut::Down,
            },
            Self::OutUp => Technique::SlideOut {
                slide: SlideOut::Up,
            },
        }
    }

    fn needs_next_note(self) -> bool {
        matches!(self, Self::Shift | Self::Legato)
    }

    /// The slide of a note's marks; the one out of it leads when it has both.
    fn of(marks: NoteMarks) -> Option<Self> {
        match (marks.slide_out, marks.slide_in) {
            (Some(SlideOut::Shift), _) => Some(Self::Shift),
            (Some(SlideOut::Legato), _) => Some(Self::Legato),
            (Some(SlideOut::Down), _) => Some(Self::OutDown),
            (Some(SlideOut::Up), _) => Some(Self::OutUp),
            (None, Some(SlideIn::Below)) => Some(Self::InBelow),
            (None, Some(SlideIn::Above)) => Some(Self::InAbove),
            (None, None) => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SlideDraft {
    targets: LensTargets,
    /// The song's slide on the shown note.
    initial: Option<SlideChoice>,
    choice: SlideChoice,
    /// The user picked or stepped a value.
    picked: bool,
}

impl SlideDraft {
    /// None without a note.
    pub fn open(targets: LensTargets) -> Option<Self> {
        let initial = SlideChoice::of(targets.note()?.note.marks);
        let mut draft = Self {
            targets,
            initial,
            choice: SlideChoice::InBelow,
            picked: false,
        };
        draft.choice = initial
            .or_else(|| {
                SlideChoice::ALL
                    .into_iter()
                    .find(|&choice| draft.blocked(choice).is_none())
            })
            .expect("a slide into a note is always possible");
        Some(draft)
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn choice(&self) -> SlideChoice {
        self.choice
    }

    /// Why `choice` cannot be picked.
    pub fn blocked(&self, choice: SlideChoice) -> Option<&'static str> {
        let possible = !choice.needs_next_note()
            || self.initial == Some(choice)
            || self.targets.notes.iter().any(|note| note.next_note);
        (!possible).then_some("No next note on this string")
    }

    pub fn pick(&mut self, choice: SlideChoice) {
        if self.blocked(choice).is_none() {
            self.choice = choice;
            self.picked = true;
        }
    }

    /// The next slide that can be picked, going around.
    fn cycle(&mut self, step: usize) {
        let count = SlideChoice::ALL.len();
        let mut index = SlideChoice::ALL
            .iter()
            .position(|&choice| choice == self.choice)
            .expect("a listed slide");
        for _ in 0..count {
            index = (index + step) % count;
            if self.blocked(SlideChoice::ALL[index]).is_none() {
                break;
            }
        }
        self.choice = SlideChoice::ALL[index];
        self.picked = true;
    }

    /// The note can take the choice and does not slide just that way already.
    fn takes(&self, note: &TargetNote) -> bool {
        let marks = note.note.marks;
        let both = marks.slide_in.is_some() && marks.slide_out.is_some();
        let has = SlideChoice::of(marks) == Some(self.choice) && !both;
        !has && (!self.choice.needs_next_note() || note.next_note)
    }
}

impl LensDraft for SlideDraft {
    fn label(&self) -> &'static str {
        "Slide"
    }

    fn press(&mut self, key: LensKey) -> bool {
        let count = SlideChoice::ALL.len();
        match key {
            LensKey::Char('s') | LensKey::Right | LensKey::Tab => self.cycle(1),
            LensKey::Left | LensKey::BackTab => self.cycle(count - 1),
            LensKey::Char(typed) => match typed.to_digit(10) {
                Some(number @ 1..=6) => self.pick(SlideChoice::ALL[number as usize - 1]),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        if !self.picked && self.initial.is_some() {
            return Vec::new();
        }
        let technique = self.choice.technique();
        let mut commands = Vec::new();
        for target in self.targets.notes.iter().filter(|note| self.takes(note)) {
            // A note slides one way: the other side goes.
            let other = match technique {
                Technique::SlideIn { .. } => {
                    target.note.marks.slide_out.map(|_| TechniqueKind::SlideOut)
                }
                _ => target.note.marks.slide_in.map(|_| TechniqueKind::SlideIn),
            };
            commands.extend(other.map(|kind| clear(target, kind)));
            commands.push(Command::SetTechnique(SetTechnique {
                at: target.at,
                string: Some(target.note.string),
                to: None,
                technique: technique.clone(),
            }));
        }
        commands
    }

    fn removal(&self) -> Vec<Command> {
        let mut commands = Vec::new();
        for target in &self.targets.notes {
            let marks = target.note.marks;
            commands.extend(
                marks
                    .slide_out
                    .map(|_| clear(target, TechniqueKind::SlideOut)),
            );
            commands.extend(
                marks
                    .slide_in
                    .map(|_| clear(target, TechniqueKind::SlideIn)),
            );
        }
        commands
    }

    fn edited(&self) -> bool {
        self.picked
    }

    fn retarget(&mut self, targets: LensTargets) {
        self.targets = targets;
    }
}

fn clear(target: &TargetNote, kind: TechniqueKind) -> Command {
    Command::ClearTechnique(ClearTechnique {
        at: target.at,
        string: Some(target.note.string),
        to: None,
        kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fraction;
    use crate::lens::test_song::{session_at, song_after};

    fn open(bar: usize, pos: Fraction, string: u8) -> SlideDraft {
        SlideDraft::open(LensTargets::of(&session_at(bar, pos, string))).expect("a note")
    }

    #[test]
    fn a_new_slide_starts_with_the_first_that_fits_the_note() {
        // Bar 8's chord ends the song: no note follows on its strings.
        let mut last = open(7, Fraction::ZERO, 5);
        assert_eq!(last.choice(), SlideChoice::InBelow);
        assert_eq!(
            last.blocked(SlideChoice::Shift),
            Some("No next note on this string")
        );
        last.press(LensKey::Char('1'));
        assert_eq!(last.choice(), SlideChoice::InBelow);

        let followed = open(4, Fraction::ZERO, 5);
        assert_eq!(followed.choice(), SlideChoice::Shift);
        assert_eq!(followed.commands().len(), 1);
    }

    #[test]
    fn s_cycles_past_the_slides_that_do_not_fit() {
        let mut last = open(7, Fraction::ZERO, 5);
        let seen: Vec<SlideChoice> = (0..4)
            .map(|_| {
                last.press(LensKey::Char('s'));
                last.choice()
            })
            .collect();
        assert_eq!(
            seen,
            [
                SlideChoice::InAbove,
                SlideChoice::OutDown,
                SlideChoice::OutUp,
                SlideChoice::InBelow,
            ]
        );
    }

    #[test]
    fn another_slide_replaces_the_one_the_note_has() {
        // The eighth of bar 2 has a legato slide.
        let mut lens = open(1, Fraction::new(1, 2), 3);
        assert_eq!(lens.choice(), SlideChoice::Legato);
        assert!(lens.commands().is_empty());
        assert_eq!(lens.removal().len(), 1);
        lens.press(LensKey::Char('3'));
        assert!(lens.edited());
        let commands = lens.commands();
        assert_eq!(commands.len(), 2);
        let song = song_after(&commands);
        let note = song.tracks[0].bars[1].voices[0].beats[1]
            .content
            .notes()
            .next()
            .expect("a note");
        assert_eq!(note.marks.slide_in, Some(SlideIn::Below));
        assert_eq!(note.marks.slide_out, None);
    }
}
