//! The `.tabslinger` JSON file format.

use serde::{Deserialize, Serialize};

use crate::{
    Bar, Beat, BeatContent, Duration, Fraction, Fret, Key, MAX_BARS, MAX_FRET, MAX_VOICES, Mode,
    Note, STRING_COUNT, Song, TimeSignature, Track, Tuning, Voice,
};

pub const FORMAT_VERSION: u32 = 1;

/// Pretty JSON (two-space indent) and a final newline. Deterministic.
pub fn encode_song(song: &Song) -> String {
    let file = SongFile {
        format_version: FORMAT_VERSION,
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        tempo_bpm: song.tempo_bpm,
        key: KeyFile {
            fifths: song.key.fifths(),
            mode: match song.key.mode() {
                Mode::Major => KeyModeFile::Major,
                Mode::Minor => KeyModeFile::Minor,
            },
        },
        tracks: song.tracks.iter().map(track_file).collect(),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("a song file always serializes");
    text.push('\n');
    text
}

/// Parse, then check every invariant before building the Song.
pub fn decode_song(text: &str) -> Result<Song, SongFileError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| SongFileError::Json(error.to_string()))?;
    let version = value
        .as_object()
        .and_then(|object| object.get("format_version"))
        .and_then(serde_json::Value::as_u64)
        .ok_or(SongFileError::MissingFormatVersion)?;
    if version != u64::from(FORMAT_VERSION) {
        return Err(SongFileError::UnsupportedFormatVersion {
            found: version,
            supported: FORMAT_VERSION,
        });
    }
    let file: SongFile =
        serde_json::from_value(value).map_err(|error| SongFileError::Json(error.to_string()))?;
    validate_file(&file)?;
    Ok(into_song(file))
}

/// True when `text` is a JSON object with a numeric `format_version` (any version): the
/// test save_as uses before overwriting a file.
pub fn looks_like_document(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|value| {
            value
                .as_object()
                .and_then(|object| object.get("format_version"))
                .map(|version| version.is_number())
        })
        .unwrap_or(false)
}

/// Why a file is not a readable TabSlinger document.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SongFileError {
    #[error("The file is not a TabSlinger document: {0}")]
    Json(String),
    #[error("The file has no format_version; it is not a TabSlinger document.")]
    MissingFormatVersion,
    #[error("The file has format_version {found}; this TabSlinger reads version {supported}.")]
    UnsupportedFormatVersion { found: u64, supported: u32 },
    #[error("{path}: {problem}")]
    Invalid { path: String, problem: String },
}

impl SongFileError {
    /// "unsupported_format_version" for UnsupportedFormatVersion, else "not_a_document".
    pub fn code(&self) -> &'static str {
        match self {
            SongFileError::UnsupportedFormatVersion { .. } => "unsupported_format_version",
            _ => "not_a_document",
        }
    }
}

