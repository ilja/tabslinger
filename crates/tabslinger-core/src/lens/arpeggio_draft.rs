//! The draft of the arpeggio lens: which way the chord rolls and how fast.

use crate::{
    ArpeggioSpeed, ClearTechnique, Command, LensDraft, LensKey, LensTargets, SetTechnique, Strum,
    TargetBeat, Technique, TechniqueKind,
};

/// The speeds, slowest first, as the lens numbers them.
const SPEEDS: [ArpeggioSpeed; 3] = [
    ArpeggioSpeed::Sixteenth,
    ArpeggioSpeed::ThirtySecond,
    ArpeggioSpeed::SixtyFourth,
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArpeggioDraft {
    targets: LensTargets,
    direction: Strum,
    speed: ArpeggioSpeed,
    /// The user picked a direction or a speed.
    picked: bool,
}

impl ArpeggioDraft {
    /// None when no beat plays.
    pub fn open(targets: LensTargets) -> Option<Self> {
        if !targets.beats.iter().any(TargetBeat::plays) {
            return None;
        }
        let written = targets.beat().and_then(|target| target.beat.marks.arpeggio);
        Some(Self {
            direction: written.map_or(Strum::Down, |arpeggio| arpeggio.direction),
            speed: written.map_or_else(ArpeggioSpeed::default, |arpeggio| arpeggio.speed),
            targets,
            picked: false,
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn direction(&self) -> Strum {
        self.direction
    }

    pub fn speed(&self) -> ArpeggioSpeed {
        self.speed
    }

    pub fn pick_direction(&mut self, direction: Strum) {
        self.direction = direction;
        self.picked = true;
    }

    pub fn pick_speed(&mut self, speed: ArpeggioSpeed) {
        self.speed = speed;
        self.picked = true;
    }

    fn step(&mut self, by: usize) {
        let at = SPEEDS.iter().position(|&speed| speed == self.speed);
        self.pick_speed(SPEEDS[(at.unwrap_or(0) + by) % SPEEDS.len()]);
    }
}

impl LensDraft for ArpeggioDraft {
    fn label(&self) -> &'static str {
        "Arpeggio"
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Right | LensKey::Tab => self.step(1),
            LensKey::Left | LensKey::BackTab => self.step(SPEEDS.len() - 1),
            LensKey::Up | LensKey::Down => self.pick_direction(match self.direction {
                Strum::Down => Strum::Up,
                Strum::Up => Strum::Down,
            }),
            LensKey::Char('d') => self.pick_direction(Strum::Down),
            LensKey::Char('u') => self.pick_direction(Strum::Up),
            LensKey::Char('1') => self.pick_speed(SPEEDS[0]),
            LensKey::Char('2') => self.pick_speed(SPEEDS[1]),
            LensKey::Char('3') => self.pick_speed(SPEEDS[2]),
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        // Unpicked, beats that all roll already keep what they have.
        let mut playing = self.targets.beats.iter().filter(|target| target.plays());
        if !self.picked && playing.all(|target| target.beat.marks.arpeggio.is_some()) {
            return Vec::new();
        }
        let chosen = Some((self.direction, self.speed));
        self.targets
            .beats
            .iter()
            .filter(|target| target.plays())
            .filter(|target| target.beat.marks.arpeggio.map(|a| (a.direction, a.speed)) != chosen)
            .map(|target| {
                Command::SetTechnique(SetTechnique {
                    at: target.at,
                    string: None,
                    to: None,
                    technique: Technique::Arpeggio {
                        direction: self.direction,
                        speed: self.speed,
                    },
                })
            })
            .collect()
    }

    fn removal(&self) -> Vec<Command> {
        self.targets
            .beats
            .iter()
            .filter(|target| target.beat.marks.arpeggio.is_some())
            .map(|target| {
                Command::ClearTechnique(ClearTechnique {
                    at: target.at,
                    string: None,
                    to: None,
                    kind: TechniqueKind::Arpeggio,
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
    use crate::lens::test_song::session_after;
    use crate::{Arpeggio, Fraction};
    use serde_json::json;

    #[test]
    fn an_arpeggio_on_the_cursor_beat_extends_over_the_selection() {
        let marked = json!({"tool": "set_technique", "bar": 1, "pos": "0",
                            "technique": {"type": "arpeggio", "direction": "up",
                                          "speed": "1/16"}});
        let mut session = session_after(&[marked], 0, Fraction::ZERO);
        let focus = session.cursor();
        session.select_range(session.cursor_at(0, 1, None), focus);
        let draft = ArpeggioDraft::open(LensTargets::of(&session)).expect("a beat");
        let mut song = session.document().song().clone();
        for command in draft.commands() {
            crate::execute(&mut song, &command).expect("a lens writes valid commands");
        }
        let beats = song.tracks[0].bars[0].voices[0].beats.iter().take(3);
        let marks: Vec<_> = beats.map(|beat| beat.marks.arpeggio).collect();
        let picked = Some(Arpeggio {
            direction: Strum::Up,
            speed: ArpeggioSpeed::Sixteenth,
        });
        assert_eq!(marks, [picked, picked, None]);
    }
}
