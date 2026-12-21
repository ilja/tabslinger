//! The times of a prepared song: its played bars, their beats, and the same written place in
//! the song after an edit.

use tabslinger_core::{BarId, Fraction, Song, TimeSignature};

use crate::time_map::SAME_TIME_S;
use crate::{Place, SongPos, Speed, TimeMap};

/// One beat of the meter, for the metronome.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub at: f64,
    /// The first beat of its bar.
    pub accent: bool,
}

/// The bar of clicks before play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CountIn {
    pub beats: u8,
    /// Seconds of one beat.
    pub beat: f64,
}

#[derive(Debug)]
pub struct Timeline {
    map: TimeMap,
    /// Per bar of the song.
    bar_ids: Vec<BarId>,
    meters: Vec<TimeSignature>,
    clicks: Vec<Click>,
}

impl Timeline {
    /// `bar_ids` names each bar of `song` across edits.
    pub fn new(song: &Song, bar_ids: Vec<BarId>, speed: Speed) -> Self {
        let map = TimeMap::new(song, speed);
        let meters: Vec<TimeSignature> = song.bars.iter().map(|bar| bar.meter).collect();
        let mut clicks = Vec::new();
        for (played, bar) in map.played().iter().enumerate() {
            let meter = meters[bar.bar];
            clicks.extend((0..meter.numerator).map(|beat| Click {
                at: map.seconds(played, Fraction::new(beat.into(), meter.denominator.into())),
                accent: beat == 0,
            }));
        }
        Self {
            map,
            bar_ids,
            meters,
            clicks,
        }
    }

    pub fn map(&self) -> &TimeMap {
        &self.map
    }

    pub fn total(&self) -> f64 {
        self.map.total()
    }

    pub fn clicks(&self) -> &[Click] {
        &self.clicks
    }

    /// One bar of beats in the meter and pace at `seconds`.
    pub fn count_in(&self, seconds: f64) -> Option<CountIn> {
        let place = self.map.at(seconds)?;
        let meter = self.meters[place.bar];
        Some(CountIn {
            beats: meter.numerator,
            beat: self.map.whole_seconds(place.played) / f64::from(meter.denominator),
        })
    }

    /// The time of `pos` the first time the repeats reach it; a bar they never reach counts as
    /// the next one they do, and the end of the song when there is none.
    pub fn seconds_of(&self, pos: SongPos) -> f64 {
        self.map.span(pos, None).0
    }

    /// Whole notes from the start of the song to `seconds`, as the written place there.
    pub fn place(&self, seconds: f64) -> Option<Place> {
        self.map.at(seconds)
    }

    fn bar_index(&self, id: BarId) -> Option<usize> {
        self.bar_ids.iter().position(|&bar| bar == id)
    }
}

/// The time in `new` of the written place that sounds at `seconds` in `old`, on the same pass
/// of its repeats. A deleted bar gives the start of the next bar that stayed, and None when none
/// did. Never allocates.
pub fn relocate(old: &Timeline, new: &Timeline, seconds: f64) -> Option<f64> {
    let Some(place) = old.map.at(seconds) else {
        return Some((new.total() + (seconds - old.total())).max(0.0));
    };
    let played = old.map.played()[place.played];
    if let Some(bar) = new.bar_index(old.bar_ids[place.bar]) {
        let found = new
            .map
            .played()
            .iter()
            .position(|other| other.bar == bar && other.pass == played.pass)
            .or_else(|| new.map.first_played(bar));
        if let Some(found) = found {
            let time = new.map.seconds_within(found, place.pos);
            // The same time to the sample when nothing before it changed.
            return Some(if (time - seconds).abs() < SAME_TIME_S * 1e3 {
                seconds
            } else {
                time
            });
        }
    }
    old.bar_ids[place.bar + 1..]
        .iter()
        .find_map(|&id| new.map.first_played(new.bar_index(id)?))
        .map(|played| new.map.seconds(played, Fraction::ZERO))
}