fn invalid(path: impl Into<String>, problem: impl Into<String>) -> SongFileError {
    SongFileError::Invalid {
        path: path.into(),
        problem: problem.into(),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SongFile {
    format_version: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    subtitle: String,
    tempo_bpm: u16,
    key: KeyFile,
    tracks: Vec<TrackFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyFile {
    fifths: i8,
    mode: KeyModeFile,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum KeyModeFile {
    Major,
    Minor,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrackFile {
    name: String,
    tuning: Tuning,
    bars: Vec<BarFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BarFile {
    meter: TimeSignature,
    voices: Vec<VoiceFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct VoiceFile {
    beats: Vec<BeatFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BeatFile {
    duration: Fraction,
    #[serde(default, skip_serializing_if = "is_zero")]
    dots: u8,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<NoteFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteFile {
    string: u8,
    fret: Fret,
    #[serde(default, skip_serializing_if = "is_false")]
    tied: bool,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn track_file(track: &Track) -> TrackFile {
    TrackFile {
        name: track.name.clone(),
        tuning: track.tuning,
        bars: track.bars.iter().map(bar_file).collect(),
    }
}

fn bar_file(bar: &Bar) -> BarFile {
    BarFile {
        meter: bar.meter,
        voices: bar
            .voices
            .iter()
            .map(|voice| VoiceFile {
                beats: voice.beats.iter().map(beat_file).collect(),
            })
            .collect(),
    }
}

fn beat_file(beat: &Beat) -> BeatFile {
    BeatFile {
        duration: beat.duration.base,
        dots: beat.duration.dots,
        notes: beat
            .content
            .notes()
            .map(|note| NoteFile {
                string: note.string,
                fret: note.fret,
                tied: note.tied,
            })
            .collect(),
    }
}

fn validate_file(file: &SongFile) -> Result<(), SongFileError> {
    if file.tempo_bpm == 0 {
        return Err(invalid("tempo_bpm", "tempo must be at least 1 bpm"));
    }
    let mode = match file.key.mode {
        KeyModeFile::Major => Mode::Major,
        KeyModeFile::Minor => Mode::Minor,
    };
    if Key::new(file.key.fifths, mode).is_none() {
        return Err(invalid(
            "key.fifths",
            format!("fifths {} is outside -7 to 7", file.key.fifths),
        ));
    }
    if file.tracks.is_empty() {
        return Err(invalid("tracks", "a song needs at least one track"));
    }
    for (track_index, track) in file.tracks.iter().enumerate() {
        if track.bars.is_empty() || track.bars.len() > MAX_BARS as usize {
            return Err(invalid(
                format!("tracks[{track_index}].bars"),
                format!("a track has 1 to {MAX_BARS} bars, not {}", track.bars.len()),
            ));
        }
    }
    let first_track = &file.tracks[0];
    for (track_index, track) in file.tracks.iter().enumerate().skip(1) {
        if track.bars.len() != first_track.bars.len() {
            return Err(invalid(
                format!("tracks[{track_index}].bars"),
                format!(
                    "track has {} bars; track 1 has {}",
                    track.bars.len(),
                    first_track.bars.len()
                ),
            ));
        }
        for (bar_index, (bar, reference)) in track.bars.iter().zip(&first_track.bars).enumerate() {
            if bar.meter != reference.meter {
                return Err(invalid(
                    format!("tracks[{track_index}].bars[{bar_index}].meter"),
                    format!("meter must match track 1 bar {}", bar_index + 1),
                ));
            }
        }
    }
    for (track_index, track) in file.tracks.iter().enumerate() {
        for (bar_index, bar) in track.bars.iter().enumerate() {
            if bar.voices.len() > MAX_VOICES as usize {
                return Err(invalid(
                    format!("tracks[{track_index}].bars[{bar_index}].voices"),
                    format!("a bar has at most {MAX_VOICES} voices"),
                ));
            }
        }
    }
    for (track_index, track) in file.tracks.iter().enumerate() {
        for (bar_index, bar) in track.bars.iter().enumerate() {
            let bar_path = format!("tracks[{track_index}].bars[{bar_index}]");
            for (voice_index, voice) in bar.voices.iter().enumerate() {
                for (beat_index, beat) in voice.beats.iter().enumerate() {
                    let beat_path = format!("{bar_path}.voices[{voice_index}].beats[{beat_index}]");
                    if beat.duration <= Fraction::ZERO {
                        return Err(invalid(
                            format!("{beat_path}.duration"),
                            "duration must be greater than 0",
                        ));
                    }
                    if beat.dots > Duration::MAX_DOTS {
                        return Err(invalid(
                            format!("{beat_path}.dots"),
                            format!("dots must be at most {}", Duration::MAX_DOTS),
                        ));
                    }
                    let duration = Duration {
                        base: beat.duration,
                        dots: beat.dots,
                    };
                    if !duration.is_writable() {
                        return Err(invalid(
                            format!("{beat_path}.duration"),
                            "duration is not a length the editor can write",
                        ));
                    }
                    let mut seen = [false; 7];
                    for (note_index, note) in beat.notes.iter().enumerate() {
                        let note_path = format!("{beat_path}.notes[{note_index}]");
                        if !(1..=STRING_COUNT).contains(&note.string) {
                            return Err(invalid(
                                format!("{note_path}.string"),
                                format!(
                                    "string {} is out of range; strings are 1 to {STRING_COUNT}",
                                    note.string
                                ),
                            ));
                        }
                        if seen[usize::from(note.string)] {
                            return Err(invalid(
                                format!("{note_path}.string"),
                                format!("string {} appears twice in one beat", note.string),
                            ));
                        }
                        seen[usize::from(note.string)] = true;
                        if let Fret::Number(fret) = note.fret
                            && fret > MAX_FRET
                        {
                            return Err(invalid(
                                format!("{note_path}.fret"),
                                format!("fret {fret} is out of range; frets are 0 to {MAX_FRET}"),
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

fn into_song(file: SongFile) -> Song {
    let SongFile {
        format_version: _,
        title,
        subtitle,
        tempo_bpm,
        key,
        tracks,
    } = file;
    let mode = match key.mode {
        KeyModeFile::Major => Mode::Major,
        KeyModeFile::Minor => Mode::Minor,
    };
    Song {
        title,
        subtitle,
        tempo_bpm,
        key: Key::new(key.fifths, mode).expect("key is validated before building the song"),
        tracks: tracks
            .into_iter()
            .map(|track| Track {
                name: track.name,
                tuning: track.tuning,
                bars: track
                    .bars
                    .into_iter()
                    .map(|bar| Bar {
                        meter: bar.meter,
                        voices: bar
                            .voices
                            .into_iter()
                            .map(|voice| Voice {
                                beats: voice.beats.into_iter().map(into_beat).collect(),
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn into_beat(beat: BeatFile) -> Beat {
    let mut notes = beat.notes.into_iter().map(|note| Note {
        string: note.string,
        fret: note.fret,
        tied: note.tied,
    });
    let content = match notes.next() {
        None => BeatContent::Rest,
        Some(first) => BeatContent::Notes {
            first,
            others: notes.collect(),
        },
    };
    Beat {
        duration: Duration {
            base: beat.duration,
            dots: beat.dots,
        },
        content,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{Key, Mode, new_document_song, sample_song};

    fn valid_file() -> serde_json::Value {
        json!({
            "format_version": 1,
            "tempo_bpm": 120,
            "key": {"fifths": 0, "mode": "major"},
            "tracks": [{
                "name": "Guitar",
                "tuning": "standard",
                "bars": [{
                    "meter": "4/4",
                    "voices": [{
                        "beats": [{
                            "duration": "1/4",
                            "notes": [{"string": 1, "fret": 3}]
                        }]
                    }]
                }]
            }]
        })
    }

    #[test]
    fn sample_song_round_trips_and_has_deterministic_pretty_json() {
        let sample = sample_song();
        let text = encode_song(&sample);
        assert!(text.starts_with("{\n  \"format_version\": 1,\n"), "{text}");
        assert!(text.ends_with("}\n"), "{text}");
        assert_eq!(decode_song(&text), Ok(sample));
        let blank = encode_song(&new_document_song());
        assert!(blank.contains("\"tempo_bpm\": 120,"));
        assert!(!blank.contains("\"title\""));
        assert!(!blank.contains("\"subtitle\""));
    }

    #[test]
    fn minimal_document_round_trips_with_empty_titles_and_omitted_fields() {
        let text = serde_json::to_string(&valid_file()).unwrap();
        let song = decode_song(&text).unwrap();
        assert_eq!(song.title, "");
        assert_eq!(song.subtitle, "");
        assert_eq!(song.tempo_bpm, 120);
        assert_eq!(song.key, Key::C_MAJOR);
        assert_eq!(
            song.tracks[0].bars[0].voices[0].beats[0].duration.base,
            crate::Fraction::new(1, 4)
        );
        let encoded = encode_song(&song);
        assert!(!encoded.contains("\"title\""));
        assert!(!encoded.contains("\"subtitle\""));
        assert_eq!(decode_song(&encoded), Ok(song));
    }

    #[test]
    fn decode_reports_missing_and_unsupported_versions() {
        assert_eq!(decode_song("[]"), Err(SongFileError::MissingFormatVersion));
        assert_eq!(decode_song("{}"), Err(SongFileError::MissingFormatVersion));
        assert_eq!(
            decode_song("not json"),
            Err(SongFileError::Json(
                serde_json::from_str::<serde_json::Value>("not json")
                    .unwrap_err()
                    .to_string()
            ))
        );
        let error = decode_song(r#"{"format_version": 2}"#).unwrap_err();
        assert_eq!(
            error,
            SongFileError::UnsupportedFormatVersion {
                found: 2,
                supported: 1
            }
        );
        assert_eq!(error.code(), "unsupported_format_version");
    }

    #[test]
    fn decode_rejects_unknown_fields_as_json_errors() {
        let mut value = valid_file();
        value["extra"] = json!(true);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Json(_))
        ));

        let mut value = valid_file();
        value["tracks"][0]["extra"] = json!(true);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Json(_))
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["notes"][0]["extra"] = json!(true);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Json(_))
        ));

        let mut value = valid_file();
        value["tracks"][0]["tuning"] = json!("drop_d");
        let error = decode_song(&value.to_string()).unwrap_err();
        assert!(matches!(error, SongFileError::Json(_)));
        assert!(error.to_string().contains("unknown tuning preset drop_d"));
    }

    #[test]
    fn decode_validates_invariants_with_paths() {
        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["notes"][0]["string"] = json!(7);
        let error = decode_song(&value.to_string()).unwrap_err();
        assert!(
            matches!(
                &error,
                SongFileError::Invalid { path, .. }
                    if path == "tracks[0].bars[0].voices[0].beats[0].notes[0].string"
            ),
            "{error:?}"
        );
        assert_eq!(error.code(), "not_a_document");

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["notes"] = json!([
            {"string": 2, "fret": 3},
            {"string": 2, "fret": 4}
        ]);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { .. })
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["dots"] = json!(4);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path.ends_with(".dots")
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["duration"] = json!("0");
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path.ends_with(".duration")
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["meter"] = json!("4/0");
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Json(_))
        ));

        let mut value = valid_file();
        value["tracks"] = json!([{
            "name": "Guitar",
            "tuning": "standard",
            "bars": [
                {"meter": "4/4", "voices": [{"beats": []}]},
                {"meter": "4/4", "voices": [{"beats": []}]}
            ]
        }, {
            "name": "Other",
            "tuning": "standard",
            "bars": [{"meter": "4/4", "voices": [{"beats": []}]}]
        }]);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path == "tracks[1].bars"
        ));

        let mut value = valid_file();
        value["tracks"] = json!([]);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path == "tracks"
        ));

        let mut value = valid_file();
        value["tempo_bpm"] = json!(0);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path == "tempo_bpm"
        ));

        let mut value = valid_file();
        value["key"]["fifths"] = json!(8);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { .. })
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"] = json!([
            {"beats": []}, {"beats": []}, {"beats": []}, {"beats": []}, {"beats": []}
        ]);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path.ends_with(".voices")
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["notes"][0]["fret"] = json!(25);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path.ends_with(".fret")
        ));

        let mut value = valid_file();
        value["tracks"][0]["bars"][0]["voices"][0]["beats"][0]["notes"][0]["fret"] = json!("x");
        assert!(decode_song(&value.to_string()).is_ok());
    }

    #[test]
    fn key_mode_serializes_and_decodes() {
        let mut song = new_document_song();
        song.key = Key::new(-3, Mode::Minor).unwrap();
        let text = encode_song(&song);
        assert!(text.contains("\"key\": {\n    \"fifths\": -3,\n    \"mode\": \"minor\"\n  }"));
        assert_eq!(decode_song(&text).unwrap().key, song.key);
    }

    #[test]
    fn looks_like_document_checks_the_numeric_version_field() {
        assert!(looks_like_document(r#"{"format_version":7}"#));
        assert!(looks_like_document(r#"{"format_version":1,"x":[]}"#));
        assert!(!looks_like_document("{}"));
        assert!(!looks_like_document("hello"));
        assert!(!looks_like_document("[]"));
        assert!(!looks_like_document(r#"{"format_version":"1"}"#));
    }

    fn decode_with(pointer: &str, replacement: serde_json::Value) -> Result<Song, SongFileError> {
        let mut value = valid_file();
        *value.pointer_mut(pointer).unwrap() = replacement;
        decode_song(&value.to_string())
    }

    const DURATION: &str = "/tracks/0/bars/0/voices/0/beats/0/duration";

    #[test]
    fn decode_rejects_durations_the_editor_cannot_write() {
        for duration in ["1/9223372036854775783", "1/37", "33", "1000000/1"] {
            assert!(
                matches!(
                    decode_with(DURATION, json!(duration)),
                    Err(SongFileError::Invalid { path, .. }) if path.ends_with(".duration")
                ),
                "{duration}"
            );
        }
        // 5:4 and 31:32 tuplets, and a gap rest between two unrelated tuplets.
        for duration in ["1/5", "8/31", "1/899"] {
            assert!(decode_with(DURATION, json!(duration)).is_ok(), "{duration}");
        }
    }

    #[test]
    fn decode_bounds_the_meter() {
        for meter in ["65/4", "4/3", "4/128"] {
            assert!(
                decode_with("/tracks/0/bars/0/meter", json!(meter)).is_err(),
                "{meter}"
            );
        }
        assert!(decode_with("/tracks/0/bars/0/meter", json!("64/64")).is_ok());
    }
}
