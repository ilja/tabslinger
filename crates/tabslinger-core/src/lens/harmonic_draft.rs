//! The draft of the harmonic lens: the kind of harmonic, and the fret an artificial or tapped
//! one is touched at.

use crate::{
    ClearTechnique, Command, Fret, FretNumber, Harmonic, LensDraft, LensKey, LensTargets,
    SetTechnique, Technique, TechniqueKind, Touch,
};

const HIGHEST_TOUCH: u8 = 24;
const OCTAVE: u8 = 12;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HarmonicKind {
    Natural,
    Artificial,
    Pinch,
    Tapped,
    Semi,
    Feedback,
}

impl HarmonicKind {
    /// In the order of the number keys.
    pub const ALL: [Self; 6] = [
        Self::Natural,
        Self::Artificial,
        Self::Pinch,
        Self::Tapped,
        Self::Semi,
        Self::Feedback,
    ];

    /// The score's label and the full name.
    pub fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Natural => ("N.H.", "Natural"),
            Self::Artificial => ("A.H.", "Artificial"),
            Self::Pinch => ("P.H.", "Pinch"),
            Self::Tapped => ("T.H.", "Tapped"),
            Self::Semi => ("S.H.", "Semi"),
            Self::Feedback => ("Fdbk.", "Feedback"),
        }
    }

    pub fn has_fret(self) -> bool {
        matches!(self, Self::Artificial | Self::Tapped)
    }

    fn of(harmonic: Harmonic) -> Self {
        match harmonic {
            Harmonic::Natural => Self::Natural,
            Harmonic::Artificial { .. } => Self::Artificial,
            Harmonic::Pinch => Self::Pinch,
            Harmonic::Tapped { .. } => Self::Tapped,
            Harmonic::Semi => Self::Semi,
            Harmonic::Feedback => Self::Feedback,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HarmonicDraft {
    targets: LensTargets,
    initial: Option<Harmonic>,
    kind: HarmonicKind,
    /// The user picked or stepped a value.
    picked: bool,
    /// Semitones above the fret, for an artificial harmonic.
    touch: Touch,
    /// The fret a tapped harmonic is tapped at.
    tapped: FretNumber,
    /// The fret of the shown note.
    fret: u8,
}

impl HarmonicDraft {
    /// None when no target is pitched.
    pub fn open(targets: LensTargets) -> Option<Self> {
        if !targets.notes.iter().any(|note| note.pitched()) {
            return None;
        }
        let shown = targets.note()?.note;
        let fret = match shown.fret {
            Fret::Number(fret) => fret,
            Fret::Muted => 0,
        };
        let initial = shown.marks.harmonic;
        let touch = match initial {
            Some(Harmonic::Artificial { touch }) => touch,
            _ => Touch::default(),
        };
        let tapped = match initial {
            Some(Harmonic::Tapped { fret }) => fret,
            _ => FretNumber::new((fret + OCTAVE).min(HIGHEST_TOUCH))
                .expect("a fret number is capped"),
        };
        Some(Self {
            targets,
            initial,
            kind: initial.map_or(HarmonicKind::Natural, HarmonicKind::of),
            picked: false,
            touch,
            tapped,
            fret,
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn kind(&self) -> HarmonicKind {
        self.kind
    }

    pub fn pick(&mut self, kind: HarmonicKind) {
        self.kind = kind;
        self.picked = true;
    }

    /// The fret that is touched or tapped, for the kinds that have one.
    pub fn touch_fret(&self, kind: HarmonicKind) -> Option<u8> {
        match kind {
            HarmonicKind::Artificial => Some(self.fret + self.touch.get()),
            HarmonicKind::Tapped => Some(self.tapped.get()),
            _ => None,
        }
    }

    /// The stepper beside an artificial or tapped harmonic.
    pub fn step(&mut self, step: i8) {
        self.picked |= self.kind.has_fret();
        match self.kind {
            HarmonicKind::Artificial => {
                let touch = self.touch.get().saturating_add_signed(step);
                self.touch =
                    Touch::new(touch.clamp(1, HIGHEST_TOUCH)).expect("a clamped touch is in range");
            }
            HarmonicKind::Tapped => {
                let fret = self.tapped.get().saturating_add_signed(step);
                self.tapped =
                    FretNumber::new(fret.min(HIGHEST_TOUCH)).expect("a clamped fret is in range");
            }
            _ => {}
        }
    }

    fn harmonic(&self) -> Harmonic {
        match self.kind {
            HarmonicKind::Natural => Harmonic::Natural,
            HarmonicKind::Artificial => Harmonic::Artificial { touch: self.touch },
            HarmonicKind::Pinch => Harmonic::Pinch,
            HarmonicKind::Tapped => Harmonic::Tapped { fret: self.tapped },
            HarmonicKind::Semi => Harmonic::Semi,
            HarmonicKind::Feedback => Harmonic::Feedback,
        }
    }

    fn move_pick(&mut self, step: usize) {
        let index = HarmonicKind::ALL
            .iter()
            .position(|&kind| kind == self.kind)
            .expect("a listed harmonic");
        self.pick(HarmonicKind::ALL[(index + step) % HarmonicKind::ALL.len()]);
    }
}

impl LensDraft for HarmonicDraft {
    fn label(&self) -> &'static str {
        "Harmonic"
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Up | LensKey::BackTab => self.move_pick(HarmonicKind::ALL.len() - 1),
            LensKey::Down | LensKey::Tab => self.move_pick(1),
            LensKey::Left => self.step(-1),
            LensKey::Right => self.step(1),
            LensKey::Char(typed) => match typed.to_digit(10) {
                Some(number @ 1..=6) => self.pick(HarmonicKind::ALL[number as usize - 1]),
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        let harmonic = self.harmonic();
        if !self.picked && self.initial.is_some() {
            return Vec::new();
        }
        let notes = self
            .targets
            .notes
            .iter()
            .filter(|note| note.pitched() && note.note.marks.harmonic != Some(harmonic));
        notes
            .map(|note| {
                Command::SetTechnique(SetTechnique {
                    at: note.at,
                    string: Some(note.note.string),
                    to: None,
                    technique: Technique::Harmonic(harmonic),
                })
            })
            .collect()
    }

    fn removal(&self) -> Vec<Command> {
        self.targets
            .notes
            .iter()
            .filter(|note| note.note.marks.harmonic.is_some())
            .map(|note| {
                Command::ClearTechnique(ClearTechnique {
                    at: note.at,
                    string: Some(note.note.string),
                    to: None,
                    kind: TechniqueKind::Harmonic,
                })
            })
            .collect()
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

    /// The fret 10 half note of bar 6.
    fn open() -> HarmonicDraft {
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        HarmonicDraft::open(targets).expect("a pitched note")
    }

    #[test]
    fn the_stepper_moves_the_touched_fret_within_its_range() {
        let mut lens = open();
        lens.press(LensKey::Char('2'));
        assert_eq!(lens.touch_fret(HarmonicKind::Artificial), Some(22));
        lens.press(LensKey::Right);
        assert_eq!(lens.touch_fret(HarmonicKind::Artificial), Some(23));
        for _ in 0..30 {
            lens.press(LensKey::Left);
        }
        assert_eq!(lens.touch_fret(HarmonicKind::Artificial), Some(11));
        lens.press(LensKey::Down);
        lens.press(LensKey::Down);
        assert_eq!(lens.kind(), HarmonicKind::Tapped);
        for _ in 0..30 {
            lens.press(LensKey::Right);
        }
        assert_eq!(lens.touch_fret(HarmonicKind::Tapped), Some(24));
    }

    #[test]
    fn a_picked_harmonic_goes_on_the_note() {
        let mut lens = open();
        lens.press(LensKey::Char('4'));
        let song = song_after(&lens.commands());
        let note = song.tracks[0].bars[5].voices[0].beats[1]
            .content
            .notes()
            .next()
            .expect("a note");
        assert_eq!(
            note.marks.harmonic,
            Some(Harmonic::Tapped {
                fret: FretNumber::new(22).expect("a fret")
            })
        );
    }
}
