//! Where the amp of one track changes. It follows the written place, so a repeated bar plays
//! with the sound written there each time.

use tabslinger_core::{Fraction, Track};

use super::strikes::Strike;
use crate::player::amp_sound;
use crate::time_map::SAME_TIME_S;
use crate::{SoundChange, TimeMap};

/// The changes within `span`, counted from its start, after the sound the track is mixed with.
pub fn sounds(
    track: &Track,
    strikes: &[Vec<Strike>],
    map: &TimeMap,
    span: (f64, f64),
) -> Vec<SoundChange> {
    let written = track.sounds();
    if !written.changes() {
        return Vec::new();
    }
    let graces = grace_runs(strikes);
    let mut changes: Vec<SoundChange> = Vec::new();
    for (played, bar) in map.played().iter().enumerate() {
        let entering = (Fraction::ZERO, written.at(bar.bar, Fraction::ZERO));
        for &(pos, sound) in [entering].iter().chain(written.marks(bar.bar)) {
            let mark = map.seconds(played, pos);
            // Grace notes before a marked beat belong to it.
            let at = graces
                .iter()
                .filter(|&&(_, beat)| (beat - mark).abs() < SAME_TIME_S)
                .fold(mark, |at, &(grace, _)| at.min(grace));
            if at >= span.1 - SAME_TIME_S {
                continue;
            }
            let change = SoundChange {
                at: (at - span.0).max(0.0),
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

/// `(start of its first grace note, start of the beat)` for each beat with grace notes.
fn grace_runs(strikes: &[Vec<Strike>]) -> Vec<(f64, f64)> {
    let mut runs = Vec::new();
    for voice in strikes {
        let mut first = None;
        for strike in voice {
            if strike.grace {
                first.get_or_insert(strike.start);
            } else if let Some(first) = first.take() {
                runs.push((first, strike.start));
            }
        }
    }
    runs
}
