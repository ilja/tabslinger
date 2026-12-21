//! The draft of the grace lens: the chained grace notes before one beat, written into slots
//! with their own string cursor.

use crate::{
    Command, Fret, GraceLength, GraceNote, GraceTransition, LensDraft, LensKey, LensTargets,
    MAX_FRET, SetTechnique, StringNumber, TargetBeat, Technique, TechniqueKind,
};

/// A grace note being written; it joins the chain once it has a fret.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GraceSlot {
    pub string: StringNumber,
    pub fret: Option<Fret>,
    pub length: GraceLength,
    pub transition: Option<GraceTransition>,
}

impl GraceSlot {
    fn empty(string: u8, length: GraceLength) -> Self {
        Self {
            string: StringNumber::new(string).expect("a cursor string is 1 to 6"),
            fret: None,
            length,
            transition: None,
        }
    }

    fn of(note: GraceNote) -> Self {
        Self {
            string: note.string,
            fret: Some(note.fret),
            length: note.length,
            transition: note.transition,
        }
    }

    fn note(self) -> Option<GraceNote> {
        Some(GraceNote {
            string: self.string,
            fret: self.fret?,
            length: self.length,
            transition: self.transition,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GraceDraft {
    targets: LensTargets,
    initial: (Vec<GraceNote>, bool),
    /// Never empty.
    slots: Vec<GraceSlot>,
    selected: usize,
    on_beat: bool,
    /// The user wrote or changed something.
    picked: bool,
    /// The next digit adds to the fret just typed.
    typing: bool,
}

impl GraceDraft {
    /// None when no target plays.
    pub fn open(targets: LensTargets) -> Option<Self> {
        if !targets.beats.iter().any(TargetBeat::plays) {
            return None;
        }
        let marks = &targets.beat()?.beat.marks;
        let initial = (marks.grace.clone(), marks.grace_on_beat);
        let mut slots: Vec<GraceSlot> = initial.0.iter().copied().map(GraceSlot::of).collect();
        if slots.is_empty() {
            let string = targets.cursor_string();
            slots.push(GraceSlot::empty(string, GraceLength::default()));
        }
        Some(Self {
            targets,
            on_beat: initial.1,
            initial,
            slots,
            selected: 0,
            picked: false,
            typing: false,
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn slots(&self) -> &[GraceSlot] {
        &self.slots
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn on_beat(&self) -> bool {
        self.on_beat
    }

    pub fn current(&self) -> GraceSlot {
        self.slots[self.selected]
    }

    fn current_mut(&mut self) -> &mut GraceSlot {
        &mut self.slots[self.selected]
    }

    /// Move to slot `index` and to `string`, as a press on a cell does.
    pub fn select(&mut self, index: usize, string: u8) {
        let (Some(_), Some(string)) = (self.slots.get(index), StringNumber::new(string)) else {
            return;
        };
        self.selected = index;
        self.current_mut().string = string;
        self.typing = false;
    }

    /// A slot after the last one, when that one is written.
    pub fn add_slot(&mut self) {
        let last = self.slots[self.slots.len() - 1];
        if last.fret.is_some() {
            let slot = GraceSlot::empty(last.string.get(), last.length);
            self.slots.push(slot);
            self.selected = self.slots.len() - 1;
            self.typing = false;
        }
    }

    fn right(&mut self) {
        if self.selected + 1 < self.slots.len() {
            self.selected += 1;
            self.typing = false;
        } else {
            self.add_slot();
        }
    }

    fn left(&mut self) {
        self.selected = self.selected.saturating_sub(1);
        self.typing = false;
    }

    fn move_string(&mut self, down: bool) {
        let string = self.current().string.get();
        let next = if down { string + 1 } else { string - 1 };
        self.select(self.selected, next);
    }

    fn type_digit(&mut self, digit: u8) {
        let joined = match self.current().fret {
            Some(Fret::Number(before)) if self.typing => u16::from(before) * 10 + u16::from(digit),
            _ => u16::from(digit),
        };
        self.picked = true;
        let fret = u8::try_from(joined).ok().filter(|&fret| fret <= MAX_FRET);
        self.current_mut().fret = Some(Fret::Number(fret.unwrap_or(digit)));
        // A two-digit fret is complete.
        self.typing = !(self.typing && fret.is_some());
    }

    pub fn set_transition(&mut self, transition: GraceTransition) {
        self.picked = true;
        let slot = self.current_mut();
        slot.transition = (slot.transition != Some(transition)).then_some(transition);
    }

    pub fn set_length(&mut self, length: GraceLength) {
        self.picked = true;
        self.current_mut().length = length;
    }

    fn resize(&mut self, shorter: bool) {
        use GraceLength::{Sixteenth, SixtyFourth, ThirtySecond};
        let length = match (self.current().length, shorter) {
            (Sixteenth, false) | (ThirtySecond, false) => Sixteenth,
            (Sixteenth, true) | (SixtyFourth, false) => ThirtySecond,
            (ThirtySecond, true) | (SixtyFourth, true) => SixtyFourth,
        };
        self.set_length(length);
    }

    pub fn toggle_on_beat(&mut self) {
        self.picked = true;
        self.on_beat = !self.on_beat;
    }

    /// Take the slot out; the last one empties instead.
    fn delete_slot(&mut self) {
        self.picked = true;
        if self.slots.len() == 1 {
            let slot = self.current();
            self.slots[0] = GraceSlot::empty(slot.string.get(), slot.length);
        } else {
            self.slots.remove(self.selected);
            self.selected = self.selected.min(self.slots.len() - 1);
        }
        self.typing = false;
    }

    /// The written chain.
    pub fn notes(&self) -> Vec<GraceNote> {
        self.slots.iter().filter_map(|slot| slot.note()).collect()
    }

    fn press_char(&mut self, typed: char) -> bool {
        if let Some(digit) = typed.to_digit(10) {
            self.type_digit(digit as u8);
            return true;
        }
        match typed {
            'x' => {
                self.picked = true;
                self.current_mut().fret = Some(Fret::Muted);
                self.typing = false;
            }
            'h' => self.set_transition(GraceTransition::Legato),
            's' => self.set_transition(GraceTransition::Slide),
            'b' => self.set_transition(GraceTransition::Bend),
            '[' => self.resize(true),
            ']' => self.resize(false),
            'o' => self.toggle_on_beat(),
            _ => return false,
        }
        true
    }
}

impl LensDraft for GraceDraft {
    fn label(&self) -> &'static str {
        "Grace notes"
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Left | LensKey::BackTab => self.left(),
            LensKey::Right | LensKey::Tab => self.right(),
            LensKey::Up => self.move_string(false),
            LensKey::Down => self.move_string(true),
            LensKey::Delete => self.delete_slot(),
            LensKey::Char(typed) => return self.press_char(typed),
            LensKey::ShiftLeft | LensKey::ShiftRight => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        let notes = self.notes();
        let on_beat = self.on_beat && !notes.is_empty();
        if !self.edited() {
            return Vec::new();
        }
        self.targets
            .beats
            .iter()
            .filter(|target| target.plays())
            .filter(|target| {
                let marks = &target.beat.marks;
                marks.grace != notes || marks.grace_on_beat != on_beat
            })
            .map(|target| {
                Command::SetTechnique(SetTechnique {
                    at: target.at,
                    string: None,
                    to: None,
                    technique: Technique::Grace {
                        notes: notes.clone(),
                        on_beat,
                    },
                })
            })
            .collect()
    }

    fn removal(&self) -> Vec<Command> {
        self.targets
            .beats
            .iter()
            .filter(|target| !target.beat.marks.grace.is_empty())
            .map(|target| {
                Command::ClearTechnique(crate::ClearTechnique {
                    at: target.at,
                    string: None,
                    to: None,
                    kind: TechniqueKind::Grace,
                })
            })
            .collect()
    }

    fn edited(&self) -> bool {
        // An empty chain where there was none takes nothing off the other beats.
        self.picked && !(self.notes().is_empty() && self.initial.0.is_empty())
    }

    fn retarget(&mut self, targets: LensTargets) {
        self.targets = targets;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fraction;
    use crate::lens::test_song::{session_at, song_after};

    fn open() -> GraceDraft {
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        GraceDraft::open(targets).expect("a note")
    }

    fn type_keys(draft: &mut GraceDraft, keys: &str) {
        for key in keys.chars() {
            assert!(draft.press(LensKey::Char(key)), "{key}");
        }
    }

    fn frets(draft: &GraceDraft) -> Vec<Fret> {
        draft.notes().iter().map(|note| note.fret).collect()
    }

    #[test]
    fn digits_join_into_a_fret_and_right_past_the_end_adds_a_note() {
        let mut draft = open();
        assert!(draft.commands().is_empty());
        // Right does nothing while the slot is empty.
        draft.press(LensKey::Right);
        assert_eq!(draft.slots().len(), 1);
        type_keys(&mut draft, "12");
        assert_eq!(frets(&draft), [Fret::Number(12)]);
        type_keys(&mut draft, "3");
        assert_eq!(frets(&draft), [Fret::Number(3)]);
        draft.press(LensKey::Right);
        draft.press(LensKey::Down);
        type_keys(&mut draft, "5h]o");
        let notes = draft.notes();
        assert_eq!(notes[1].string.get(), 3);
        assert_eq!(notes[1].transition, Some(GraceTransition::Legato));
        assert_eq!(notes[1].length, GraceLength::Sixteenth);
        let song = song_after(&draft.commands());
        let marks = &song.tracks[0].bars[5].voices[0].beats[1].marks;
        assert_eq!(marks.grace, notes);
        assert!(marks.grace_on_beat);
    }

    #[test]
    fn delete_takes_a_slot_out_and_empties_the_last() {
        let mut draft = open();
        type_keys(&mut draft, "5");
        draft.press(LensKey::Right);
        type_keys(&mut draft, "7");
        draft.press(LensKey::Delete);
        assert_eq!(frets(&draft), [Fret::Number(5)]);
        draft.press(LensKey::Delete);
        assert_eq!(draft.slots().len(), 1);
        assert!(draft.notes().is_empty());
        assert!(!draft.edited());
    }
}
