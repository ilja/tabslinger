//! The draft of the bend and whammy lens: one curve for the note's bend and one for the
//! beat's whammy bar, with the presets each starts from.

use crate::{
    BendCurve, ClearTechnique, Command, CurveDraft, CurvePoint, LensDraft, LensKey, LensTargets,
    SetTechnique, Technique, TechniqueKind, WhammyCurve,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CurveTab {
    Bend,
    Whammy,
}

/// A named curve a lens starts from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CurvePreset {
    pub name: &'static str,
    pub draft: CurveDraft,
}

impl CurveTab {
    pub fn presets(self) -> [CurvePreset; 5] {
        let preset = |name, draft| CurvePreset { name, draft };
        match self {
            CurveTab::Bend => [
                preset("Full", CurveDraft::of(BendCurve::full())),
                preset("Half", CurveDraft::of(BendCurve::half())),
                preset("Bend + release", CurveDraft::of(BendCurve::bend_release())),
                preset("Pre-bend", CurveDraft::of(BendCurve::pre_bend())),
                preset(
                    "Pre-bend + release",
                    CurveDraft::of(BendCurve::pre_bend_release()),
                ),
            ],
            CurveTab::Whammy => [
                preset("Dip", CurveDraft::of(WhammyCurve::dip())),
                preset("Dive", CurveDraft::of(WhammyCurve::dive())),
                preset("Dive + return", CurveDraft::of(WhammyCurve::dive_return())),
                preset("Pre-dive", CurveDraft::of(WhammyCurve::pre_dive())),
                preset(
                    "Pre-dive + return",
                    CurveDraft::of(WhammyCurve::pre_dive_return()),
                ),
            ],
        }
    }

    fn key(self) -> char {
        match self {
            CurveTab::Bend => 'b',
            CurveTab::Whammy => 'w',
        }
    }

    fn kind(self) -> TechniqueKind {
        match self {
            CurveTab::Bend => TechniqueKind::Bend,
            CurveTab::Whammy => TechniqueKind::Whammy,
        }
    }
}

/// One tab's curve.
#[derive(Clone, Debug, Eq, PartialEq)]
struct Slot {
    draft: CurveDraft,
    /// The points the draft started with: the song's, or the first preset.
    start: Vec<CurvePoint>,
    /// The song had no curve.
    new: bool,
    /// The user chose a preset or changed a point.
    picked: bool,
    preset: Option<usize>,
}

impl Slot {
    /// The user picked something, by a key or by dragging the graph.
    fn changed(&self) -> bool {
        self.picked || self.draft.points() != self.start
    }

