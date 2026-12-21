//! Revision, authors, history entries and which bars a step touched.

use crate::{Bar, Song, Track};

pub type Revision = u64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Author {
    User,
    Agent,
}

/// Zero-based bar of a track.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct BarRef {
    pub track: usize,
    pub bar: usize,
}

/// What a step changed. Song-level fields, track list, tuning, bar count or any meter
/// change count as every bar of every track (mcp-design "Undo and redo").
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Touched {
    Bars(Vec<BarRef>),
    AllBars,
}

impl Touched {
    pub fn overlaps(&self, other: &Touched) -> bool {
        match (self, other) {
            (Touched::AllBars, Touched::AllBars) => true,
            (Touched::AllBars, Touched::Bars(refs)) | (Touched::Bars(refs), Touched::AllBars) => {
                !refs.is_empty()
            }
            (Touched::Bars(left), Touched::Bars(right)) => {
                left.iter().any(|bar| right.contains(bar))
            }
        }
    }
}

/// A history entry as `get_history` lists it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StepInfo {
    pub revision: Revision,
    pub author: Author,
    pub label: String,
    pub touched: Touched,
    /// False when undone and waiting for redo.
    pub applied: bool,
}

/// `Bars` when equal title, subtitle, tempo, key, track count, names, tunings, bar counts and
/// meters; then the bars that differ. Destructure `Song` and `Track` without `..` so a new field
/// fails to compile here.
pub fn diff_touched(before: &Song, after: &Song) -> Touched {
    let Song {
        title: before_title,
        subtitle: before_subtitle,
        tempo_bpm: before_tempo,
        key: before_key,
        tracks: before_tracks,
    } = before;
    let Song {
        title: after_title,
        subtitle: after_subtitle,
        tempo_bpm: after_tempo,
        key: after_key,
        tracks: after_tracks,
    } = after;
    if before_title != after_title
        || before_subtitle != after_subtitle
        || before_tempo != after_tempo
        || before_key != after_key
        || before_tracks.len() != after_tracks.len()
    {
        return Touched::AllBars;
    }
    for (before_track, after_track) in before_tracks.iter().zip(after_tracks) {
        let Track {
            name: before_name,
            tuning: before_tuning,
            bars: before_bars,
        } = before_track;
        let Track {
            name: after_name,
            tuning: after_tuning,
            bars: after_bars,
        } = after_track;
        if before_name != after_name
            || before_tuning != after_tuning
            || before_bars.len() != after_bars.len()
        {
            return Touched::AllBars;
        }
        if before_bars
            .iter()
            .zip(after_bars)
            .any(|(before_bar, after_bar)| before_bar.meter != after_bar.meter)
        {
            return Touched::AllBars;
        }
    }
    let mut bars = Vec::new();
    for (track_index, (before_track, after_track)) in
        before_tracks.iter().zip(after_tracks).enumerate()
    {
        for (bar_index, (before_bar, after_bar)) in
            before_track.bars.iter().zip(&after_track.bars).enumerate()
        {
            if before_bar != after_bar {
                bars.push(BarRef {
                    track: track_index,
                    bar: bar_index,
                });
            }
        }
    }
    Touched::Bars(bars)
}

/// The before or after state of one history step.
#[derive(Clone, Debug)]
pub(crate) enum Patch {
    Bars(Vec<(BarRef, Bar)>),
    Song(Box<Song>),
}

impl Patch {
    pub(crate) fn apply(&self, song: &mut Song) {
        match self {
            Patch::Bars(entries) => {
                for (bar_ref, bar) in entries {
                    song.tracks[bar_ref.track].bars[bar_ref.bar] = bar.clone();
                }
            }
            Patch::Song(full) => *song = (**full).clone(),
        }
    }
}

/// One undoable step with its before and after patches.
#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub(crate) revision: Revision,
    pub(crate) author: Author,
    pub(crate) label: String,
    pub(crate) touched: Touched,
    pub(crate) before: Patch,
    pub(crate) after: Patch,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BeatContent, TimeSignature, sample_song};

    #[test]
    fn touched_overlaps_matches_bar_refs_and_all_bars() {
        let a = Touched::Bars(vec![BarRef { track: 0, bar: 1 }]);
        let b = Touched::Bars(vec![BarRef { track: 0, bar: 1 }]);
        let c = Touched::Bars(vec![BarRef { track: 0, bar: 2 }]);
        let d = Touched::Bars(vec![BarRef { track: 1, bar: 1 }]);
        assert!(a.overlaps(&b));
        assert!(!a.overlaps(&c));
        assert!(!a.overlaps(&d));
        assert!(Touched::AllBars.overlaps(&Touched::AllBars));
        assert!(Touched::AllBars.overlaps(&a));
        assert!(a.overlaps(&Touched::AllBars));
        assert!(!Touched::AllBars.overlaps(&Touched::Bars(vec![])));
    }

    #[test]
    fn diff_touched_reports_bars_unless_song_structure_changes() {
        let base = sample_song();
        assert_eq!(diff_touched(&base, &base), Touched::Bars(vec![]));

        let mut title = base.clone();
        title.title = "Other".into();
        assert_eq!(diff_touched(&base, &title), Touched::AllBars);

        let mut bars = base.clone();
        let extra = bars.tracks[0].bars[0].clone();
        bars.tracks[0].bars.push(extra);
        assert_eq!(diff_touched(&base, &bars), Touched::AllBars);

        let mut meter = base.clone();
        meter.tracks[0].bars[0].meter = TimeSignature {
            numerator: 3,
            denominator: 4,
        };
        assert_eq!(diff_touched(&base, &meter), Touched::AllBars);

        let mut content = base.clone();
        content.tracks[0].bars[2].voices[0].beats[0].content = BeatContent::Rest;
        assert_eq!(
            diff_touched(&base, &content),
            Touched::Bars(vec![BarRef { track: 0, bar: 2 }])
        );
    }
}
