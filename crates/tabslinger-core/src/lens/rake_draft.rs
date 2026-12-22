//! The draft of the rake lens: which way the pick comes and how many strings it crosses.
//! Only what the beat's notes leave room for can be chosen.

use crate::{
    ClearTechnique, Command, LensDraft, LensKey, LensTargets, RakeStrings, SetTechnique, Strum,
    TargetBeat, Technique, TechniqueKind,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RakeDraft {
    targets: LensTargets,
    direction: Strum,
    /// What was asked for; a change of direction may leave room for less.
    wanted: u8,
    /// The user picked a direction or a count.
    picked: bool,
}

impl RakeDraft {
    /// None when no beat has a string beside its notes.
    pub fn open(targets: LensTargets) -> Option<Self> {
        let written = targets.beat().and_then(|target| target.beat.marks.rake);
        let mut draft = Self {
            targets,
            direction: written.map_or(Strum::Down, |rake| rake.direction),
            wanted: written
                .map_or(RakeStrings::default(), |rake| rake.strings)
                .get(),
            picked: false,
        };
        if draft.room(draft.direction) == 0 {
            draft.direction = other(draft.direction);
        }
        (draft.room(draft.direction) > 0).then_some(draft)
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn direction(&self) -> Strum {
        self.direction
    }

    /// How many strings the pick crosses, where there is room for that many.
    pub fn strings(&self) -> u8 {
        self.wanted.min(self.room(self.direction)).max(1)
    }

    /// The most strings a target beat has beside its notes on that side.
    pub fn room(&self, direction: Strum) -> u8 {
        self.targets
            .beats
            .iter()
            .filter(|target| target.plays())
            .map(|target| target.beat.rake_room(direction))
            .max()
            .unwrap_or(0)
    }

    pub fn pick_direction(&mut self, direction: Strum) -> bool {
        let possible = self.room(direction) > 0;
        if possible {
            self.direction = direction;
            self.picked = true;
        }
        possible
    }

    pub fn pick_strings(&mut self, strings: u8) -> bool {
        let possible = (1..=self.room(self.direction)).contains(&strings);
        if possible {
            self.wanted = strings;
            self.picked = true;
        }
        possible
    }

    fn step(&mut self, up: bool) {
        let room = self.room(self.direction);
        if room < 2 {
            return;
        }
        let next = self.strings() + if up { 1 } else { room - 1 };
        self.pick_strings((next - 1) % room + 1);
    }

    fn written(target: &TargetBeat) -> Option<(Strum, u8)> {
        let rake = target.beat.marks.rake?;
        Some((rake.direction, rake.strings.get()))
    }
}

fn other(direction: Strum) -> Strum {
    match direction {
        Strum::Down => Strum::Up,
        Strum::Up => Strum::Down,
    }
}

impl LensDraft for RakeDraft {
    fn label(&self) -> &'static str {
        "Rake"
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Right | LensKey::Tab => self.step(true),
            LensKey::Left | LensKey::BackTab => self.step(false),
            LensKey::Up | LensKey::Down => {
                self.pick_direction(other(self.direction));
            }
            LensKey::Char('d') => {
                self.pick_direction(Strum::Down);
            }
            LensKey::Char('u') => {
                self.pick_direction(Strum::Up);
            }
            LensKey::Char(typed) => {
                let Some(strings) = typed.to_digit(10) else {
                    return false;
                };
                self.pick_strings(u8::try_from(strings).expect("a digit"));
            }
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        let written = self.targets.beat().and_then(Self::written);
        if !self.picked && written.is_some() {
            return Vec::new();
        }
        let chosen = (self.direction, self.strings());
        let technique = Technique::Rake {
            direction: self.direction,
            strings: RakeStrings::new(self.strings()).expect("at least one, at most five"),
        };
        self.targets
            .beats
            .iter()
            .filter(|target| target.beat.rake_room(self.direction) > 0)
            .filter(|target| Self::written(target) != Some(chosen))
            .map(|target| {
                Command::SetTechnique(SetTechnique {
                    at: target.at,
                    string: None,
                    to: None,
                    technique: technique.clone(),
                })
            })
            .collect()
    }

    fn removal(&self) -> Vec<Command> {
        self.targets
            .beats
            .iter()
            .filter(|target| target.beat.marks.rake.is_some())
            .map(|target| {
                Command::ClearTechnique(ClearTechnique {
                    at: target.at,
                    string: None,
                    to: None,
                    kind: TechniqueKind::Rake,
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
mod tests;
