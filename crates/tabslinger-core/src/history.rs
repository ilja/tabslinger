//! Revision, authors, history entries and which bars a step touched.

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};

use crate::changed_bars::BarOrigins;
use crate::{Bar, Song, Track};

pub type Revision = u64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Author {
    User,
    Agent,
}

impl Serialize for Author {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(match self {
            Author::User => "user",
            Author::Agent => "agent",
        })
    }
}

impl std::fmt::Display for Author {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Author::User => "user",
            Author::Agent => "agent",
        })
    }
}

impl JsonSchema for Author {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Author".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "enum": ["user", "agent"],
            "description": "Who made a history step."
        })
    }
}

/// What made a history entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum StepKind {
    /// A command, a batch or a folded key run.
    Edit,
    /// An agent undo of the edit with revision `of`, applied as a new entry.
    Undo { of: Revision },
    /// An agent redo of the edit with revision `of`, applied as a new entry.
    Redo { of: Revision },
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
    /// Both sets of bars; `AllBars` absorbs. `Bars` come out sorted and deduplicated.
    pub fn union(&self, other: &Touched) -> Touched {
        match (self, other) {
            (Touched::AllBars, _) | (_, Touched::AllBars) => Touched::AllBars,
            (Touched::Bars(left), Touched::Bars(right)) => {
                let mut bars = Vec::with_capacity(left.len() + right.len());
                bars.extend(left.iter().copied());
                bars.extend(right.iter().copied());
                bars.sort_unstable();
                bars.dedup();
                Touched::Bars(bars)
            }
        }
    }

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
    /// False when the user's linear undo took it back and it waits for redo.
    pub applied: bool,
    pub kind: StepKind,
    /// True for an agent `Edit` that an applied agent undo currently reverts.
    pub undone: bool,
}

/// One track's touched bars, 1-based, as replies print them: `{"track":1,"bars":[2,3]}`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrackBars {
    pub track: u32,
    pub bars: Vec<u32>,
}

/// `Bars` grouped by track, tracks and bars ascending. `AllBars` lists every bar of every
/// track of `song` (the song after the change).
pub fn touched_bars(touched: &Touched, song: &Song) -> Vec<TrackBars> {
    match touched {
        Touched::AllBars => song
            .tracks
            .iter()
            .enumerate()
            .map(|(track, data)| TrackBars {
                track: u32::try_from(track).expect("track index fits u32") + 1,
                bars: (1..=u32::try_from(data.bars.len()).expect("bar count fits u32")).collect(),
            })
            .collect(),
        Touched::Bars(refs) => {
            let mut grouped: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
            for bar_ref in refs {
                let track = u32::try_from(bar_ref.track).expect("track index fits u32") + 1;
                let bar = u32::try_from(bar_ref.bar).expect("bar index fits u32") + 1;
                grouped.entry(track).or_default().push(bar);
            }
            grouped
                .into_iter()
                .map(|(track, mut bars)| {
                    bars.sort_unstable();
                    bars.dedup();
                    TrackBars { track, bars }
                })
                .collect()
        }
    }
}

/// `Bars` when equal title, subtitle, artist, master bars, track count, names, instruments,
/// tunings, capos and bar counts; then the bars that differ. Destructure `Song` and `Track` without `..` so a new field
/// fails to compile here.
pub fn diff_touched(before: &Song, after: &Song) -> Touched {
    let Song {
        title: before_title,
        subtitle: before_subtitle,
        artist: before_artist,
        voices_enabled: before_voices,
        bars: before_masters,
        tracks: before_tracks,
    } = before;
    let Song {
        title: after_title,
        subtitle: after_subtitle,
        artist: after_artist,
        voices_enabled: after_voices,
        bars: after_masters,
        tracks: after_tracks,
    } = after;
    if before_title != after_title
        || before_subtitle != after_subtitle
        || before_artist != after_artist
        || before_voices != after_voices
        || before_masters != after_masters
        || before_tracks.len() != after_tracks.len()
    {
        return Touched::AllBars;
    }
    for (before_track, after_track) in before_tracks.iter().zip(after_tracks) {
        let Track {
            name: before_name,
            instrument: before_instrument,
            tuning: before_tuning,
            capo: before_capo,
            mix: before_mix,
            bars: before_bars,
        } = before_track;
        let Track {
            name: after_name,
            instrument: after_instrument,
            tuning: after_tuning,
            capo: after_capo,
            mix: after_mix,
            bars: after_bars,
        } = after_track;
        if before_name != after_name
            || before_instrument != after_instrument
            || before_tuning != after_tuning
            || before_capo != after_capo
            || before_mix != after_mix
            || before_bars.len() != after_bars.len()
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
    /// Where the bars of the after song were in the before song.
    pub(crate) origins: BarOrigins,
    pub(crate) kind: StepKind,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BeatContent, TimeSignature, new_document_song, sample_song};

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
    fn authors_serialize_and_display_as_lowercase_names() {
        assert_eq!(Author::User.to_string(), "user");
        assert_eq!(Author::Agent.to_string(), "agent");
        assert_eq!(serde_json::to_value(Author::User).unwrap(), "user");
        assert_eq!(serde_json::to_value(Author::Agent).unwrap(), "agent");
        let schema = serde_json::to_value(schemars::schema_for!(Author)).unwrap();
        assert_eq!(schema["type"], "string");
        assert_eq!(schema["enum"], serde_json::json!(["user", "agent"]));
    }

    #[test]
    fn union_merges_bars_sorted_and_all_bars_absorbs() {
        let left = Touched::Bars(vec![BarRef { track: 0, bar: 2 }]);
        let right = Touched::Bars(vec![
            BarRef { track: 0, bar: 1 },
            BarRef { track: 0, bar: 2 },
        ]);
        assert_eq!(
            left.union(&right),
            Touched::Bars(vec![
                BarRef { track: 0, bar: 1 },
                BarRef { track: 0, bar: 2 }
            ])
        );
        assert_eq!(Touched::AllBars.union(&right), Touched::AllBars);
        assert_eq!(right.union(&Touched::AllBars), Touched::AllBars);
    }

    #[test]
    fn touched_bars_groups_one_based_bars_by_track() {
        let sample = sample_song();
        assert_eq!(
            touched_bars(
                &Touched::Bars(vec![
                    BarRef { track: 0, bar: 3 },
                    BarRef { track: 0, bar: 1 },
                ]),
                &sample
            ),
            vec![TrackBars {
                track: 1,
                bars: vec![2, 4]
            }]
        );
        assert_eq!(
            touched_bars(&Touched::AllBars, &new_document_song()),
            vec![TrackBars {
                track: 1,
                bars: vec![1, 2, 3, 4]
            }]
        );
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
        bars.bars.push(bars.bars[0].clone());
        assert_eq!(diff_touched(&base, &bars), Touched::AllBars);

        let mut meter = base.clone();
        meter.bars[0].meter = TimeSignature {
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
