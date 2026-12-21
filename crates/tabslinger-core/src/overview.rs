//! The section strip: what each bar of a track looks like from far away.

use crate::{Bar, MasterBar, Song, Tuning};

/// Most ticks of one bar; denser bars keep an even selection.
const MAX_TICKS: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct OverviewBar {
    /// The section that starts at this bar.
    pub section: Option<OverviewSection>,
    pub ticks: Vec<OverviewTick>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OverviewSection {
    /// A, B, ... Z, AA, in song order.
    pub letter: String,
    pub name: String,
}

/// One note. All three are fractions, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverviewTick {
    /// Start within the bar.
    pub x: f32,
    /// Length, as part of the bar.
    pub width: f32,
    /// Pitch, from the track's lowest note to its highest.
    pub height: f32,
}

/// One entry per bar of the track at zero-based index `track`; none for a missing track.
/// Muted notes have no pitch and give no tick.
pub fn overview(song: &Song, track: usize) -> Vec<OverviewBar> {
    let Some(track) = song.tracks.get(track) else {
        return Vec::new();
    };
    let tuning = track.sounding_tuning();
    let range = pitch_range(&track.bars, tuning);
    let mut sections = 0;
    track
        .bars
        .iter()
        .zip(&song.bars)
        .map(|(bar, master)| OverviewBar {
            section: master.section.as_ref().map(|name| {
                sections += 1;
                OverviewSection {
                    letter: letter(sections - 1),
                    name: name.clone(),
                }
            }),
            ticks: ticks(bar, master, tuning, range),
        })
        .collect()
}

/// The lowest and highest sounding MIDI pitch.
fn pitch_range(bars: &[Bar], tuning: Tuning) -> (u8, u8) {
    bars.iter()
        .flat_map(|bar| &bar.voices)
        .flat_map(|voice| &voice.beats)
        .flat_map(|beat| beat.content.notes())
        .filter_map(|note| tuning.sounding_midi(note))
        .fold((u8::MAX, 0), |(low, high), midi| {
            (low.min(midi), high.max(midi))
        })
}

fn ticks(bar: &Bar, master: &MasterBar, tuning: Tuning, range: (u8, u8)) -> Vec<OverviewTick> {
    // An overfull bar is drawn as long as it is.
    let length = bar
        .voices
        .iter()
        .map(|voice| voice.length())
        .fold(master.meter.length(), Ord::max)
        .as_f64();
    let (low, high) = range;
    let mut ticks = Vec::new();
    for voice in &bar.voices {
        let mut start = 0.0;
        for beat in &voice.beats {
            let duration = beat.duration.length().as_f64();
            for midi in beat
                .content
                .notes()
                .filter_map(|note| tuning.sounding_midi(note))
            {
                let height = if high > low {
                    f32::from(midi - low) / f32::from(high - low)
                } else {
                    0.5
                };
                ticks.push(OverviewTick {
                    x: (start / length) as f32,
                    width: (duration / length) as f32,
                    height,
                });
            }
            start += duration;
        }
    }
    thin(ticks)
}

fn thin(ticks: Vec<OverviewTick>) -> Vec<OverviewTick> {
    if ticks.len() <= MAX_TICKS {
        return ticks;
    }
    (0..MAX_TICKS)
        .map(|index| ticks[index * ticks.len() / MAX_TICKS])
        .collect()
}

/// A for 0, Z for 25, AA for 26.
fn letter(index: usize) -> String {
    let last = char::from(b'A' + u8::try_from(index % 26).expect("below 26"));
    match index / 26 {
        0 => last.into(),
        before => letter(before - 1) + &last.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beat, BeatContent, Duration, Fret, Note, new_document_song, sample_song};

    fn eighths(frets: &[u8]) -> Vec<Beat> {
        frets
            .iter()
            .map(|&fret| Beat {
                duration: Duration::plain(8),
                content: BeatContent::Notes {
                    first: Note::new(1, Fret::Number(fret)),
                    others: Vec::new(),
                },
                marks: Default::default(),
            })
            .collect()
    }

    #[test]
    fn ticks_show_time_and_pitch_within_the_track() {
        let mut song = new_document_song();
        song.tracks[0].bars[0].voices[0].beats = eighths(&[0, 12]);
        song.tracks[0].bars[1].voices[0].beats = eighths(&[6]);
        let bars = overview(&song, 0);
        assert_eq!(bars.len(), 4);
        assert_eq!(
            bars[0].ticks,
            [
                OverviewTick {
                    x: 0.0,
                    width: 0.125,
                    height: 0.0
                },
                OverviewTick {
                    x: 0.125,
                    width: 0.125,
                    height: 1.0
                },
            ]
        );
        assert_eq!(bars[1].ticks[0].height, 0.5);
        assert!(bars[2].ticks.is_empty());
        assert!(overview(&song, 1).is_empty());
    }

    #[test]
    fn a_bar_keeps_at_most_32_ticks_spread_over_its_length() {
        let mut song = new_document_song();
        // An overfull bar: 40 eighths.
        song.tracks[0].bars[0].voices[0].beats = eighths(&[5; 40]);
        let ticks = &overview(&song, 0)[0].ticks;
        assert_eq!(ticks.len(), 32);
        assert_eq!(ticks[0].x, 0.0);
        assert!(ticks[31].x > 0.9 && ticks[31].x < 1.0);
        assert_eq!(ticks[0].height, 0.5, "one pitch sits in the middle");
    }

    #[test]
    fn sections_are_lettered_in_order() {
        let mut song = sample_song();
        song.bars[4].section = Some("Verse".into());
        let sections: Vec<(usize, String, String)> = overview(&song, 0)
            .into_iter()
            .enumerate()
            .filter_map(|(bar, data)| {
                data.section
                    .map(|section| (bar, section.letter, section.name))
            })
            .collect();
        assert_eq!(
            sections,
            [
                (0, "A".into(), "Intro".into()),
                (4, "B".into(), "Verse".into())
            ]
        );
    }

    #[test]
    fn letters_continue_after_z() {
        assert_eq!(letter(25), "Z");
        assert_eq!(letter(26), "AA");
        assert_eq!(letter(52), "BA");
    }
}
