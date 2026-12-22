//! The draft of the one-row choosers: left and right hand fingering, rasgueado, dynamic and
//! the sound from a beat on.

use crate::{
    ClearMark, ClearTechnique, Command, Dynamic, LeftFinger, LensDraft, LensKey, LensTargets, Mark,
    MarkKind, Rasgueado, RightFinger, SetMark, SetTechnique, TargetBeat, TargetNote, Technique,
    TechniqueKind, TrackSound,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChooserKind {
    LeftFinger,
    RightFinger,
    Rasgueado,
    Dynamic,
    Sound,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChooserValue {
    LeftFinger(LeftFinger),
    RightFinger(RightFinger),
    Rasgueado(Rasgueado),
    Dynamic(Dynamic),
    /// None takes the mark away.
    Sound(Option<TrackSound>),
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

const fn option(
    value: ChooserValue,
    key: char,
    label: &'static str,
    name: &'static str,
) -> ChooserOption {
    ChooserOption {
        value,
        key,
        label,
        name,
    }
}

macro_rules! options {
    ($wrap:ident: $($value:ident $key:literal $label:literal $name:literal,)*) => {
        &[$(option(ChooserValue::$wrap($wrap::$value), $key, $label, $name),)*]
    };
}

const LEFT: &[ChooserOption] = options![LeftFinger:
    Thumb 't' "T" "Thumb",
    Index '1' "1" "Index",
    Middle '2' "2" "Middle",
    Ring '3' "3" "Ring",
    Little '4' "4" "Little",
];

const RIGHT: &[ChooserOption] = options![RightFinger:
    P 'p' "p" "Thumb",
    I 'i' "i" "Index",
    M 'm' "m" "Middle",
    A 'a' "a" "Ring",
    C 'c' "c" "Little",
];

const RASGUEADO: &[ChooserOption] = options![Rasgueado:
    Ii '1' "ii" "down, up",
    Mi '2' "mi" "two fingers",
    MiiTriplet '3' "mii" "triplet",
    MiiAnapaest '4' "mii" "anapaest",
    PmpTriplet '5' "pmp" "triplet",
    PmpAnapaest '6' "pmp" "anapaest",
    PeiTriplet '7' "pei" "triplet",
    PeiAnapaest '8' "pei" "anapaest",
    PaiTriplet '9' "pai" "triplet",
    PaiAnapaest 'a' "pai" "anapaest",
    AmiTriplet 'b' "ami" "triplet",
    AmiAnapaest 'c' "ami" "anapaest",
    Ppp 'd' "ppp" "thumb",
    Amii 'e' "amii" "four strokes",
    Amip 'f' "amip" "four strokes",
    Eami 'g' "eami" "four strokes",
    Eamii 'h' "eamii" "five strokes",
    Peami 'i' "peami" "five strokes",
];

const DYNAMIC: &[ChooserOption] = options![Dynamic:
    Ppp '1' "ppp" "Softest",
    Pp '2' "pp" "Very soft",
    P '3' "p" "Soft",
    Mp '4' "mp" "Medium soft",
    Mf '5' "mf" "Medium loud",
    F '6' "f" "Loud",
    Ff '7' "ff" "Very loud",
    Fff '8' "fff" "Loudest",
];

const fn sound(
    sound: TrackSound,
    key: char,
    label: &'static str,
    name: &'static str,
) -> ChooserOption {
    option(ChooserValue::Sound(Some(sound)), key, label, name)
}

const SOUND: &[ChooserOption] = &[
    sound(TrackSound::Clean, '1', "Clean", "from here on"),
    sound(TrackSound::Distorted, '2', "Distorted", "from here on"),
    option(ChooserValue::Sound(None), '3', "None", "no mark here"),
];

const SOUND_OF_SELECTION: &[ChooserOption] = &[
    sound(TrackSound::Clean, '1', "Clean", "in the selection"),
    sound(TrackSound::Distorted, '2', "Distorted", "in the selection"),
    option(ChooserValue::Sound(None), '3', "None", "no marks in it"),
];

impl ChooserKind {
    pub fn options(self) -> &'static [ChooserOption] {
        match self {
            Self::LeftFinger => LEFT,
            Self::RightFinger => RIGHT,
            Self::Rasgueado => RASGUEADO,
            Self::Dynamic => DYNAMIC,
            Self::Sound => SOUND,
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
            Self::Rasgueado | Self::Dynamic | Self::Sound => None,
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
            Self::LeftFinger | Self::RightFinger => None,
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
            Self::Dynamic | Self::Sound => None,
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
        let initial = if kind.on_notes() {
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
            ChooserValue::Dynamic(_) | ChooserValue::Sound(_) => return None,
        })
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

    /// Without a selection the sound holds from the beat on; on one it covers the selection.
    fn set_sound(&self, sound: Option<TrackSound>) -> Vec<Command> {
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

    fn set_on_beats(&self) -> Vec<Command> {
        if let ChooserValue::Sound(sound) = self.chosen().value {
            return self.set_sound(sound);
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
        if !self.picked && self.initial.is_some() {
            Vec::new()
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
    use crate::lens::test_song::{session_at, song_after};

    fn open(kind: ChooserKind) -> ChooserDraft {
        // Bar 6 beat 2: the half note on string 2.
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        ChooserDraft::open(targets, kind).expect("a note")
    }

    fn marks(commands: &[Command]) -> crate::Beat {
        song_after(commands).tracks[0].bars[5].voices[0].beats[1].clone()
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
}
