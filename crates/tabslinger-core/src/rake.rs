//! The rake: the pick is dragged across muted strings in one motion and lands on the beat's
//! note. Which strings it crosses follows from the notes of the beat, so it stays right when
//! they move.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::bounded::bounded_u8;
use crate::{Beat, Strum};

bounded_u8!(
    /// How many muted strings the pick crosses, 1 to 5.
    RakeStrings,
    1,
    5
);

impl Default for RakeStrings {
    fn default() -> Self {
        Self(3)
    }
}

/// A rake before a beat.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rake {
    /// down starts at the lower-sounding strings and moves toward the note, up starts at the
    /// higher-sounding ones.
    pub direction: Strum,
    /// Default 3. With fewer strings beside the note, those are raked.
    #[serde(default)]
    pub strings: RakeStrings,
}

/// The strings beside the outermost note of `notes` on the side `direction` comes from, at most
/// `count` of them, in the order the pick meets them.
fn beside(notes: impl Iterator<Item = u8>, direction: Strum, count: u8) -> Vec<u8> {
    match direction {
        // The lower-sounding strings have the higher numbers.
        Strum::Down => notes.max().map_or_else(Vec::new, |lowest| {
            (lowest + 1..=lowest.saturating_add(count).min(6))
                .rev()
                .collect()
        }),
        Strum::Up => notes.min().map_or_else(Vec::new, |highest| {
            (highest.saturating_sub(count).max(1)..highest).collect()
        }),
    }
}

impl Beat {
    /// How many strings lie beside the beat's notes for a rake in `direction`.
    pub fn rake_room(&self, direction: Strum) -> u8 {
        let notes = self.content.notes().map(|note| note.string);
        let room = beside(notes, direction, RakeStrings(5).get()).len();
        u8::try_from(room).expect("at most five strings")
    }

    /// The strings the beat's rake crosses, in playing order. None without a rake, without a
    /// string beside the notes, or beside another way of the picking hand to start the beat.
    pub fn raked_strings(&self) -> Vec<u8> {
        let marks = &self.marks;
        let scraped = self
            .content
            .notes()
            .any(|note| note.marks.pick_scrape.is_some());
        let other = marks.strum.is_some()
            || marks.rasgueado.is_some()
            || marks.arpeggio.is_some()
            || marks.pick_stroke.is_some()
            || !marks.grace.is_empty()
            || scraped;
        let Some(rake) = marks.rake.filter(|_| !other) else {
            return Vec::new();
        };
        let notes = self.content.notes().map(|note| note.string);
        beside(notes, rake.direction, rake.strings.get())
    }
}

#[cfg(test)]
mod tests;
