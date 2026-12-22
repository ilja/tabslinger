//! Where each played bar lies in time, for the playhead and for playing from a place.

use std::collections::BTreeSet;

use tabslinger_core::{Fraction, Song, Voice};

use crate::feel::FERMATA_STRETCH;
use crate::lead_in::lead_in_seconds;
use crate::swing::SwingGrid;
use crate::{PlayedBar, play_order};

/// Times closer than this are one moment.
pub(crate) const SAME_TIME_S: f64 = 1e-9;

/// How fast the song plays: 1 is as written, 0.5 half as fast. Pitch stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed(f64);

impl Speed {
    pub const MIN: f64 = 0.1;
    pub const MAX: f64 = 4.0;

    /// None outside `MIN ..= MAX`.
    pub fn new(factor: f64) -> Option<Self> {
        (Self::MIN..=Self::MAX)
            .contains(&factor)
            .then_some(Self(factor))
    }
}

impl Default for Speed {
    fn default() -> Self {
        Self(1.0)
    }
}

/// A written place: a bar of the song, from 0, and a position in it in whole notes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SongPos {
    pub bar: usize,
    pub pos: Fraction,
}

impl Default for SongPos {
    /// The start of the song.
    fn default() -> Self {
        Self {
            bar: 0,
            pos: Fraction::ZERO,
        }
    }
}

/// The place that sounds at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Index into the played bars.
    pub played: usize,
    pub bar: usize,
    /// Whole notes from the start of the bar.
    pub pos: f64,
}

/// The time inside one written bar, the same each time it is played.
#[derive(Debug)]
struct BarShape {
    length: Fraction,
    /// Seconds of a whole note outside a fermata.
    whole: f64,
    /// `(sounding position, seconds from the bar start)` where the pace changes, from the start
    /// of the bar to its end.
    points: Vec<(Fraction, f64)>,
    swing: Option<SwingGrid>,
}

impl BarShape {
    /// Bar `index`: as long as its meter or its longest voice, held under fermatas.
    fn of(song: &Song, index: usize, speed: Speed) -> Self {
        let master = &song.bars[index];
        let whole = 240.0 / f64::from(master.tempo_bpm) / speed.0;
        let mut length = master.meter.length();
        let mut held = Vec::new();
        let voices = song
            .tracks
            .iter()
            .flat_map(|track| &track.bars[index].voices);
        for voice in voices {
            let mut pos = Fraction::ZERO;
            for beat in &voice.beats {
                let end = pos + beat.duration.length();
                if beat.marks.fermata {
                    held.push((pos, end));
                }
                pos = end;
            }
            length = length.max(pos);
        }
        let swing = SwingGrid::of(master.swing, master.meter, length);
        if let Some(swing) = swing {
            for (from, to) in &mut held {
                (*from, *to) = (swing.sounding(*from), swing.sounding(*to));
            }
        }
        let mut edges: Vec<Fraction> = held.iter().flat_map(|&(from, to)| [from, to]).collect();
        edges.extend([Fraction::ZERO, length]);
        edges.sort_unstable();
        edges.dedup();
        let mut points = vec![(Fraction::ZERO, 0.0)];
        for edge in edges.windows(2) {
            let fermata = held
                .iter()
                .any(|&(from, to)| from <= edge[0] && edge[1] <= to);
            let stretch = if fermata { FERMATA_STRETCH } else { 1.0 };
            let before = points.last().expect("starts with a point").1;
            let seconds = (edge[1] - edge[0]).as_f64() * whole * stretch;
            points.push((edge[1], before + seconds));
        }
        Self {
            length,
            whole,
            points,
            swing,
        }
    }

    fn seconds(&self) -> f64 {
        self.points.last().expect("starts with a point").1
    }

    /// Seconds from the bar start to the written position `pos`, held to the bar.
    fn seconds_at(&self, pos: Fraction) -> f64 {
        self.seconds_at_sounding(self.swing.map_or(pos, |swing| swing.sounding(pos)))
    }

    fn seconds_at_sounding(&self, pos: Fraction) -> f64 {
        let pos = pos.max(Fraction::ZERO).min(self.length);
        let next = self.points.partition_point(|point| point.0 < pos).max(1);
        let ((from, start), (to, end)) = (self.points[next - 1], self.points[next]);
        start + (end - start) * ((pos - from).as_f64() / (to - from).as_f64())
    }

    /// [`Self::seconds_at`] for a position between two written ones.
    fn seconds_at_f64(&self, pos: f64) -> f64 {
        let pos = pos.clamp(0.0, self.length.as_f64());
        let pos = self.swing.map_or(pos, |swing| swing.sounding_f64(pos));
        let next = self
            .points
            .partition_point(|point| point.0.as_f64() < pos)
            .clamp(1, self.points.len() - 1);
        let ((from, start), (to, end)) = (self.points[next - 1], self.points[next]);
        start + (end - start) * ((pos - from.as_f64()) / (to - from).as_f64())
    }

    /// The written position that sounds `seconds` after the bar start.
    fn pos_at(&self, seconds: f64) -> f64 {
        let next = self
            .points
            .partition_point(|point| point.1 <= seconds)
            .clamp(1, self.points.len() - 1);
        let ((from, start), (to, end)) = (self.points[next - 1], self.points[next]);
        let pos = from.as_f64() + (to - from).as_f64() * ((seconds - start) / (end - start));
        self.swing.map_or(pos, |swing| swing.written_f64(pos))
    }
}

/// The played bars of a song with their times. It is the same for every track.
#[derive(Debug)]
pub struct TimeMap {
    shapes: Vec<BarShape>,
    played: Vec<PlayedBar>,
    /// Start of each played bar, then the end of the last. The first starts after the lead-in
    /// of the song's first beat.
    starts: Vec<f64>,
}

