//! Warnings for music a guitarist cannot play as written. Few and trustworthy: every rule
//! leaves out the cases where a player has a way round, so a warning is rarely wrong.
//!
//! | Code | Warns when | Left out |
//! |---|---|---|
//! | `stretch` | Fretted notes sounding together cover more than 5 frets (lowest at fret 1 to 4), 6 (5 to 11) or 7 (12 and up), capo included. | Open, muted and tapped notes. |
//! | `too_many_fingers` | They need more than 4 fingers, barres counted as one, a written barre too; 5 with a note on string 6 (thumb). | Open, muted and tapped notes. |
//! | `string_conflict` | Two voices need different frets on one string at the same time. | Tapped and muted notes. |
//! | `fast_shift` | The hand jumps more than 7 frets between directly following fretted beats in under 80 ms. | Beats with an open string, a natural harmonic or a tap, rests between, slides. |
//! | `let_ring_conflict` | A let-ring note is cut by another fret on its string inside its let-ring run. | Hammer-ons, pull-offs, slides and ties. |
//! | `bend_range` | A bend above a whole tone on strings 4 to 6 below fret 5, or above 3 semitones anywhere. | Whammy bar moves. |
//!
//! "Let ring" is not counted as sounding together: the player may let go.

mod chords;
mod lines;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use serde::Serialize;

use crate::{Attack, BarRef, Fraction, Fret, Note, Song, Touched, Track};

/// (lowest fretted fret from, most frets a hand covers there), highest first.
const STRETCH_LIMITS: [(u8, u8); 3] = [(12, 7), (5, 6), (1, 5)];
/// Fretting fingers without the thumb.
const FINGERS: usize = 4;
const MAX_SHIFT_FRETS: u8 = 7;
const MIN_SHIFT_SECONDS: f64 = 0.080;
/// Strings from here to 6 are hard to bend low on the neck.
const HEAVY_STRINGS_FROM: u8 = 4;
const HEAVY_BEND_FRET: u8 = 5;
/// Quarter tones: a whole tone, and 3 semitones.
const HEAVY_BEND_LIMIT: i8 = 4;
const BEND_LIMIT: i8 = 6;

/// One playability warning, numbered as MCP numbers it.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct PlayabilityWarning {
    pub code: &'static str,
    pub track: u32,
    pub bar: u32,
    pub voice: u32,
    pub pos: Fraction,
    pub message: String,
}

/// Warnings for the touched bars, in track, bar and time order. A warning about two beats is
/// reported when either of them is in a touched bar, at the later one.
pub fn playability_warnings(song: &Song, touched: &Touched) -> Vec<PlayabilityWarning> {
    let selected: Option<BTreeSet<BarRef>> = match touched {
        Touched::AllBars => None,
        Touched::Bars(refs) => Some(refs.iter().copied().collect()),
    };
    let mut found = Vec::new();
    for (index, track) in song.tracks.iter().enumerate() {
        let mut report = Report {
            track: index,
            selected: selected.as_ref(),
            found: &mut found,
        };
        chords::check(track, &mut report);
        lines::check(song, track, &mut report);
    }
    found.sort_by_key(|warning| (warning.track, warning.bar, warning.pos, warning.voice));
    found
}

/// A place in one track, all zero-based.
#[derive(Clone, Copy, Debug)]
struct Place {
    bar: usize,
    voice: usize,
    pos: Fraction,
}

/// Collects the warnings of one track.
struct Report<'a> {
    track: usize,
    selected: Option<&'a BTreeSet<BarRef>>,
    found: &'a mut Vec<PlayabilityWarning>,
}

impl Report<'_> {
    fn wants(&self, bar: usize) -> bool {
        let track = self.track;
        self.selected
            .is_none_or(|bars| bars.contains(&BarRef { track, bar }))
    }

    fn add(&mut self, code: &'static str, place: Place, message: String) {
        let number = |index: usize| u32::try_from(index).expect("index fits u32") + 1;
        self.found.push(PlayabilityWarning {
            code,
            track: number(self.track),
            bar: number(place.bar),
            voice: number(place.voice),
            pos: place.pos,
            message,
        });
    }
}

fn is_tapped(note: Note) -> bool {
    note.marks.attack == Some(Attack::Tap)
}

/// The fret a fretting finger holds: None for open, muted and tapped notes.
fn held_fret(note: Note) -> Option<u8> {
    match note.fret {
        Fret::Number(fret) if fret > 0 && !is_tapped(note) => Some(fret),
        _ => None,
    }
}

/// The fret counted from the nut.
fn neck_fret(track: &Track, fret: u8) -> u8 {
    fret.saturating_add(track.capo)
}
