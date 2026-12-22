//! The get_outline data: tracks, and where tempo, key, meter and sections change.

use serde::Serialize;

use super::changed;
use crate::{MasterBar, Mix, Sign, Song, Swing, TimeSignature, Tuning};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OutlineView {
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    pub bar_count: u32,
    /// Voices 2 to 4 can be written.
    pub voices_enabled: bool,
    pub tracks: Vec<TrackOutline>,
    /// Bar 1, then every bar whose tempo differs from the bar before.
    pub tempo_changes: Vec<TempoChange>,
    pub key_changes: Vec<KeyChange>,
    pub time_signatures: Vec<MeterChange>,
    pub sections: Vec<SectionStart>,
    /// Where the swing feel changes; bar 1 only when it is not straight.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub swing_changes: Vec<SwingChange>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signs: Vec<BarSign>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrackOutline {
    pub track: u32,
    pub name: String,
    pub instrument: String,
    pub tuning: Tuning,
    /// The preset's label, else "Custom".
    pub tuning_preset: &'static str,
    pub capo: u8,
    #[serde(flatten)]
    pub mix: Mix,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct TempoChange {
    pub bar: u32,
    pub bpm: u16,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct KeyChange {
    pub bar: u32,
    /// Key::label(): "E minor".
    pub key: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct MeterChange {
    pub bar: u32,
    pub meter: TimeSignature,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct SwingChange {
    pub bar: u32,
    pub swing: Swing,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct BarSign {
    pub bar: u32,
    pub sign: Sign,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SectionStart {
    pub bar: u32,
    pub name: String,
}

/// Bar 1 and every bar whose value differs from the bar before, with its number.
fn changes<'a, T: PartialEq + 'a>(
    bars: &'a [MasterBar],
    value: fn(&MasterBar) -> T,
) -> impl Iterator<Item = (u32, T)> + 'a {
    bars.iter().enumerate().filter_map(move |(index, bar)| {
        let before = index.checked_sub(1).map(|before| &bars[before]);
        changed(before, bar, value).map(|value| (number(index), value))
    })
}

fn number(index: usize) -> u32 {
    u32::try_from(index).expect("index fits u32") + 1
}

pub fn outline(song: &Song) -> OutlineView {
    let bars = &song.bars;
    OutlineView {
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        artist: song.artist.clone(),
        bar_count: u32::try_from(bars.len()).expect("bar count fits u32"),
        voices_enabled: song.voices_enabled,
        tracks: song
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| TrackOutline {
                track: number(index),
                name: track.name.clone(),
                instrument: track.instrument.clone(),
                tuning: track.tuning,
                tuning_preset: track.tuning.label(),
                capo: track.capo,
                mix: track.mix,
            })
            .collect(),
        tempo_changes: changes(bars, |bar| bar.tempo_bpm)
            .map(|(bar, bpm)| TempoChange { bar, bpm })
            .collect(),
        key_changes: changes(bars, |bar| bar.key)
            .map(|(bar, key)| KeyChange {
                bar,
                key: key.label(),
            })
            .collect(),
        time_signatures: changes(bars, |bar| bar.meter)
            .map(|(bar, meter)| MeterChange { bar, meter })
            .collect(),
        sections: bars
            .iter()
            .enumerate()
            .filter_map(|(index, bar)| {
                bar.section.clone().map(|name| SectionStart {
                    bar: number(index),
                    name,
                })
            })
            .collect(),
        swing_changes: changes(bars, |bar| bar.swing)
            .filter(|&(bar, swing)| bar > 1 || swing != Swing::Straight)
            .map(|(bar, swing)| SwingChange { bar, swing })
            .collect(),
        signs: bars
            .iter()
            .enumerate()
            .flat_map(|(index, bar)| {
                let start = bar.start_sign.map(Sign::from);
                let end = bar.end_sign.map(Sign::from);
                start.into_iter().chain(end).map(move |sign| BarSign {
                    bar: number(index),
                    sign,
                })
            })
            .collect(),
    }
}
