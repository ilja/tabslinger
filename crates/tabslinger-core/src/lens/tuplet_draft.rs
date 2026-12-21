//! The draft of the tuplet lens: the n:m that a selection, or the cursor beat and the time
//! after it, is squeezed into.

use crate::{
    Command, LensDraft, LensKey, LensTargets, MakeTuplet, RemoveTuplet, TargetBeat, Tuplet,
};

/// The n that a single number key picks.
pub const TUPLET_PRESETS: [u8; 5] = [3, 5, 6, 7, 9];

const MAX_TERM: u32 = 32;

/// The notes whose time n notes take when only n is given: the largest note count of a power
/// of two under n, and three for the duplet and quadruplet of compound time.
fn usual_m(n: u8) -> u8 {
    match n {
        0..=2 | 4 => 3,
        _ => 1 << (n - 1).ilog2(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TupletDraft {
    targets: LensTargets,
    /// The innermost tuplet of the shown beat.
    initial: Option<Tuplet>,
    /// What was typed, such as "7" or "7:4"; empty until a key or a pick.
    text: String,
}

impl TupletDraft {
    /// None without a beat.
    pub fn open(targets: LensTargets) -> Option<Self> {
        let initial = targets.beat()?.beat.duration.tuplets.levels().last();
        Some(Self {
            targets,
            initial,
            text: String::new(),
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The tuplet the draft asks for; None while the typed text is no tuplet.
    pub fn choice(&self) -> Option<Tuplet> {
        if self.text.is_empty() {
            return Some(self.initial.unwrap_or(Tuplet::TRIPLET));
        }
        let (n, m) = self.text.split_once(':').unwrap_or((&self.text, ""));
        let n: u8 = n.parse().ok().filter(|&n| n > 1)?;
        let m = if m.is_empty() {
            usual_m(n)
        } else {
            m.parse().ok()?
        };
        Tuplet::new(n, m)
    }

    pub fn pick(&mut self, n: u8) {
        self.text = n.to_string();
    }

    fn type_digit(&mut self, digit: u32) {
        if let Some((n, m)) = self.text.split_once(':') {
            let joined = m.parse::<u32>().unwrap_or(0) * 10 + digit;
            let m = if joined <= MAX_TERM { joined } else { digit };
            self.text = format!("{n}:{m}");
            return;
        }
        // Only a 1, a 2 or a 3 can start a longer number; a preset key replaces the rest.
        let joins = match self.text.as_str() {
            "1" | "2" => true,
            "3" => digit <= 2,
            _ => false,
        };
        if joins {
            self.text.push_str(&digit.to_string());
        } else {
            self.text = digit.to_string();
        }
    }

    fn type_colon(&mut self) {
        if !self.text.is_empty() && !self.text.contains(':') {
            self.text.push(':');
        }
    }

    /// The beats the tuplet goes on, one (first, last) pair for each bar. Without a
    /// selection that is the cursor beat and the beats that start within n of its lengths.
    fn ranges(&self, n: u8) -> Vec<(&TargetBeat, crate::Fraction)> {
        let beats = &self.targets.beats;
        if !self.targets.selection {
            return beats
                .iter()
                .map(|beat| {
                    let span = beat.beat.duration.length() * crate::Fraction::new(n.into(), 1);
                    let end = beat.at.pos + span;
                    let last = beat.later.iter().take_while(|&&start| start < end).last();
                    (beat, last.copied().unwrap_or(beat.at.pos))
                })
                .collect();
        }
        beats
            .chunk_by(|a, b| {
                (a.at.track, a.at.bar, a.at.voice) == (b.at.track, b.at.bar, b.at.voice)
            })
            .map(|bar| (&bar[0], bar[bar.len() - 1].at.pos))
            .collect()
    }
}

impl LensDraft for TupletDraft {
    fn label(&self) -> &'static str {
        "Tuplet"
    }

    fn press(&mut self, key: LensKey) -> bool {
        match key {
            LensKey::Char(typed) => match typed.to_digit(10) {
                Some(digit) => self.type_digit(digit),
                None if typed == ':' => self.type_colon(),
                None => return false,
            },
            LensKey::Left | LensKey::Right | LensKey::Tab | LensKey::BackTab => {
                let count = TUPLET_PRESETS.len();
                let back = matches!(key, LensKey::Left | LensKey::BackTab);
                let n = self.choice().map(Tuplet::n);
                let at = TUPLET_PRESETS.iter().position(|&preset| Some(preset) == n);
                let next = match at {
                    Some(at) => (at + if back { count - 1 } else { 1 }) % count,
                    None => 0,
                };
                self.pick(TUPLET_PRESETS[next]);
            }
            LensKey::Delete => return self.text.pop().is_some(),
            _ => return false,
        }
        true
    }

    fn commands(&self) -> Vec<Command> {
        // An untouched draft on a beat that is in a tuplet already changes nothing.
        if self.text.is_empty() && self.initial.is_some() {
            return Vec::new();
        }
        let Some(tuplet) = self.choice() else {
            return Vec::new();
        };
        self.ranges(tuplet.n())
            .into_iter()
            .map(|(first, to_pos)| {
                Command::MakeTuplet(MakeTuplet {
                    at: first.at,
                    to_pos,
                    tuplet,
                })
            })
            .collect()
    }

    fn removal(&self) -> Vec<Command> {
        let mut groups: Vec<_> = self
            .targets
            .beats
            .iter()
            .filter_map(|beat| {
                let start = beat.tuplet_start?;
                Some((beat.at.track, beat.at.bar, beat.at.voice, start, beat.at))
            })
            .collect();
        groups.dedup_by_key(|group| (group.0, group.1, group.2, group.3));
        // Later groups first: taking one out moves what comes after it.
        groups
            .into_iter()
            .rev()
            .map(|(.., at)| Command::RemoveTuplet(RemoveTuplet { at }))
            .collect()
    }

    fn edited(&self) -> bool {
        !self.text.is_empty()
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

    fn open() -> TupletDraft {
        // Bar 1 is eight eighths.
        let targets = LensTargets::of(&session_at(0, Fraction::ZERO, 5));
        TupletDraft::open(targets).expect("a beat")
    }

    fn type_keys(draft: &mut TupletDraft, keys: &str) -> Option<String> {
        for key in keys.chars() {
            draft.press(LensKey::Char(key));
        }
        draft.choice().map(|tuplet| tuplet.to_string())
    }

    #[test]
    fn number_keys_pick_common_tuplets_and_a_colon_takes_any_other() {
        let typed = |keys| type_keys(&mut open(), keys);
        assert_eq!(typed("3"), Some("3:2".into()));
        assert_eq!(typed("35"), Some("5:4".into()));
        assert_eq!(typed("9"), Some("9:8".into()));
        assert_eq!(typed("11"), Some("11:8".into()));
        assert_eq!(typed("7:6"), Some("7:6".into()));
        assert_eq!(typed("12:8"), Some("12:8".into()));
        assert_eq!(typed("1"), None);
    }

    #[test]
    fn a_triplet_takes_the_cursor_beat_and_the_two_after_it() {
        let draft = open();
        let song = song_after(&draft.commands());
        let beats = &song.tracks[0].bars[0].voices[0].beats;
        let tuplets = |beat: usize| beats[beat].duration.tuplets.to_string();
        assert_eq!([tuplets(0), tuplets(2), tuplets(3)], ["3:2", "3:2", ""]);
        assert!(draft.removal().is_empty());
    }
}
