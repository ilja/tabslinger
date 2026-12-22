//! Where the amp of one track changes. It follows the written place, so a repeated bar plays
//! with the sound written there each time.

use std::collections::HashMap;

use tabslinger_core::{Fraction, Track};

use super::Span;
use super::strikes::Strike;
use crate::player::amp_sound;
use crate::time_map::SAME_TIME_S;
use crate::{SoundChange, TimeMap};

/// The changes within `span`, counted from its zero, after the sound the track is mixed with.
pub fn sounds(
    track: &Track,
    strikes: &[Vec<Strike>],
    map: &TimeMap,
    span: Span,
) -> Vec<SoundChange> {
    let written = track.sounds();
    if !written.changes() {
        return Vec::new();
    }
    let earliest = earliest_strikes(strikes);
    let mut changes: Vec<SoundChange> = Vec::new();
    for (played, bar) in map.played().iter().enumerate() {
        let entering = (Fraction::ZERO, written.at(bar.bar, Fraction::ZERO));
        for &(pos, sound) in [entering].iter().chain(written.marks(bar.bar)) {
            let mark = map.seconds(played, pos);
            // Grace notes before a marked beat belong to it, and so does a voice that plays a
            // swung pair as written.
            let at = earliest
                .get(&(played, pos))
                .map_or(mark, |&at| mark.min(at));
            if at >= span.end - SAME_TIME_S {
                continue;
            }
            let change = SoundChange {
                at: (at - span.zero).max(0.0),
                sound: amp_sound(sound),
            };
            // Of what lies before the start, and at one time, the last counts.
            match changes.last_mut() {
                Some(last) if change.at - last.at < SAME_TIME_S => *last = change,
                _ => changes.push(change),
            }
        }
    }
    let mut holds = amp_sound(track.mix.sound);
    changes.retain(|change| std::mem::replace(&mut holds, change.sound) != change.sound);
    changes
}

/// When the first note of each written place sounds.
fn earliest_strikes(strikes: &[Vec<Strike>]) -> HashMap<(usize, Fraction), f64> {
    let mut earliest = HashMap::new();
    for strike in strikes.iter().flatten() {
        earliest
            .entry((strike.played, strike.pos))
            .and_modify(|at: &mut f64| *at = at.min(strike.start))
            .or_insert(strike.start);
    }
    earliest
}