    fn open(tab: CurveTab, curve: Option<CurveDraft>) -> Self {
        let presets = tab.presets();
        let new = curve.is_none();
        let draft = curve.unwrap_or_else(|| presets[0].draft.clone());
        let preset = presets
            .iter()
            .position(|preset| preset.draft.points() == draft.points());
        Self {
            start: draft.points().to_vec(),
            draft,
            new,
            picked: false,
            preset,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CurveLensDraft {
    targets: LensTargets,
    tab: CurveTab,
    bend: Option<Slot>,
    whammy: Option<Slot>,
}

impl CurveLensDraft {
    /// Open on `tab`; None when the targets cannot take its curve.
    pub fn open(targets: LensTargets, tab: CurveTab) -> Option<Self> {
        let bend = targets.notes.iter().any(|note| note.pitched()).then(|| {
            let shown = targets.note().and_then(|target| target.note.marks.bend);
            Slot::open(CurveTab::Bend, shown.map(CurveDraft::of))
        });
        let whammy = targets.beats.iter().any(|beat| beat.plays()).then(|| {
            let shown = targets.beat().and_then(|target| target.beat.marks.whammy);
            Slot::open(CurveTab::Whammy, shown.map(CurveDraft::of))
        });
        let opened = Self {
            targets,
            tab,
            bend,
            whammy,
        };
        opened.has(tab).then_some(opened)
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn tab(&self) -> CurveTab {
        self.tab
    }

    pub fn has(&self, tab: CurveTab) -> bool {
        self.slot(tab).is_some()
    }

    pub fn switch(&mut self, tab: CurveTab) {
        if self.has(tab) {
            self.tab = tab;
        }
    }

    /// The curve on the open tab.
    pub fn curve(&self) -> &CurveDraft {
        &self.open_slot().draft
    }

    /// The curve on the open tab, to change its points.
    pub fn curve_mut(&mut self) -> &mut CurveDraft {
        &mut self.open_slot_mut().draft
    }

    /// Change the open curve; a change of its points counts as the user's pick.
    fn change_curve(&mut self, change: impl FnOnce(&mut CurveDraft)) {
        let slot = self.open_slot_mut();
        let before = slot.draft.points().to_vec();
        change(&mut slot.draft);
        slot.picked |= slot.draft.points() != before;
    }

    /// The preset the open curve started from.
    pub fn preset(&self) -> Option<usize> {
        self.open_slot().preset
    }

    /// The open curve differs from its preset.
    pub fn changed_from_preset(&self) -> bool {
        let slot = self.open_slot();
        slot.preset
            .is_some_and(|index| self.tab.presets()[index].draft.points() != slot.draft.points())
    }

    pub fn use_preset(&mut self, index: usize) {
        let Some(preset) = self.tab.presets().into_iter().nth(index) else {
            return;
        };
        let slot = self.open_slot_mut();
        slot.draft = preset.draft;
        slot.preset = Some(index);
        slot.picked = true;
    }

    fn slot(&self, tab: CurveTab) -> Option<&Slot> {
        match tab {
            CurveTab::Bend => self.bend.as_ref(),
            CurveTab::Whammy => self.whammy.as_ref(),
        }
    }

    fn open_slot(&self) -> &Slot {
        self.slot(self.tab).expect("the open tab has a curve")
    }

    fn open_slot_mut(&mut self) -> &mut Slot {
        match self.tab {
            CurveTab::Bend => self.bend.as_mut(),
            CurveTab::Whammy => self.whammy.as_mut(),
        }
        .expect("the open tab has a curve")
    }

    /// A tab is applied when the user picked on it, or when it is the open one and adds a
    /// curve the song does not have.
    fn applies(&self, tab: CurveTab) -> Option<&Slot> {
        let slot = self.slot(tab)?;
        (slot.changed() || (slot.new && tab == self.tab)).then_some(slot)
    }

    fn commands_for<'a>(&'a self, slot: impl Fn(CurveTab) -> Option<&'a Slot>) -> Vec<Command> {
        [CurveTab::Bend, CurveTab::Whammy]
            .into_iter()
            .filter_map(|tab| Some(self.set_commands(tab, slot(tab)?)))
            .flatten()
            .collect()
    }

    fn set_commands(&self, tab: CurveTab, slot: &Slot) -> Vec<Command> {
        match tab {
            CurveTab::Bend => {
                let points = slot.draft.curve();
                let notes = self
                    .targets
                    .notes
                    .iter()
                    .filter(|note| note.pitched() && note.note.marks.bend != Some(points));
                notes
                    .map(|note| {
                        Command::SetTechnique(SetTechnique {
                            at: note.at,
                            string: Some(note.note.string),
                            to: None,
                            technique: Technique::Bend { points },
                        })
                    })
                    .collect()
            }
            CurveTab::Whammy => {
                let points = slot.draft.curve();
                let beats = self
                    .targets
                    .beats
                    .iter()
                    .filter(|beat| beat.plays() && beat.beat.marks.whammy != Some(points));
                beats
                    .map(|beat| {
                        Command::SetTechnique(SetTechnique {
                            at: beat.at,
                            string: None,
                            to: None,
                            technique: Technique::Whammy { points },
                        })
                    })
                    .collect()
            }
        }
    }

    fn nudge(&mut self, time: i16, pitch: i16) -> bool {
        self.change_curve(|curve| curve.nudge(time, pitch));
        true
    }

    fn move_segment(&mut self, time: i16) -> bool {
        self.change_curve(|curve| curve.move_segment(curve.selected_segment(), time));
        true
    }

    fn press_char(&mut self, typed: char) -> bool {
        let other = match self.tab {
            CurveTab::Bend => CurveTab::Whammy,
            CurveTab::Whammy => CurveTab::Bend,
        };
        if typed == other.key() {
            self.switch(other);
            return true;
        }
        match typed.to_digit(10) {
            Some(number @ 1..=5) => {
                self.use_preset(number as usize - 1);
                true
            }
            _ => false,
        }
    }
}

impl LensDraft for CurveLensDraft {
    fn label(&self) -> &'static str {
        match self.tab {
            CurveTab::Bend => "Bend",
            CurveTab::Whammy => "Whammy bar",
        }
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Left => self.nudge(-1, 0),
            LensKey::Right => self.nudge(1, 0),
            LensKey::Up => self.nudge(0, 1),
            LensKey::Down => self.nudge(0, -1),
            LensKey::ShiftLeft => self.move_segment(-1),
            LensKey::ShiftRight => self.move_segment(1),
            LensKey::Tab | LensKey::BackTab => {
                self.curve_mut().select_next(key == LensKey::BackTab);
                true
            }
            LensKey::Delete => {
                self.change_curve(|curve| {
                    curve.delete_selected();
                });
                true
            }
            LensKey::Char(typed) => self.press_char(typed),
        }
    }

    fn commands(&self) -> Vec<Command> {
        self.commands_for(|tab| self.applies(tab))
    }

    fn commands_on_leaving(&self) -> Vec<Command> {
        self.commands_for(|tab| self.slot(tab).filter(|slot| slot.changed()))
    }

    fn removal(&self) -> Vec<Command> {
        let clear = |at, string| {
            Command::ClearTechnique(ClearTechnique {
                at,
                string,
                to: None,
                kind: self.tab.kind(),
            })
        };
        match self.tab {
            CurveTab::Bend => self
                .targets
                .notes
                .iter()
                .filter(|note| note.note.marks.bend.is_some())
                .map(|note| clear(note.at, Some(note.note.string)))
                .collect(),
            CurveTab::Whammy => self
                .targets
                .beats
                .iter()
                .filter(|beat| beat.beat.marks.whammy.is_some())
                .map(|beat| clear(beat.at, None))
                .collect(),
        }
    }

    fn edited(&self) -> bool {
        [&self.bend, &self.whammy]
            .into_iter()
            .flatten()
            .any(Slot::changed)
    }

    fn retarget(&mut self, targets: LensTargets) {
        self.targets = targets;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lens::test_song::{session_at, song_after};
    use crate::{Fraction, Fret};

    /// The half note of bar 6, which bends up a whole tone and back.
    fn bent() -> CurveLensDraft {
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        CurveLensDraft::open(targets, CurveTab::Bend).expect("a note to bend")
    }

    /// The plain quarter before it.
    fn plain() -> CurveLensDraft {
        let targets = LensTargets::of(&session_at(5, Fraction::ZERO, 3));
        CurveLensDraft::open(targets, CurveTab::Bend).expect("a note to bend")
    }

    #[test]
    fn an_unchanged_bend_applies_nothing_and_can_be_removed() {
        let mut lens = bent();
        assert!(lens.commands().is_empty());
        assert_eq!(lens.preset(), Some(2), "the sample bends and releases");
        assert_eq!(lens.removal().len(), 1);
        assert!(lens.press(LensKey::Up));
        assert!(lens.edited());
        assert_eq!(lens.commands().len(), 1);
        lens.press(LensKey::Down);
        assert!(lens.commands().is_empty());
    }

    #[test]
    fn a_new_bend_applies_the_first_preset_at_once() {
        let lens = plain();
        assert_eq!(lens.preset(), Some(0));
        assert!(!lens.changed_from_preset());
        assert!(!lens.edited());
        assert!(lens.removal().is_empty());
        let song = song_after(&lens.commands());
        let note = song.tracks[0].bars[5].voices[0].beats[0]
            .content
            .notes()
            .next()
            .expect("a note");
        assert_eq!(note.marks.bend, Some(BendCurve::full()));
    }

    #[test]
    fn number_keys_pick_presets_and_editing_marks_them_changed() {
        let mut lens = plain();
        assert!(lens.press(LensKey::Char('3')));
        assert_eq!(lens.preset(), Some(2));
        assert_eq!(lens.curve().points(), BendCurve::bend_release().points());
        assert!(!lens.changed_from_preset());
        assert!(lens.press(LensKey::ShiftRight));
        assert!(lens.changed_from_preset());
        assert!(!lens.press(LensKey::Char('9')));
        assert!(
            !lens.press(LensKey::Char('b')),
            "left to the frame, which closes"
        );
    }

    #[test]
    fn switching_tabs_applies_only_what_is_new_and_open_or_changed() {
        let mut lens = plain();
        assert!(lens.press(LensKey::Char('w')));
        assert_eq!(lens.tab(), CurveTab::Whammy);
        let song = song_after(&lens.commands());
        let beat = &song.tracks[0].bars[5].voices[0].beats[0];
        assert_eq!(beat.marks.whammy, Some(WhammyCurve::dip()));
        assert!(beat.content.notes().all(|note| note.marks.bend.is_none()));
    }

    #[test]
    fn leaving_an_edited_lens_adds_no_curve_to_a_tab_only_looked_at() {
        let mut lens = bent();
        assert!(lens.press(LensKey::Char('1')));
        assert!(lens.press(LensKey::Char('w')));
        let left = lens.commands_on_leaving();
        assert_eq!(left.len(), 1);
        assert!(matches!(
            left[0],
            Command::SetTechnique(SetTechnique {
                technique: Technique::Bend { .. },
                ..
            })
        ));
        assert_eq!(
            lens.commands().len(),
            2,
            "Enter adds the open tab's default"
        );
    }

    #[test]
    fn a_dead_note_takes_a_whammy_but_no_bend() {
        let session = session_at(4, Fraction::new(3, 8), 5);
        let targets = LensTargets::of(&session);
        assert_eq!(targets.note().expect("a note").note.fret, Fret::Muted);
        assert_eq!(CurveLensDraft::open(targets.clone(), CurveTab::Bend), None);
        let lens = CurveLensDraft::open(targets, CurveTab::Whammy).expect("a beat");
        assert!(!lens.has(CurveTab::Bend));
    }
}
