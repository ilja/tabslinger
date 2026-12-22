//! The draft of the one-row choosers: left and right hand fingering, rasgueado, dynamic, the
//! octave sign and the sound from a beat on.

use crate::{
    ClearMark, ClearTechnique, Command, Dynamic, LeftFinger, LensDraft, LensKey, LensTargets, Mark,
    MarkKind, Ottava, Rasgueado, RightFinger, SetMark, SetTechnique, Strum, Swell, TargetBeat,
    TargetNote, Technique, TechniqueKind, TrackSound, Wah,
};

mod options;

use options::{
    DYNAMIC, LEFT, OCTAVE, RASGUEADO, RIGHT, SCRAPE, SOUND, SOUND_OF_SELECTION, SWELL, WAH,
};

mod beats;
mod scrape;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChooserKind {
    LeftFinger,
    RightFinger,
    Rasgueado,
    Dynamic,
    Sound,
    Octave,
    Scrape,
    Swell,
    Wah,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChooserValue {
    LeftFinger(LeftFinger),
    RightFinger(RightFinger),
    Rasgueado(Rasgueado),
    Dynamic(Dynamic),
    /// None takes the mark away.
    Sound(Option<TrackSound>),
    /// None takes the sign away.
    Octave(Option<Ottava>),
    /// None takes the scrape off and leaves the muted note.
    Scrape(Option<Strum>),
    /// None takes the mark away.
    Swell(Option<Swell>),
    /// None takes the mark away.
    Wah(Option<Wah>),
}

/// One thing to choose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChooserOption {
    pub value: ChooserValue,
    /// The key that picks it, lower case.
    pub key: char,
    pub label: &'static str,
    pub name: &'static str,
}

