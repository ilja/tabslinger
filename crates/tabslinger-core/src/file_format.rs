//! The `.tabslinger` JSON file format.

use serde::{Deserialize, Serialize};

use crate::{
    Bar, Beat, BeatContent, BeatMarks, Duration, EndSign, Endings, Fraction, Fret, Key, MasterBar,
    Mix, Mode, Note, NoteMarks, PlayCount, Song, StartSign, Swing, TimeSignature, Track,
    TrackSound, Tuning, Tuplets, Voice, Volume,
};

mod validate;

use validate::validate_file;

pub const FORMAT_VERSION: u32 = 1;

/// Pretty JSON (two-space indent) and a final newline. Deterministic.
pub fn encode_song(song: &Song) -> String {
    let file = SongFile {
        format_version: FORMAT_VERSION,
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        artist: song.artist.clone(),
        voices_enabled: song.voices_enabled,
        bars: song.bars.iter().map(master_bar_file).collect(),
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    artist: String,
    #[serde(default, skip_serializing_if = "is_false")]
    voices_enabled: bool,
    bars: Vec<MasterBarFile>,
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    instrument: String,
    tuning: Tuning,
    #[serde(default, skip_serializing_if = "is_zero")]
    capo: u8,
    #[serde(default, skip_serializing_if = "is_default")]
    sound: TrackSound,
    #[serde(default, skip_serializing_if = "is_false")]
    double_take: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    volume: Volume,
    #[serde(default, skip_serializing_if = "is_false")]
    muted: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    solo: bool,
    bars: Vec<BarFile>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MasterBarFile {
    meter: TimeSignature,
    key: KeyFile,
    tempo_bpm: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    section: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    repeat_start: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repeat_end: Option<PlayCount>,
    #[serde(default, skip_serializing_if = "Endings::is_empty")]
    ending: Endings,
    #[serde(default, skip_serializing_if = "is_default")]
    swing: Swing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    start_sign: Option<StartSign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    end_sign: Option<EndSign>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BarFile {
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
    #[serde(default, skip_serializing_if = "Tuplets::is_empty")]
    tuplet: Tuplets,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    notes: Vec<NoteFile>,
    #[serde(default, skip_serializing_if = "is_plain")]
    marks: BeatMarks,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoteFile {
    string: u8,
    fret: Fret,
    #[serde(default, skip_serializing_if = "is_false")]
    tied: bool,
    #[serde(default, skip_serializing_if = "is_unmarked")]
    marks: NoteMarks,
}

fn is_plain(marks: &BeatMarks) -> bool {
    *marks == BeatMarks::default()
}

fn is_unmarked(marks: &NoteMarks) -> bool {
    *marks == NoteMarks::NONE
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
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
        instrument: track.instrument.clone(),
        tuning: track.tuning,
        capo: track.capo,
        sound: track.mix.sound,
        double_take: track.mix.double_take,
        volume: track.mix.volume,
        muted: track.mix.muted,
        solo: track.mix.solo,
        bars: track.bars.iter().map(bar_file).collect(),
    }
}

fn master_bar_file(bar: &MasterBar) -> MasterBarFile {
    MasterBarFile {
        meter: bar.meter,
        key: KeyFile {
            fifths: bar.key.fifths(),
            mode: match bar.key.mode() {
                Mode::Major => KeyModeFile::Major,
                Mode::Minor => KeyModeFile::Minor,
            },
        },
        tempo_bpm: bar.tempo_bpm,
        section: bar.section.clone(),
        repeat_start: bar.repeat_start,
        repeat_end: bar.repeat_end,
        ending: bar.ending,
        swing: bar.swing,
        start_sign: bar.start_sign,
        end_sign: bar.end_sign,
    }
}

fn bar_file(bar: &Bar) -> BarFile {
    BarFile {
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
        tuplet: beat.duration.tuplets,
        marks: beat.marks.clone(),
        notes: beat
            .content
            .notes()
            .map(|note| NoteFile {
                string: note.string,
                fret: note.fret,
                tied: note.tied,
                marks: note.marks,
            })
            .collect(),
    }
}

fn key_of(key: &KeyFile) -> Option<Key> {
    let mode = match key.mode {
        KeyModeFile::Major => Mode::Major,
        KeyModeFile::Minor => Mode::Minor,
    };
    Key::new(key.fifths, mode)
}

fn into_song(file: SongFile) -> Song {
    let SongFile {
        format_version: _,
        title,
        subtitle,
        artist,
        voices_enabled,
        bars,
        tracks,
    } = file;
    let mut song = Song {
        title,
        subtitle,
        artist,
        voices_enabled,
        bars: bars
            .into_iter()
            .map(|bar| MasterBar {
                meter: bar.meter,
                key: key_of(&bar.key).expect("keys are validated before building the song"),
                tempo_bpm: bar.tempo_bpm,
                section: bar.section,
                repeat_start: bar.repeat_start,
                repeat_end: bar.repeat_end,
                ending: bar.ending,
                swing: bar.swing,
                start_sign: bar.start_sign,
                end_sign: bar.end_sign,
            })
            .collect(),
        tracks: tracks
            .into_iter()
            .map(|track| Track {
                name: track.name,
                instrument: track.instrument,
                tuning: track.tuning,
                capo: track.capo,
                mix: Mix {
                    sound: track.sound,
                    double_take: track.double_take,
                    volume: track.volume,
                    muted: track.muted,
                    solo: track.solo,
                },
                bars: track
                    .bars
                    .into_iter()
                    .map(|bar| Bar {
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
    };
    normalize_voices(&mut song);
    song
}

/// Trim empty voices, and turn voices on for a file that already uses them.
fn normalize_voices(song: &mut Song) {
    for bar in song.tracks.iter_mut().flat_map(|track| &mut track.bars) {
        bar.trim_voices();
        song.voices_enabled |= bar.voices.len() > 1;
    }
}

fn into_beat(beat: BeatFile) -> Beat {
    let mut notes = beat.notes.into_iter().map(|note| Note {
        string: note.string,
        fret: note.fret,
        tied: note.tied,
        marks: note.marks,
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
            tuplets: beat.tuplet,
        },
        content,
        marks: beat.marks,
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
            "bars": [{
                "meter": "4/4",
                "key": {"fifths": 0, "mode": "major"},
                "tempo_bpm": 120
            }],
            "tracks": [{
                "name": "Guitar",
                "tuning": "standard",
                "bars": [{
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
        assert!(blank.contains("\"tempo_bpm\": 120"));
        assert!(!blank.contains("\"title\""));
        assert!(!blank.contains("\"subtitle\""));
    }

    #[test]
    fn minimal_document_round_trips_with_empty_titles_and_omitted_fields() {
        let text = serde_json::to_string(&valid_file()).unwrap();
        let song = decode_song(&text).unwrap();
        assert_eq!(song.title, "");
        assert_eq!(song.subtitle, "");
        assert_eq!(song.bars[0].tempo_bpm, 120);
        assert_eq!(song.bars[0].key, Key::C_MAJOR);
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
        value["tracks"][0]["tuning"] = json!("drop_z");
        let error = decode_song(&value.to_string()).unwrap_err();
        assert!(matches!(error, SongFileError::Json(_)));
        assert!(error.to_string().contains("unknown tuning preset drop_z"));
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
        value["bars"][0]["meter"] = json!("4/0");
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Json(_))
        ));

        let mut value = valid_file();
        let extra = value["tracks"][0]["bars"][0].clone();
        value["tracks"][0]["bars"]
            .as_array_mut()
            .unwrap()
            .push(extra);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path == "tracks[0].bars"
        ));

        let mut value = valid_file();
        value["tracks"] = json!([]);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path == "tracks"
        ));

        let mut value = valid_file();
        value["bars"][0]["tempo_bpm"] = json!(19);
        assert!(matches!(
            decode_song(&value.to_string()),
            Err(SongFileError::Invalid { path, .. }) if path == "bars[0].tempo_bpm"
        ));

        let mut value = valid_file();
        value["bars"][0]["key"]["fifths"] = json!(8);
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
        song.bars[1].key = Key::new(-3, Mode::Minor).unwrap();
        song.bars[1].section = Some("Verse".into());
        song.artist = "Me".into();
        song.tracks[0].capo = 3;
        song.tracks[0].instrument = "Nylon".into();
        let text = encode_song(&song);
        assert!(text.contains("\"mode\": \"minor\""));
        assert_eq!(decode_song(&text), Ok(song));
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
    fn decode_bounds_texts_and_the_capo() {
        let long = "x".repeat(201);
        for (field, replacement) in [
            (
                "/bars/0",
                json!({"meter": "4/4", "key": {"fifths": 0, "mode": "major"},
                "tempo_bpm": 120, "section": long}),
            ),
            ("/tracks/0/name", json!(long)),
            (
                "/tracks/0",
                json!({"name": "G", "tuning": "standard", "capo": 13,
                "bars": [{"voices": []}]}),
            ),
        ] {
            assert!(
                matches!(
                    decode_with(field, replacement),
                    Err(SongFileError::Invalid { .. })
                ),
                "{field}"
            );
        }
    }

    #[test]
    fn decode_bounds_the_meter() {
        for meter in ["65/4", "4/3", "4/128"] {
            assert!(
                decode_with("/bars/0/meter", json!(meter)).is_err(),
                "{meter}"
            );
        }
        assert!(decode_with("/bars/0/meter", json!("64/64")).is_ok());
    }

    #[test]
    fn a_track_without_playback_settings_loads_clean_at_volume_80_and_saves_without_them() {
        let song = decode_song(&valid_file().to_string()).unwrap();
        assert_eq!(song.tracks[0].mix, Mix::default());
        assert_eq!(song.tracks[0].mix.volume.get(), 80);
        let text = encode_song(&song);
        for field in ["sound", "double_take", "volume", "muted", "solo"] {
            assert!(!text.contains(field), "{field}");
        }
    }

    #[test]
    fn playback_settings_round_trip_and_a_volume_over_100_is_refused() {
        let mut file = valid_file();
        let track = file["tracks"][0].as_object_mut().unwrap();
        track.insert("sound".into(), json!("distorted"));
        track.insert("double_take".into(), json!(true));
        track.insert("volume".into(), json!(0));
        track.insert("muted".into(), json!(true));
        track.insert("solo".into(), json!(true));
        let song = decode_song(&file.to_string()).unwrap();
        assert_eq!(song.tracks[0].mix.sound, TrackSound::Distorted);
        assert_eq!(decode_song(&encode_song(&song)), Ok(song));
        file["tracks"][0]["volume"] = json!(101);
        assert!(decode_song(&file.to_string()).is_err());
    }

    #[test]
    fn swing_and_signs_round_trip_and_are_left_out_when_unset() {
        let plain = encode_song(&crate::sample_song());
        for field in ["swing", "start_sign", "end_sign"] {
            assert!(!plain.contains(field), "{field}");
        }
        assert_eq!(encode_song(&decode_song(&plain).unwrap()), plain);

        let mut song = crate::sample_song();
        song.bars[0].swing = Swing::Sixteenths;
        song.bars[1].start_sign = Some(StartSign::Segno);
        song.bars[2].end_sign = Some(EndSign::DsAlCoda);
        let text = encode_song(&song);
        for field in [
            r#""swing": "sixteenths""#,
            r#""start_sign": "segno""#,
            r#""end_sign": "ds_al_coda""#,
        ] {
            assert!(text.contains(field), "{field}");
        }
        assert_eq!(decode_song(&text), Ok(song));
    }
}
