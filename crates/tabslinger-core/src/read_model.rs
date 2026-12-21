//! Read models for the MCP read tools.

use serde::Serialize;

use crate::{
    BarFill, Beat, CommandError, FillWarning, Fraction, Fret, MAX_VOICES, NoteValue, Song,
    TimeSignature, Touched, Tuning, Tuplet, fill_warnings,
};

/// get_bars data for one track. Serialize gives the JSON format.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BarsView {
    pub track: u32,
    pub name: String,
    pub bars: Vec<BarView>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BarView {
    pub bar: u32,
    pub meter: TimeSignature,
    pub voices: Vec<VoiceView>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct VoiceView {
    pub voice: u32,
    /// filled - meter; null when full, "-1/8" short, "1/16" long.
    pub fill: Option<Fraction>,
    pub beats: Vec<BeatView>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct BeatView {
    pub pos: Fraction,
    /// The write_beat value (NoteValue::of_duration); omitted when the duration has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<Fraction>,
    pub dots: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tuplet: Option<Tuplet>,
    /// Exact sounding time, dots included.
    pub duration: Fraction,
    /// Ascending string; empty for a rest.
    pub notes: Vec<NoteView>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct NoteView {
    pub string: u8,
    pub fret: Fret,
    pub tied: bool,
}

/// Bars `first ..= last` (1-based; `last` None = the last bar) of track `track`. Voice 1 always;
/// voices 2..=4 only when they hold a beat (the fill_warnings rule).
/// Errors: NoTrack; InvalidBarRange { first, last, bars } when first == 0, first > last or
/// last > bar count.
pub fn bars_view(
    song: &Song,
    track: u32,
    first: u32,
    last: Option<u32>,
) -> Result<BarsView, CommandError> {
    let track_index = track
        .checked_sub(1)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|&index| index < song.tracks.len())
        .ok_or(CommandError::NoTrack { track })?;
    let track_data = &song.tracks[track_index];
    let bar_count = u32::try_from(track_data.bars.len()).expect("bar count fits u32");
    let last_bar = last.unwrap_or(bar_count);
    if first == 0 || first > last_bar || last_bar > bar_count {
        return Err(CommandError::InvalidBarRange {
            first,
            last: last_bar,
            bars: track_data.bars.len(),
        });
    }
    let voice_count = usize::try_from(MAX_VOICES).expect("voice limit fits usize");
    let bars = (first - 1..=last_bar - 1)
        .map(|bar_number| {
            let bar = &track_data.bars[usize::try_from(bar_number).expect("bar index fits usize")];
            let mut voices = Vec::new();
            for voice_index in 0..voice_count {
                let voice = bar.voices.get(voice_index);
                if voice_index > 0 && voice.is_none_or(|voice| voice.beats.is_empty()) {
                    continue;
                }
                let fill = match bar.fill(voice_index) {
                    BarFill::Full => None,
                    BarFill::Short(missing) => Some(Fraction::ZERO - missing),
                    BarFill::Long(extra) => Some(extra),
                };
                let beats = match voice {
                    None => Vec::new(),
                    Some(voice) => {
                        let starts = voice.starts();
                        voice
                            .beats
                            .iter()
                            .enumerate()
                            .map(|(beat_index, beat)| beat_view(beat, starts[beat_index]))
                            .collect()
                    }
                };
                voices.push(VoiceView {
                    voice: u32::try_from(voice_index).expect("voice index fits u32") + 1,
                    fill,
                    beats,
                });
            }
            BarView {
                bar: bar_number + 1,
                meter: bar.meter,
                voices,
            }
        })
        .collect();
    Ok(BarsView {
        track,
        name: track_data.name.clone(),
        bars,
    })
}

fn note_views(beat: &Beat) -> Vec<NoteView> {
    let mut notes: Vec<NoteView> = beat
        .content
        .notes()
        .map(|note| NoteView {
            string: note.string,
            fret: note.fret,
            tied: note.tied,
        })
        .collect();
    notes.sort_by_key(|note| note.string);
    notes
}

fn beat_view(beat: &Beat, pos: Fraction) -> BeatView {
    let value = NoteValue::of_duration(beat.duration);
    BeatView {
        pos,
        length: value.map(|value| value.length),
        dots: beat.duration.dots,
        tuplet: value.and_then(|value| value.tuplet),
        duration: beat.duration.length(),
        notes: note_views(beat),
    }
}

/// The get_bars text format (grammar below), one line per item, every line ends in "\n".
pub fn bars_text(view: &BarsView) -> String {
    let mut text = format!("track {} {}\n", view.track, view.name);
    for bar in &view.bars {
        text.push_str(&format!(
            "bar {} meter {}/{}\n",
            bar.bar, bar.meter.numerator, bar.meter.denominator
        ));
        for voice in &bar.voices {
            text.push_str(&format!("voice {}", voice.voice));
            if let Some(delta) = voice.fill {
                if delta < Fraction::ZERO {
                    text.push_str(&format!(" short {}", Fraction::ZERO - delta));
                } else if delta > Fraction::ZERO {
                    text.push_str(&format!(" long {delta}"));
                }
            }
            text.push('\n');
            for beat in &voice.beats {
                text.push_str(&format!("pos {} {}\n", beat.pos, beat_view_text(beat)));
            }
        }
    }
    text
}

fn fret_text(fret: Fret) -> String {
    match fret {
        Fret::Number(fret) => fret.to_string(),
        Fret::Muted => "x".to_string(),
    }
}

fn beat_view_text(beat: &BeatView) -> String {
    let mut text = match beat.length {
        Some(length) => {
            let mut text = format!("length {length}");
            if beat.dots > 0 {
                text.push_str(&format!(" dots {}", beat.dots));
            }
            if let Some(tuplet) = beat.tuplet {
                text.push_str(&format!(" tuplet {tuplet}"));
            }
            text
        }
        None => format!("duration {}", beat.duration),
    };
    if beat.notes.is_empty() {
        text.push_str(" rest");
    } else {
        text.push_str(" notes");
        for note in &beat.notes {
            text.push_str(&format!(" {}:{}", note.string, fret_text(note.fret)));
            if note.tied {
                text.push('~');
            }
        }
    }
    text
}

/// One beat after its "pos": "length 1/4 notes 2:8 3:7", "length 1/8 tuplet 3:2 rest",
/// "duration 1/10 notes 1:0". Also the `was` text of a replaced beat.
pub fn beat_text(beat: &Beat) -> String {
    let value = NoteValue::of_duration(beat.duration);
    let view = BeatView {
        pos: Fraction::ZERO,
        length: value.map(|value| value.length),
        dots: beat.duration.dots,
        tuplet: value.and_then(|value| value.tuplet),
        duration: beat.duration.length(),
        notes: note_views(beat),
    };
    beat_view_text(&view)
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OutlineView {
    pub title: String,
    pub subtitle: String,
    pub tempo_bpm: u16,
    /// Key::label(): "E minor".
    pub key: String,
    pub bar_count: u32,
    pub tracks: Vec<TrackOutline>,
    /// Bar 1, then every bar whose meter differs from the bar before (track 1's bars).
    pub time_signatures: Vec<MeterChange>,
    /// Always empty until the model has sections.
    pub sections: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct TrackOutline {
    pub track: u32,
    pub name: String,
    pub tuning: Tuning,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct MeterChange {
    pub bar: u32,
    pub meter: TimeSignature,
}

pub fn outline(song: &Song) -> OutlineView {
    let bars = song
        .tracks
        .first()
        .map_or([].as_slice(), |track| track.bars.as_slice());
    let mut time_signatures = Vec::new();
    let mut previous = None;
    for (index, bar) in bars.iter().enumerate() {
        if previous != Some(bar.meter) {
            time_signatures.push(MeterChange {
                bar: u32::try_from(index).expect("bar index fits u32") + 1,
                meter: bar.meter,
            });
            previous = Some(bar.meter);
        }
    }
    OutlineView {
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        tempo_bpm: song.tempo_bpm,
        key: song.key.label(),
        bar_count: u32::try_from(bars.len()).expect("bar count fits u32"),
        tracks: song
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| TrackOutline {
                track: u32::try_from(index).expect("track index fits u32") + 1,
                name: track.name.clone(),
                tuning: track.tuning,
            })
            .collect(),
        time_signatures,
        sections: Vec::new(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ValidateView {
    /// Structural problems; always empty in M4 (commands and the file decoder keep the model valid).
    pub errors: Vec<String>,
    /// fill_warnings over every bar of every track.
    pub warnings: Vec<FillWarning>,
}

pub fn validate(song: &Song) -> ValidateView {
    ValidateView {
        errors: Vec::new(),
        warnings: fill_warnings(song, &Touched::AllBars),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Beat, BeatContent, BeatPosition, Duration, FillWarning, Fraction, NotePosition, Replaced,
        new_document_song, sample_song,
    };

    #[test]
    fn sample_bars_three_and_four_print_the_expected_text() {
        let view = bars_view(&sample_song(), 1, 3, Some(4)).unwrap();
        assert_eq!(
            bars_text(&view),
            "track 1 Lead guitar · clean electric\n\
bar 3 meter 4/4\n\
voice 1\n\
pos 0 length 1/4 notes 4:9\n\
pos 1/4 length 1/8 tuplet 3:2 notes 2:8\n\
pos 1/3 length 1/8 tuplet 3:2 notes 2:10\n\
pos 5/12 length 1/8 tuplet 3:2 notes 2:8\n\
pos 1/2 length 1/4 notes 3:9\n\
pos 3/4 length 1/8 notes 2:7\n\
pos 7/8 length 1/8 notes 3:9\n\
bar 4 meter 4/4\n\
voice 1 short 1/8\n\
pos 0 length 1/4 notes 4:9\n\
pos 1/4 length 1/4 notes 3:8\n\
pos 1/2 length 1/4 notes 3:9\n\
pos 3/4 length 1/8 notes 2:8\n"
        );
    }

    #[test]
    fn bar_two_line_three_and_muted_bar_five_text() {
        let view = bars_view(&sample_song(), 1, 2, Some(2)).unwrap();
        let text = bars_text(&view);
        assert_eq!(
            text.lines().nth(3).unwrap(),
            "pos 0 length 1/2 notes 2:8 3:9 4:9 5:7"
        );
        let view = bars_view(&sample_song(), 1, 5, Some(5)).unwrap();
        let text = bars_text(&view);
        assert!(text.contains("pos 3/8 length 1/8 notes 5:x\n"), "{text}");
    }

    #[test]
    fn bar_four_beat_four_json_has_the_expected_shape() {
        let view = bars_view(&sample_song(), 1, 4, Some(4)).unwrap();
        let beat = serde_json::to_value(&view.bars[0].voices[0].beats[3]).unwrap();
        assert_eq!(
            beat,
            serde_json::json!({
                "pos": "3/4",
                "length": "1/8",
                "dots": 0,
                "duration": "1/8",
                "notes": [{"string": 2, "fret": 8, "tied": false}]
            })
        );
    }

    #[test]
    fn bars_view_validates_track_and_range() {
        let song = sample_song();
        assert_eq!(
            bars_view(&song, 1, 0, None),
            Err(CommandError::InvalidBarRange {
                first: 0,
                last: 8,
                bars: 8
            })
        );
        assert_eq!(
            bars_view(&song, 2, 1, None),
            Err(CommandError::NoTrack { track: 2 })
        );
        assert_eq!(
            bars_view(&song, 1, 3, Some(2)),
            Err(CommandError::InvalidBarRange {
                first: 3,
                last: 2,
                bars: 8
            })
        );
    }

    #[test]
    fn voices_one_always_and_other_voices_only_when_they_hold_a_beat() {
        let mut song = new_document_song();
        song.tracks[0].bars[0].voices = vec![
            crate::Voice { beats: Vec::new() },
            crate::Voice { beats: Vec::new() },
            crate::Voice {
                beats: vec![Beat {
                    duration: Duration::plain(4),
                    content: BeatContent::Rest,
                }],
            },
        ];
        let view = bars_view(&song, 1, 1, Some(1)).unwrap();
        let voices = &view.bars[0].voices;
        assert_eq!(voices.len(), 2);
        assert_eq!(voices[0].voice, 1);
        assert_eq!(voices[0].fill, Some(Fraction::new(-1, 1)));
        assert!(voices[0].beats.is_empty());
        assert_eq!(voices[1].voice, 3);
        assert_eq!(voices[1].fill, Some(Fraction::new(-3, 4)));
    }

    #[test]
    fn validate_reports_sample_bar_four_short() {
        let view = validate(&sample_song());
        assert!(view.errors.is_empty());
        assert_eq!(
            serde_json::to_value(&view.warnings).unwrap(),
            serde_json::json!([{
                "track": 1,
                "bar": 4,
                "voice": 1,
                "code": "bar_short",
                "delta": "-1/8"
            }])
        );
        assert_eq!(
            view.warnings,
            vec![FillWarning {
                track: 1,
                bar: 4,
                voice: 1,
                delta: Fraction::new(-1, 8),
            }]
        );
    }

    #[test]
    fn outline_serializes_to_the_expected_shape() {
        let value = serde_json::to_value(outline(&sample_song())).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "title": "Night Signal",
                "subtitle": "Study for lead guitar",
                "tempo_bpm": 96,
                "key": "E minor",
                "bar_count": 8,
                "tracks": [{
                    "track": 1,
                    "name": "Lead guitar · clean electric",
                    "tuning": "standard"
                }],
                "time_signatures": [{"bar": 1, "meter": "4/4"}],
                "sections": []
            })
        );
    }

    #[test]
    fn outline_lists_meter_changes_and_alternate_tunings() {
        let mut song = sample_song();
        for bar in song.tracks[0].bars.iter_mut().skip(2).take(4) {
            bar.meter = TimeSignature {
                numerator: 3,
                denominator: 4,
            };
        }
        song.tracks[0].tuning = Tuning {
            open_midi: [64, 59, 55, 50, 45, 38],
        };
        let view = outline(&song);
        assert_eq!(
            view.time_signatures,
            vec![
                MeterChange {
                    bar: 1,
                    meter: TimeSignature::COMMON
                },
                MeterChange {
                    bar: 3,
                    meter: TimeSignature {
                        numerator: 3,
                        denominator: 4
                    }
                },
                MeterChange {
                    bar: 7,
                    meter: TimeSignature::COMMON
                },
            ]
        );
        assert_eq!(
            serde_json::to_value(view.tracks[0].tuning).unwrap(),
            serde_json::json!({
                "1": "E4", "2": "B3", "3": "G3", "4": "D3", "5": "A2", "6": "D2"
            })
        );
    }

    #[test]
    fn beat_text_and_replaced_serialization_match_mcp() {
        let duration = Duration::plain(10);
        let beat = Beat {
            duration,
            content: BeatContent::Notes {
                first: crate::Note::new(1, Fret::Number(0)),
                others: Vec::new(),
            },
        };
        assert_eq!(beat_text(&beat), "duration 1/10 notes 1:0");

        let rest = Beat {
            duration: Duration {
                base: Fraction::new(1, 8),
                dots: 1,
            },
            content: BeatContent::Rest,
        };
        assert_eq!(beat_text(&rest), "length 1/8 dots 1 rest");

        let chord = Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: crate::Note::new(5, Fret::Number(7)),
                others: vec![crate::Note::new(2, Fret::Number(8))],
            },
        };
        assert_eq!(beat_text(&chord), "length 1/4 notes 2:8 5:7");

        let replaced_note = Replaced::Note {
            at: NotePosition {
                beat: BeatPosition {
                    track: 1,
                    bar: 3,
                    voice: 1,
                    pos: Fraction::new(3, 8),
                },
                string: 2,
            },
            note: crate::Note::new(2, Fret::Number(7)),
        };
        assert_eq!(
            serde_json::to_value(&replaced_note).unwrap(),
            serde_json::json!({
                "at": {"track": 1, "bar": 3, "voice": 1, "pos": "3/8", "string": 2},
                "was": "fret 7"
            })
        );
        let muted_note = Replaced::Note {
            at: NotePosition {
                beat: BeatPosition {
                    track: 1,
                    bar: 3,
                    voice: 1,
                    pos: Fraction::ZERO,
                },
                string: 2,
            },
            note: crate::Note::new(2, Fret::Muted),
        };
        assert_eq!(serde_json::to_value(&muted_note).unwrap()["was"], "fret x");

        let replaced_beat = Replaced::Beat {
            at: BeatPosition {
                track: 1,
                bar: 3,
                voice: 1,
                pos: Fraction::new(1, 4),
            },
            beat: chord,
        };
        assert_eq!(
            serde_json::to_value(&replaced_beat).unwrap(),
            serde_json::json!({
                "at": {"track": 1, "bar": 3, "voice": 1, "pos": "1/4"},
                "was": "length 1/4 notes 2:8 5:7"
            })
        );
    }
}
