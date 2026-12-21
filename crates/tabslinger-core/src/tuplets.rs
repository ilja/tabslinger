//! Tuplets: the ratios a duration carries, and the groups they form in a voice.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Beat, Fraction, Voice};

/// `n` notes in the time of `m`: "3:2" is a triplet. Both are 1 to 32.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Tuplet {
    n: u8,
    m: u8,
}

impl Tuplet {
    pub const TRIPLET: Self = Self { n: 3, m: 2 };
    const MAX_TERM: u8 = 32;

    pub fn new(n: u8, m: u8) -> Option<Self> {
        let terms = 1..=Self::MAX_TERM;
        (terms.contains(&n) && terms.contains(&m)).then_some(Self { n, m })
    }

    pub fn n(self) -> u8 {
        self.n
    }

    pub fn m(self) -> u8 {
        self.m
    }

    /// What a written length is multiplied by: m/n.
    fn ratio(self) -> Fraction {
        Fraction::new(self.m.into(), self.n.into())
    }
}

impl fmt::Display for Tuplet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.n, self.m)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{0:?} is not a tuplet such as 3:2 (n and m 1 to 32), nested outer first such as 3:2/5:4")]
pub struct ParseTupletError(String);

impl FromStr for Tuplet {
    type Err = ParseTupletError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        text.split_once(':')
            .and_then(|(n, m)| Tuplet::new(n.parse().ok()?, m.parse().ok()?))
            .ok_or_else(|| ParseTupletError(text.to_string()))
    }
}

/// The tuplets of one duration, outermost first: at most three, and their lengths stay on
/// the time grid.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub struct Tuplets([Option<Tuplet>; Tuplets::MAX_DEPTH]);

impl Tuplets {
    pub const MAX_DEPTH: usize = 3;
    pub const NONE: Self = Self([None; Self::MAX_DEPTH]);

    /// None when there are more than three levels or their product leaves the time grid.
    pub fn new(levels: impl IntoIterator<Item = Tuplet>) -> Option<Self> {
        let mut tuplets = Self::NONE;
        let mut slots = tuplets.0.iter_mut();
        for level in levels {
            *slots.next()? = Some(level);
        }
        tuplets.ratio().divides_tuplet_grid().then_some(tuplets)
    }

    pub fn levels(self) -> impl Iterator<Item = Tuplet> {
        self.0.into_iter().flatten()
    }

    pub fn depth(self) -> usize {
        self.levels().count()
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }

    pub fn get(self, level: usize) -> Option<Tuplet> {
        self.0.get(level).copied().flatten()
    }

    /// The outer `depth` levels.
    pub fn outer(self, depth: usize) -> Self {
        let mut outer = self;
        for slot in outer.0.iter_mut().skip(depth) {
            *slot = None;
        }
        outer
    }

    /// With `tuplet` as the new level `level`; deeper levels move inward.
    pub fn inserted(self, level: usize, tuplet: Tuplet) -> Option<Self> {
        let outer = self.levels().take(level);
        let inner = self.levels().skip(level);
        Self::new(outer.chain([tuplet]).chain(inner))
    }

    /// Without level `level`.
    pub fn removed(self, level: usize) -> Self {
        let kept = self
            .levels()
            .enumerate()
            .filter(|&(index, _)| index != level)
            .map(|(_, tuplet)| tuplet);
        Self::new(kept).unwrap_or(Self::NONE)
    }

    /// The product of every m/n.
    pub fn ratio(self) -> Fraction {
        self.ratio_from(0)
    }

    /// The product of m/n of level `level` and the levels inside it.
    fn ratio_from(self, level: usize) -> Fraction {
        self.levels()
            .skip(level)
            .fold(Fraction::new(1, 1), |ratio, tuplet| ratio * tuplet.ratio())
    }
}

impl From<Tuplet> for Tuplets {
    fn from(tuplet: Tuplet) -> Self {
        let mut levels = Self::NONE;
        levels.0[0] = Some(tuplet);
        levels
    }
}

impl fmt::Display for Tuplets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, tuplet) in self.levels().enumerate() {
            let separator = if index == 0 { "" } else { "/" };
            write!(f, "{separator}{tuplet}")?;
        }
        Ok(())
    }
}

impl FromStr for Tuplets {
    type Err = ParseTupletError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let levels = text
            .split('/')
            .map(Tuplet::from_str)
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(levels).ok_or_else(|| ParseTupletError(text.to_string()))
    }
}

macro_rules! serde_as_text {
    ($type:ident, $name:literal, $pattern:literal, $description:literal) => {
        impl Serialize for $type {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $type {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                text.parse().map_err(serde::de::Error::custom)
            }
        }

        impl JsonSchema for $type {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> Cow<'static, str> {
                $name.into()
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({
                    "type": "string",
                    "pattern": $pattern,
                    "description": $description
                })
            }
        }
    };
}

serde_as_text!(
    Tuplet,
    "Tuplet",
    "^[0-9]+:[0-9]+$",
    "n notes in the time of m, e.g. 3:2; 1 to 32."
);
serde_as_text!(
    Tuplets,
    "Tuplets",
    "^[0-9]+:[0-9]+(/[0-9]+:[0-9]+){0,2}$",
    "A tuplet n:m such as 3:2; nested tuplets outer first, such as 3:2/5:4."
);

/// One bracket: beats `first_beat ..= last_beat` of a voice, `level` 0 the outermost.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TupletGroup {
    pub level: usize,
    pub first_beat: usize,
    pub last_beat: usize,
    pub n: u8,
    pub m: u8,
}

/// The tuplet groups of one bar's voice, outer before inner. A group takes beats with the
/// same tuplets down to its level and closes when its written length is n times a note value
/// no shorter than its shortest beat.
pub fn tuplet_groups(voice: &Voice) -> Vec<TupletGroup> {
    let beats = &voice.beats;
    let mut groups = Vec::new();
    let mut index = 0;
    while index < beats.len() {
        index = match beats[index].duration.tuplets.get(0) {
            Some(_) => close_group(beats, index, 0, &mut groups),
            None => index + 1,
        };
    }
    groups.sort_by_key(|group| (group.first_beat, group.level));
    groups
}

/// Add the group of `level` that starts at beat `first`, and its inner groups. Returns the
/// index after it.
fn close_group(beats: &[Beat], first: usize, level: usize, groups: &mut Vec<TupletGroup>) -> usize {
    let shared = beats[first].duration.tuplets.outer(level + 1);
    let tuplet = shared.get(level).expect("a group starts on its tuplet");
    let mut written = Fraction::ZERO;
    let mut shortest = beats[first].duration.base;
    let mut end = first;
    while end < beats.len() && beats[end].duration.tuplets.outer(level + 1) == shared {
        let next = match beats[end].duration.tuplets.get(level + 1) {
            Some(_) => close_group(beats, end, level + 1, groups),
            None => end + 1,
        };
        for beat in &beats[end..next] {
            let duration = beat.duration;
            written = written + duration.written() * duration.tuplets.ratio_from(level + 1);
            shortest = shortest.min(duration.base);
        }
        end = next;
        let unit = written / Fraction::new(tuplet.n.into(), 1);
        if unit.numer() == 1 && unit.denom().count_ones() == 1 && unit >= shortest {
            break;
        }
    }
    groups.push(TupletGroup {
        level,
        first_beat: first,
        last_beat: end - 1,
        n: tuplet.n,
        m: tuplet.m,
    });
    end
}

#[cfg(test)]
mod tests;