impl TimeMap {
    pub fn new(song: &Song, speed: Speed) -> Self {
        let shapes: Vec<BarShape> = (0..song.bars.len())
            .map(|index| BarShape::of(song, index, speed))
            .collect();
        let played = play_order(song);
        let mut starts = Vec::with_capacity(played.len() + 1);
        let mut at = played.first().map_or(0.0, |first| {
            lead_in_seconds(song, first.bar, Fraction::ZERO, shapes[first.bar].whole)
        });
        starts.push(at);
        for bar in &played {
            at += shapes[bar.bar].seconds();
            starts.push(at);
        }
        Self {
            shapes,
            played,
            starts,
        }
    }

    /// The bars in playing order.
    pub fn played(&self) -> &[PlayedBar] {
        &self.played
    }

    /// Seconds the whole song lasts.
    pub fn total(&self) -> f64 {
        self.starts[self.played.len()]
    }

    /// The time of position `pos` in played bar `played`.
    pub fn seconds(&self, played: usize, pos: Fraction) -> f64 {
        self.starts[played] + self.shape(played).seconds_at(pos)
    }

    /// The time of a position between two written ones, as [`Self::at`] gives them.
    pub fn seconds_within(&self, played: usize, pos: f64) -> f64 {
        self.starts[played] + self.shape(played).seconds_at_f64(pos)
    }

    /// The place that sounds at `seconds`; None before the start and from the end on.
    pub fn at(&self, seconds: f64) -> Option<Place> {
        if !(0.0..self.total()).contains(&seconds) {
            return None;
        }
        let played = self
            .starts
            .partition_point(|&start| start <= seconds + SAME_TIME_S)
            .saturating_sub(1);
        let bar = self.played.get(played)?.bar;
        let pos = self
            .shape(played)
            .pos_at((seconds - self.starts[played]).max(0.0));
        Some(Place { played, bar, pos })
    }

    /// The first time bar `bar` of the song is played.
    pub fn first_played(&self, bar: usize) -> Option<usize> {
        self.played.iter().position(|played| played.bar == bar)
    }

    /// The times of the beats of `voice` in played bar `played`.
    pub(crate) fn voice_times(&self, played: usize, voice: &Voice) -> VoiceTimes<'_> {
        let shape = self.shape(played);
        VoiceTimes {
            start: self.starts[played],
            as_written: shape
                .swing
                .map(|swing| swing.tuplet_pairs(voice))
                .unwrap_or_default(),
            shape,
        }
    }

    /// Seconds of a whole note in played bar `played`.
    pub(crate) fn whole_seconds(&self, played: usize) -> f64 {
        self.shape(played).whole
    }

    /// The times of `from` and of the first `to` after it. A bar the repeats never reach counts
    /// as the next one they do.
    pub(crate) fn span(&self, from: SongPos, to: Option<SongPos>) -> (f64, f64) {
        let Some((first, pos)) = self.resolve(from) else {
            return (self.total(), self.total());
        };
        let start = self.seconds(first, pos);
        let end = to.and_then(|to| {
            let after = self.played[first..]
                .iter()
                .position(|played| played.bar == to.bar)?;
            Some(self.seconds(first + after, to.pos))
        });
        (start, end.unwrap_or(self.total()).max(start))
    }

    /// How much before `from` the sound starts when play starts there.
    pub(crate) fn lead_in(&self, song: &Song, from: SongPos) -> f64 {
        self.resolve(from).map_or(0.0, |(played, pos)| {
            let bar = self.played[played].bar;
            lead_in_seconds(song, bar, pos, self.whole_seconds(played))
        })
    }

    /// The played bar and position where play from `from` starts; None past the last.
    fn resolve(&self, from: SongPos) -> Option<(usize, Fraction)> {
        let first = self
            .first_played(from.bar)
            .or_else(|| self.played.iter().position(|played| played.bar > from.bar))?;
        let pos = if self.played[first].bar == from.bar {
            from.pos
        } else {
            Fraction::ZERO
        };
        Some((first, pos))
    }

    fn shape(&self, played: usize) -> &BarShape {
        &self.shapes[self.played[played].bar]
    }
}

/// The times of one voice in one played bar. They differ from the bar's where the voice plays a
/// swung pair as written, and meet them again at both ends of the pair.
pub(crate) struct VoiceTimes<'map> {
    shape: &'map BarShape,
    start: f64,
    as_written: BTreeSet<i128>,
}

impl VoiceTimes<'_> {
    pub(crate) fn seconds(&self, pos: Fraction) -> f64 {
        let Some((swing, pair)) = self.written_pair(pos) else {
            return self.start + self.shape.seconds_at(pos);
        };
        let (from, to) = swing.bounds(pair);
        let (early, late) = (self.shape.seconds_at(from), self.shape.seconds_at(to));
        self.start + early + (late - early) * ((pos - from) / (to - from)).as_f64()
    }

    /// How much longer than written the beat from `from` to `to` sounds.
    pub(crate) fn stretch(&self, from: Fraction, to: Fraction) -> f64 {
        let Some(swing) = self.shape.swing else {
            return 1.0;
        };
        let sounding = |pos| match self.written_pair(pos) {
            Some(_) => pos,
            None => swing.sounding(pos),
        };
        ((sounding(to) - sounding(from)) / (to - from)).as_f64()
    }

    fn written_pair(&self, pos: Fraction) -> Option<(SwingGrid, i128)> {
        let swing = self.shape.swing?;
        let pair = swing.pair_of(pos)?;
        self.as_written.contains(&pair).then_some((swing, pair))
    }
}