impl ChooserKind {
    pub fn options(self) -> &'static [ChooserOption] {
        match self {
            Self::LeftFinger => LEFT,
            Self::RightFinger => RIGHT,
            Self::Rasgueado => RASGUEADO,
            Self::Dynamic => DYNAMIC,
            Self::Sound => SOUND,
            Self::Octave => OCTAVE,
            Self::Scrape => SCRAPE,
            Self::Swell => SWELL,
            Self::Wah => WAH,
        }
    }

    /// How many options a row holds.
    pub fn columns(self) -> usize {
        match self {
            Self::Rasgueado => 3,
            _ => self.options().len(),
        }
    }

    /// What a new lens starts with.
    fn first(self) -> usize {
        match self {
            // The index finger, the thumb, ii and mezzo forte.
            Self::LeftFinger => 1,
            Self::RightFinger | Self::Rasgueado => 0,
            Self::Dynamic => 4,
            // Depends on what holds at the beat: see `opening`.
            Self::Sound => 0,
            Self::Octave | Self::Scrape | Self::Swell | Self::Wah => 0,
        }
    }

    fn index(self, value: Option<ChooserValue>) -> Option<usize> {
        let value = value?;
        self.options()
            .iter()
            .position(|option| option.value == value)
    }

    fn of_note(self, target: &TargetNote) -> Option<usize> {
        let marks = target.note.marks;
        self.index(match self {
            Self::LeftFinger => marks.left_finger.map(ChooserValue::LeftFinger),
            Self::RightFinger => marks.right_finger.map(ChooserValue::RightFinger),
            Self::Scrape => marks
                .pick_scrape
                .map(|direction| ChooserValue::Scrape(Some(direction))),
            Self::Rasgueado
            | Self::Dynamic
            | Self::Sound
            | Self::Octave
            | Self::Swell
            | Self::Wah => None,
        })
    }

    fn of_beat(self, target: &TargetBeat) -> Option<usize> {
        let marks = &target.beat.marks;
        self.index(match self {
            Self::Rasgueado => marks.rasgueado.map(ChooserValue::Rasgueado),
            Self::Dynamic => marks.dynamic.map(ChooserValue::Dynamic),
            Self::Sound => target
                .sound_mark
                .map(|sound| ChooserValue::Sound(Some(sound))),
            Self::Octave => marks.octave.map(|sign| ChooserValue::Octave(Some(sign))),
            Self::Swell => marks.swell.map(|shape| ChooserValue::Swell(Some(shape))),
            Self::Wah => marks.wah.map(|pedal| ChooserValue::Wah(Some(pedal))),
            Self::LeftFinger | Self::RightFinger | Self::Scrape => None,
        })
    }

    fn on_notes(self) -> bool {
        matches!(self, Self::LeftFinger | Self::RightFinger)
    }

    fn technique_kind(self) -> Option<TechniqueKind> {
        match self {
            Self::LeftFinger => Some(TechniqueKind::LeftFinger),
            Self::RightFinger => Some(TechniqueKind::RightFinger),
            Self::Rasgueado => Some(TechniqueKind::Rasgueado),
            Self::Scrape => Some(TechniqueKind::PickScrape),
            Self::Dynamic | Self::Sound | Self::Octave | Self::Swell | Self::Wah => None,
        }
    }

    /// What a lens on a beat without the mark starts with: for a sound, the other one.
    fn opening(self, targets: &LensTargets) -> usize {
        let other = |beat: &TargetBeat| usize::from(beat.sound == TrackSound::Clean);
        match self {
            Self::Sound => targets.beat().map_or(self.first(), other),
            _ => self.first(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChooserDraft {
    targets: LensTargets,
    kind: ChooserKind,
    /// The song's value on the shown note or beat.
    initial: Option<usize>,
    choice: usize,
    /// The user picked or stepped a value.
    picked: bool,
}

impl ChooserDraft {
    /// None when no target can take the technique.
    pub fn open(targets: LensTargets, kind: ChooserKind) -> Option<Self> {
        // A rasgueado needs a beat that plays; a dynamic goes on a rest too.
        if kind == ChooserKind::Rasgueado && !targets.beats.iter().any(TargetBeat::plays) {
            return None;
        }
        let initial = if kind == ChooserKind::Scrape {
            scrape::written(&targets).and_then(|target| kind.of_note(target))
        } else if kind.on_notes() {
            kind.of_note(targets.note()?)
        } else {
            kind.of_beat(targets.beat()?)
        };
        let choice = initial.unwrap_or_else(|| kind.opening(&targets));
        Some(Self {
            targets,
            kind,
            initial,
            choice,
            picked: false,
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn kind(&self) -> ChooserKind {
        self.kind
    }

    pub fn choice(&self) -> usize {
        self.choice
    }

    /// The options as they apply to the targets: a sound on a selection ends with it.
    pub fn options(&self) -> &'static [ChooserOption] {
        match self.kind {
            ChooserKind::Sound if self.targets.selection => SOUND_OF_SELECTION,
            kind => kind.options(),
        }
    }

    pub fn chosen(&self) -> ChooserOption {
        self.options()[self.choice]
    }

    pub fn pick(&mut self, index: usize) {
        if index < self.kind.options().len() {
            self.choice = index;
            self.picked = true;
        }
    }

    fn step(&mut self, by: usize) {
        self.pick((self.choice + by) % self.kind.options().len());
    }

    fn technique(&self) -> Option<Technique> {
        Some(match self.chosen().value {
            ChooserValue::LeftFinger(finger) => Technique::LeftFinger { finger },
            ChooserValue::RightFinger(finger) => Technique::RightFinger { finger },
            ChooserValue::Rasgueado(pattern) => Technique::Rasgueado { pattern },
            ChooserValue::Scrape(direction) => Technique::PickScrape {
                direction: direction?,
            },
            ChooserValue::Dynamic(_)
            | ChooserValue::Sound(_)
            | ChooserValue::Octave(_)
            | ChooserValue::Swell(_)
            | ChooserValue::Wah(_) => {
                return None;
            }
        })
    }

    /// Without a pick nothing changes where the lens shows a written value. A swell or wah
    /// still extends from the cursor beat over selected beats that have none.
    fn keeps_what_is_written(&self) -> bool {
        let extends = matches!(self.kind, ChooserKind::Swell | ChooserKind::Wah);
        let bare = |target: &TargetBeat| self.kind.of_beat(target).is_none();
        self.initial.is_some() && !(extends && self.targets.beats.iter().any(bare))
    }

    fn set_on_notes(&self) -> Vec<Command> {
        let choice = Some(self.choice);
        self.targets
            .notes
            .iter()
            .filter(|target| self.kind.of_note(target) != choice)
            .filter_map(|target| {
                Some(Command::SetTechnique(SetTechnique {
                    at: target.at,
                    string: Some(target.note.string),
                    to: None,
                    technique: self.technique()?,
                }))
            })
            .collect()
    }

    fn set_on_beats(&self) -> Vec<Command> {
        match self.chosen().value {
            ChooserValue::Sound(sound) => return self.set_sound(sound),
            ChooserValue::Octave(sign) => return self.set_octave(sign),
            ChooserValue::Swell(shape) => return self.set_swell(shape),
            ChooserValue::Wah(pedal) => return self.set_wah(pedal),
            _ => {}
        }
        let choice = Some(self.choice);
        let beats = self
            .targets
            .beats
            .iter()
            .filter(|target| self.kind.of_beat(target) != choice);
        match self.chosen().value {
            ChooserValue::Dynamic(level) => beats
                .map(|target| {
                    Command::SetMark(SetMark {
                        at: target.at,
                        to: None,
                        mark: Mark::Dynamic { level },
                    })
                })
                .collect(),
            _ => beats
                .filter(|target| target.plays())
                .filter_map(|target| {
                    Some(Command::SetTechnique(SetTechnique {
                        at: target.at,
                        string: None,
                        to: None,
                        technique: self.technique()?,
                    }))
                })
                .collect(),
        }
    }
}

fn clear_mark(target: &TargetBeat, kind: MarkKind) -> Command {
    Command::ClearMark(ClearMark {
        at: target.at,
        to: None,
        kind,
    })
}

impl LensDraft for ChooserDraft {
    fn label(&self) -> &'static str {
        match self.kind {
            ChooserKind::LeftFinger => "Left hand fingering",
            ChooserKind::RightFinger => "Right hand fingering",
            ChooserKind::Rasgueado => "Rasgueado",
            ChooserKind::Dynamic => "Dynamic",
            ChooserKind::Sound => "Sound",
            ChooserKind::Octave => "Octave sign",
            ChooserKind::Scrape => "Pick scrape",
            ChooserKind::Swell => "Volume swell",
            ChooserKind::Wah => "Wah",
        }
    }

    fn press(&mut self, key: LensKey) -> bool {
        let count = self.kind.options().len();
        let columns = self.kind.columns();
        match key {
            LensKey::Right | LensKey::Tab => self.step(1),
            LensKey::Left | LensKey::BackTab => self.step(count - 1),
            LensKey::Down if columns < count => self.step(columns),
            LensKey::Up if columns < count => self.step(count - columns),
            LensKey::Char(typed) => {
                let picked = self.kind.options().iter().position(|o| o.key == typed);
                let Some(index) = picked else {
                    return false;
                };
                self.pick(index);
            }
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        if !self.picked && self.keeps_what_is_written() {
            Vec::new()
        } else if self.kind == ChooserKind::Scrape {
            self.set_scrape()
        } else if self.kind.on_notes() {
            self.set_on_notes()
        } else {
            self.set_on_beats()
        }
    }

    fn removal(&self) -> Vec<Command> {
        let beats = self
            .targets
            .beats
            .iter()
            .filter(|target| self.kind.of_beat(target).is_some());
        let clear = |at, string, kind| {
            Command::ClearTechnique(ClearTechnique {
                at,
                string,
                to: None,
                kind,
            })
        };
        match self.kind.technique_kind() {
            Some(_) if self.kind == ChooserKind::Scrape => self.remove_scrape(),
            // These write nothing where the staff shows no mark.
            None if self.kind == ChooserKind::Swell => self.set_swell(None),
            None if self.kind == ChooserKind::Wah => self.set_wah(None),
            // set_octave writes nothing where the staff shows no sign.
            None if self.kind == ChooserKind::Octave => self.set_octave(None),
            None if self.kind == ChooserKind::Sound && self.targets.selection => {
                if beats.count() > 0 {
                    self.set_sound(None)
                } else {
                    Vec::new()
                }
            }
            None => {
                let kind = if self.kind == ChooserKind::Sound {
                    MarkKind::Sound
                } else {
                    MarkKind::Dynamic
                };
                beats.map(|target| clear_mark(target, kind)).collect()
            }
            Some(kind) if self.kind.on_notes() => self
                .targets
                .notes
                .iter()
                .filter(|target| self.kind.of_note(target).is_some())
                .map(|target| clear(target.at, Some(target.note.string), kind))
                .collect(),
            Some(kind) => beats.map(|target| clear(target.at, None, kind)).collect(),
        }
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

    fn open(kind: ChooserKind) -> ChooserDraft {
        // Bar 6 beat 2: the half note on string 2.
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        ChooserDraft::open(targets, kind).expect("a note")
    }

    fn marks(commands: &[Command]) -> crate::Beat {
        song_after(commands).tracks[0].bars[5].voices[0].beats[1].clone()
    }

    #[test]
    fn a_scrape_writes_its_muted_note_on_the_cursor_s_wound_string() {
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 5));
        let mut scrape = ChooserDraft::open(targets, ChooserKind::Scrape).expect("a beat");
        scrape.press(LensKey::Char('u'));
        let beat = marks(&scrape.commands());
        let note = beat.content.notes().find(|note| note.string == 5);
        let note = note.expect("the written note");
        assert_eq!(note.fret, crate::Fret::Muted);
        assert_eq!(note.marks.pick_scrape, Some(Strum::Up));
    }

    #[test]
    fn a_key_picks_and_each_kind_writes_its_own_mark() {
        let mut left = open(ChooserKind::LeftFinger);
        assert!(left.press(LensKey::Char('t')));
        let note = marks(&left.commands())
            .content
            .notes()
            .next()
            .expect("a note");
        assert_eq!(note.marks.left_finger, Some(LeftFinger::Thumb));
        assert!(!left.press(LensKey::Char('p')));

        let mut right = open(ChooserKind::RightFinger);
        right.press(LensKey::Char('a'));
        let note = marks(&right.commands())
            .content
            .notes()
            .next()
            .expect("a note");
        assert_eq!(note.marks.right_finger, Some(RightFinger::A));

        let mut dynamic = open(ChooserKind::Dynamic);
        dynamic.press(LensKey::Char('8'));
        assert_eq!(marks(&dynamic.commands()).marks.dynamic, Some(Dynamic::Fff));

        let mut rasgueado = open(ChooserKind::Rasgueado);
        rasgueado.press(LensKey::Down);
        rasgueado.press(LensKey::Right);
        assert_eq!(
            marks(&rasgueado.commands()).marks.rasgueado,
            Some(Rasgueado::PmpTriplet)
        );
        assert!(rasgueado.removal().is_empty());
    }

    #[test]
    fn none_and_remove_take_the_swell_and_the_wah_of_the_other_voice() {
        for (kind, mark) in [
            (ChooserKind::Swell, json!({"type": "swell", "shape": "in"})),
            (ChooserKind::Wah, json!({"type": "wah", "pedal": "open"})),
        ] {
            let commands = second_voice_mark(mark);
            let session = session_after(&commands, 0, Fraction::ZERO);
            let mut draft = ChooserDraft::open(LensTargets::of(&session), kind).expect("a beat");
            let removal = draft.removal();
            let none = kind.options().len() - 1;
            draft.pick(none);
            for commands in [removal, draft.commands()] {
                let mut song = session.document().song().clone();
                assert_eq!(commands.len(), 1, "{kind:?}");
                crate::execute(&mut song, &commands[0]).expect("a lens writes valid commands");
                let marks = &song.tracks[0].bars[0].voices[1].beats[0].marks;
                assert_eq!((marks.swell, marks.wah), (None, None));
            }
        }
    }

    #[test]
    fn a_swell_or_wah_on_the_cursor_beat_extends_over_the_selection() {
        for (kind, mark) in [
            (ChooserKind::Swell, json!({"type": "swell", "shape": "in"})),
            (ChooserKind::Wah, json!({"type": "wah", "pedal": "open"})),
        ] {
            let marked = json!({"tool": "set_mark", "bar": 1, "pos": "0", "mark": mark});
            let mut session = session_after(&[marked], 0, Fraction::ZERO);
            let focus = session.cursor();
            session.select_range(session.cursor_at(0, 1, None), focus);
            let draft = ChooserDraft::open(LensTargets::of(&session), kind).expect("a beat");
            let mut song = session.document().song().clone();
            for command in draft.commands() {
                crate::execute(&mut song, &command).expect("a lens writes valid commands");
            }
            let marks = song.tracks[0].bars[0].voices[0].beats.iter().take(3);
            let marks: Vec<_> = marks
                .map(|beat| (beat.marks.swell, beat.marks.wah))
                .collect();
            let picked = match kind {
                ChooserKind::Swell => (Some(Swell::In), None),
                _ => (None, Some(Wah::Open)),
            };
            assert_eq!(marks, [picked, picked, (None, None)], "{kind:?}");
        }
    }

    #[test]
    fn none_and_remove_take_the_octave_sign_of_the_other_voice() {
        let commands = second_voice_mark(json!({"type": "octave", "shift": "8va"}));
        let session = session_after(&commands, 0, Fraction::ZERO);
        let targets = LensTargets::of(&session);
        let mut draft = ChooserDraft::open(targets, ChooserKind::Octave).expect("a beat");
        let removal = draft.removal();
        let none = ChooserKind::Octave
            .options()
            .iter()
            .position(|option| option.value == ChooserValue::Octave(None))
            .expect("a None option");
        draft.pick(none);
        for commands in [removal, draft.commands()] {
            let mut song = session.document().song().clone();
            assert_eq!(commands.len(), 1);
            crate::execute(&mut song, &commands[0]).expect("a lens writes valid commands");
            assert_eq!(song.tracks[0].bars[0].octave_at(Fraction::ZERO), None);
        }
    }
}
