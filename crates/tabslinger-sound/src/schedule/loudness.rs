//! How loud each beat is, from the dynamics and hairpins in score order, so a repeated bar and
//! a start in the middle sound as written.

use tabslinger_core::{Fraction, Hairpin, Track};

use crate::feel::{DYNAMIC_VELOCITY, HAIRPIN_STEPS};

/// Where the dynamics of a track change. Levels count the steps from ppp (0) to fff (7).
pub struct Loudness {
    /// Start of each bar in whole notes from the start of the score.
    bar_starts: Vec<Fraction>,
    /// `(from, level)`: the dynamics written, and where each hairpin arrived.
    steps: Vec<(Fraction, f64)>,
    wedges: Vec<Wedge>,
}

#[derive(Clone, Copy)]
struct Wedge {
    from: Fraction,
    to: Fraction,
    levels: (f64, f64),
}

/// The level of a track without any dynamic: mf.
const PLAIN_LEVEL: f64 = 4.0;

impl Loudness {
    pub fn of(track: &Track) -> Self {
        let mut bar_starts = Vec::with_capacity(track.bars.len());
        let mut at = Fraction::ZERO;
        let mut steps = Vec::new();
        let mut hairpins: Vec<(Fraction, Fraction, Hairpin)> = Vec::new();
        for bar in &track.bars {
            bar_starts.push(at);
            let mut length = Fraction::ZERO;
            for voice in &bar.voices {
                let mut pos = at;
                for beat in &voice.beats {
                    let end = pos + beat.duration.length();
                    if let Some(dynamic) = beat.marks.dynamic {
                        steps.push((pos, level_of(dynamic)));
                    }
                    if let Some(hairpin) = beat.marks.hairpin {
                        // Neighbouring beats with the same hairpin are one wedge.
                        match hairpins
                            .iter_mut()
                            .find(|wedge| wedge.1 == pos && wedge.2 == hairpin)
                        {
                            Some(wedge) => wedge.1 = end,
                            None => hairpins.push((pos, end, hairpin)),
                        }
                    }
                    pos = end;
                }
                length = length.max(pos - at);
            }
            at = at + length;
        }
        steps.sort_by_key(|step| step.0);
        hairpins.sort_by_key(|wedge| wedge.0);
        let mut loudness = Self {
            bar_starts,
            steps,
            wedges: Vec::new(),
        };
        for (from, to, hairpin) in hairpins {
            loudness.add_wedge(from, to, hairpin);
        }
        loudness
    }

    /// The velocity of a plain note at `pos` of bar `bar`.
    pub fn velocity(&self, bar: usize, pos: Fraction) -> f64 {
        let level = self.level(self.bar_starts[bar] + pos).clamp(0.0, 7.0);
        let below = level.floor() as usize;
        let above = level.ceil() as usize;
        let (low, high) = (DYNAMIC_VELOCITY[below].1, DYNAMIC_VELOCITY[above].1);
        low + (high - low) * (level - level.floor())
    }

    fn level(&self, at: Fraction) -> f64 {
        let wedge = self
            .wedges
            .iter()
            .rev()
            .find(|wedge| wedge.from <= at && at < wedge.to);
        if let Some(wedge) = wedge {
            let share = (at - wedge.from).as_f64() / (wedge.to - wedge.from).as_f64();
            let (from, to) = wedge.levels;
            return from + (to - from) * share;
        }
        let before = self.steps.partition_point(|step| step.0 <= at);
        before
            .checked_sub(1)
            .map_or(PLAIN_LEVEL, |index| self.steps[index].1)
    }

    /// A wedge goes to the next dynamic when one is written in its direction before it ends,
    /// else two steps.
    fn add_wedge(&mut self, from: Fraction, to: Fraction, hairpin: Hairpin) {
        let direction = match hairpin {
            Hairpin::Crescendo => 1.0,
            Hairpin::Diminuendo => -1.0,
        };
        let start = self.level(from);
        let written = self
            .steps
            .iter()
            .find(|step| step.0 > from && step.0 <= to && (step.1 - start) * direction > 0.0);
        let end = written.map_or(start + HAIRPIN_STEPS * direction, |step| step.1);
        let end = end.clamp(0.0, 7.0);
        self.wedges.push(Wedge {
            from,
            to,
            levels: (start, end),
        });
        // The level stays where the wedge arrived, unless a dynamic is written there.
        let index = self.steps.partition_point(|step| step.0 < to);
        if self.steps.get(index).is_none_or(|step| step.0 != to) {
            self.steps.insert(index, (to, end));
        }
    }
}

fn level_of(dynamic: tabslinger_core::Dynamic) -> f64 {
    DYNAMIC_VELOCITY
        .iter()
        .position(|&(written, _)| written == dynamic)
        .expect("every dynamic has a velocity") as f64
}
