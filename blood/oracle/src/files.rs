//! Song files, what they hold, and what is wrong with broken ones.

use std::io;

use serde_json::{Value, json};
use tabslinger_core::{
    Accidental, Key, Letter, Mode, SongFileError, WrittenPitch, decode_song, encode_song,
    long_sample_song, notate_voices, overview, sample_song, technique_song,
};

use crate::writer::Golden;

/// A beat with these marks, and the note marks of its one note.
fn beat(marks: Value, string: u8, fret: Value, note_marks: Value) -> Value {
    json!({
        "duration": "1/8", "marks": marks,
        "notes": [{"string": string, "fret": fret, "marks": note_marks}],
    })
}

/// One beat for every value a mark can have.
fn every_mark() -> Vec<Value> {
    let on_beats = json!({
        "tremolo": ["1/8", "1/16", "1/32"],
        "strum": ["down", "up"],
        "rasgueado": [
            "ii", "mi", "mii_triplet", "mii_anapaest", "pmp_triplet", "pmp_anapaest",
            "pei_triplet", "pei_anapaest", "pai_triplet", "pai_anapaest", "ami_triplet",
            "ami_anapaest", "ppp", "amii", "amip", "eami", "eamii", "peami"
        ],
        "pick_stroke": ["down", "up"],
        "rake": [{"direction": "down"}, {"direction": "up", "strings": 5}],
        "arpeggio": [{"direction": "down"}, {"direction": "up", "speed": "1/16"},
            {"direction": "up", "speed": "1/64"}],
        "dynamic": ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"],
        "hairpin": ["crescendo", "diminuendo"],
        "fermata": [true, false],
        "chord_name": ["F♯m7♭5", "  a \"b\" \\ c\u{1}\u{7f}\t/ "],
        "text": ["rit."],
        "barre": [{"fret": 7}, {"fret": 24, "half": true}],
        "octave": ["8va", "8vb", "15ma", "15mb"],
        "swell": ["in", "out", "both"],
        "swell_joined": [true],
        "wah": ["open", "closed", "off"],
        "sound": ["clean", "distorted"],
        "whammy": [[{"time": 0, "quarter_tones": -24}, {"time": 12, "quarter_tones": 12}]],
        "grace_on_beat": [true],
        "grace": [[], [{"string": 1, "fret": "x"},
            {"string": 6, "fret": 24, "length": "1/16", "transition": "legato"},
            {"string": 2, "fret": 0, "length": "1/64", "transition": "slide"}]],
    });
    let on_notes = json!({
        "legato": [true], "palm_mute": [true], "let_ring": [true], "ghost": [true],
        "staccato": [true, false],
        "slide_out": ["shift", "legato", "down", "up"],
        "slide_in": ["below", "above"],
        "vibrato": ["slight", "wide"],
        "accent": ["normal", "heavy"],
        "attack": ["tap", "slap", "pop"],
        "trill": [{"fret": 7}, {"fret": 0, "speed": "1/32"}, {"fret": 24, "speed": "1/64"}],
        "harmonic": [{"kind": "natural"}, {"kind": "artificial"},
            {"kind": "artificial", "touch": 24}, {"kind": "pinch"},
            {"kind": "tapped", "fret": 17}, {"kind": "semi"}, {"kind": "feedback"}],
        "bend": [[{"time": 0, "quarter_tones": 0}, {"time": 6, "quarter_tones": 1},
            {"time": 6, "quarter_tones": 4}, {"time": 12, "quarter_tones": 12}]],
        "left_finger": ["thumb", "index", "middle", "ring", "little"],
        "right_finger": ["p", "i", "m", "a", "c"],
    });
    let each = |marks: Value, beat: fn(Value) -> Value| -> Vec<Value> {
        let marks = marks.as_object().expect("an object").clone();
        let of = |(name, values): (String, Value)| {
            let values = values.as_array().expect("a list").clone();
            values
                .into_iter()
                .map(move |value| beat(json!({ name.clone(): value })))
        };
        marks.into_iter().flat_map(of).collect()
    };
    let mut beats = each(on_beats, |marks| beat(marks, 1, json!(3), json!({})));
    beats.extend(each(on_notes, |marks| beat(json!({}), 2, json!(5), marks)));
    beats.push(beat(
        json!({}),
        4,
        json!("x"),
        json!({"pick_scrape": "down"}),
    ));
    beats.push(beat(json!({}), 6, json!("x"), json!({"pick_scrape": "up"})));
    beats
}

fn full_file() -> Value {
    let pitches = json!({"1": "D4", "2": "A3", "3": "F#3", "4": "Db3", "5": "A2", "6": "C-1"});
    json!({
        "format_version": 1, "title": "Every \"mark\" · 音", "artist": "Me",
        "bars": [
            {"meter": "7/8", "key": {"fifths": -7, "mode": "minor"}, "tempo_bpm": 20,
             "section": "", "repeat_start": true, "swing": "eighths", "start_sign": "segno"},
            {"meter": "64/64", "key": {"fifths": 7, "mode": "major"}, "tempo_bpm": 400,
             "repeat_end": 16, "ending": [8, 1], "swing": "sixteenths", "start_sign": "coda",
             "end_sign": "ds_al_coda"},
        ],
        "tracks": [
            {"name": "A", "tuning": pitches, "bars": [
                {"voices": [{"beats": every_mark()}]},
                {"voices": [
                    {"beats": [{"duration": "1/899"}, {"duration": "1/4", "dots": 3}]},
                    {"beats": []},
                    {"beats": [{"duration": "1/8", "tuplet": "3:2/5:4", "notes": [
                        {"string": 6, "fret": 24, "tied": true}, {"string": 1, "fret": "x"}]}]},
                    {"beats": []},
                ]},
            ]},
            {"name": "B", "instrument": "Bass", "tuning": "open_g", "capo": 12,
             "sound": "distorted", "double_take": true, "volume": 0, "muted": true, "solo": true,
             "bars": [{"voices": []}, {"voices": [{"beats": []}]}]},
        ],
    })
}

/// A small file with every kind of field, for changes that break it.
fn small_file() -> Value {
    json!({
        "format_version": 1, "title": "T", "voices_enabled": true,
        "bars": [{"meter": "4/4", "key": {"fifths": 0, "mode": "major"}, "tempo_bpm": 120,
            "section": "A", "repeat_start": true, "repeat_end": 2, "ending": [1],
            "swing": "straight", "start_sign": "segno", "end_sign": "fine"}],
        "tracks": [{"name": "Guitar", "instrument": "I", "capo": 1, "sound": "clean",
            "double_take": false, "volume": 50, "muted": false, "solo": false,
            "tuning": {"1": "E4", "2": "B3", "3": "G3", "4": "D3", "5": "A2", "6": "D2"},
            "bars": [{"voices": [{"beats": [
                {"duration": "1/8", "dots": 1, "tuplet": "3:2",
                 "marks": {"fermata": true, "text": "t", "barre": {"fret": 3, "half": true},
                    "rake": {"direction": "up", "strings": 2}, "dynamic": "p",
                    "whammy": [{"time": 0, "quarter_tones": 0}, {"time": 12, "quarter_tones": 4}],
                    "grace": [{"string": 1, "fret": 3, "length": "1/16", "transition": "bend"}]},
                 "notes": [
                    {"string": 1, "fret": 3, "tied": false,
                     "marks": {"legato": true, "trill": {"fret": 5, "speed": "1/16"},
                        "harmonic": {"kind": "artificial", "touch": 12}, "accent": "heavy"}},
                    {"string": 4, "fret": "x", "marks": {"pick_scrape": "up"}}]}
            ]}]}]}],
    })
}

/// What a file is broken with, one place at a time.
fn hostile_values() -> Vec<Value> {
    vec![
        json!(null),
        json!(true),
        json!(-1),
        json!(0),
        json!(2),
        json!(7),
        json!(255),
        json!(18446744073709551615_u64),
        json!(1.5),
        json!(""),
        json!("x"),
        json!("0"),
        json!("-1/8"),
        json!("1/0"),
        json!("1/7"),
        json!("33"),
        json!("E minor \"\n\\"),
        json!("9223372036854775807/1"),
        json!("1/9223372036854775783"),
        json!("32:1/32:1/32:1"),
        json!("1:32/1:32/1:32"),
        json!("é".repeat(201)),
        json!("open_e"),
        json!([]),
        json!([0, 9]),
        json!({}),
        json!({"bar": 1}),
    ]
}

/// Every place in `value` that holds a value, as a JSON pointer, children first.
fn pointers(value: &Value, at: String, into: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                pointers(value, format!("{at}/{key}"), into);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                pointers(value, format!("{at}/{index}"), into);
            }
        }
        _ => {}
    }
    into.push(at);
}

/// FNV-1a, 64 bits.
fn checksum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// "ok" with the checksum of the song written again, or the message. "~" stands for words that
/// come from serde.
fn verdict(text: &str) -> String {
    let error = match decode_song(text) {
        Ok(song) => return format!("ok {}", checksum(&encode_song(&song))),
        Err(error) => error,
    };
    if let SongFileError::Json(words) = &error {
        let theirs = ["invalid ", "unknown field", "unknown variant", "expected "];
        if theirs.iter().any(|start| words.starts_with(start)) || words.contains(" at line ") {
            return "~".into();
        }
    }
    error.to_string()
}

/// The verdict on the small file with each hostile value at each place: one line per place, with
/// numbers into the list of verdicts.
fn broken_files(golden: &mut Golden) {
    let file = small_file();
    let mut places = Vec::new();
    pointers(&file, String::new(), &mut places);
    let mut verdicts: Vec<String> = Vec::new();
    let lines: Vec<String> = places
        .iter()
        .map(|place| {
            let numbers: Vec<String> = hostile_values()
                .into_iter()
                .map(|value| {
                    // serde also reads a struct from a list of its values; the port does not.
                    let is_struct = file.pointer(place).is_some_and(Value::is_object)
                        && !place.is_empty()
                        && !place.ends_with("/tuning");
                    let as_list = value.is_array() && is_struct;
                    let mut broken = file.clone();
                    *broken.pointer_mut(place).expect("a place") = value;
                    let verdict = if as_list {
                        "~".into()
                    } else {
                        verdict(&broken.to_string())
                    };
                    let known = verdicts.iter().position(|known| *known == verdict);
                    let number = known.unwrap_or_else(|| {
                        verdicts.push(verdict);
                        verdicts.len() - 1
                    });
                    number.to_string()
                })
                .collect();
            numbers.join(" ")
        })
        .collect();
    golden.strings("GOLDEN_SMALL_FILE", &[file.to_string()]);
    let values: Vec<String> = hostile_values().iter().map(Value::to_string).collect();
    golden.strings("GOLDEN_HOSTILE_VALUES", &values);
    golden.strings("GOLDEN_VERDICTS", &verdicts);
    golden.strings("GOLDEN_BROKEN_FILES", &lines);
}

/// Whole texts that are no song, or a song in an odd spelling.
fn odd_files(golden: &mut Golden) {
    let small = small_file().to_string();
    let with = |from: &str, to: &str| {
        assert!(small.contains(from), "{from}");
        small.replacen(from, to, 1)
    };
    let texts = [
        String::new(),
        "not json".into(),
        "[]".into(),
        "{}".into(),
        "{\"format_version\":1}".into(),
        "{\"format_version\":1.0}".into(),
        "{\"format_version\":\"1\"}".into(),
        "{\"format_version\":-1}".into(),
        "{\"format_version\":2,\"other\":[]}".into(),
        "{\"format_version\":2,\"format_version\":1}".into(),
        "{\"format_version\":18446744073709551616}".into(),
        "{\"format_version\":2}}".into(),
        format!("{small} x"),
        format!(" \n\t{small}\r\n "),
        format!("\u{feff}{small}"),
        // The last of two equal keys counts.
        with("\"capo\":1", "\"capo\":99,\"capo\":2"),
        with("\"fermata\":true", "\"fermata\":7,\"fermata\":true"),
        with("\"text\":\"t\"", "\"text\":\"t\",\"text\":\"u\""),
        with(
            "\"direction\":\"up\"",
            "\"direction\":7,\"direction\":\"down\"",
        ),
        with("\"1\":\"E4\"", "\"1\":\"x\",\"1\":\"D4\""),
        // Escapes in keys and texts.
        with("\"capo\"", "\"\\u0063apo\""),
        with("\"fermata\"", "\"fermat\\u0061\""),
        with(
            "\"text\":\"t\"",
            "\"text\":\"\\u00a0\\u2003a\\ud834\\udd2ab\\n\\u3000\"",
        ),
        with("\"title\":\"T\"", "\"title\":\"\\ud834\""),
        with("\"title\":\"T\"", "\"title\":\"\u{1}\""),
        with("\"text\":\"t\"", "\"text\":\"\\ud834\""),
        with("\"text\":\"t\"", "\"text\":\"\\u00a0\\u3000\""),
        // Missing fields.
        with("\"meter\":\"4/4\",", ""),
        with(",\"tempo_bpm\":120", ""),
        with("\"fifths\":0,", ""),
        with(",\"mode\":\"major\"", ""),
        with("\"name\":\"Guitar\",", ""),
        with("\"duration\":\"1/8\",", ""),
        with("\"direction\":\"up\",", ""),
        with("\"kind\":\"artificial\",", ""),
        with("\"fret\":3,\"length\"", "\"length\""),
        // Numbers.
        with("\"capo\":1", "\"capo\":1e0"),
        with("\"capo\":1", "\"capo\":-0"),
        with("\"capo\":1", "\"capo\":01"),
        with("\"fifths\":0", "\"fifths\":-8"),
        with("\"fifths\":0", "\"fifths\":-129"),
        with("\"tempo_bpm\":120", "\"tempo_bpm\":19"),
        with("\"duration\":\"1/8\"", "\"duration\":\"+1/+8\""),
        with("\"duration\":\"1/8\"", "\"duration\":\"1/37\""),
        with("\"dots\":1", "\"dots\":4"),
        with("\"string\":4", "\"string\":1"),
        with("\"fret\":\"x\"", "\"fret\":3"),
        with("\"meter\":\"4/4\"", "\"meter\":\"65/4\""),
        // Rules of the song model.
        with(
            "\"voices\":[",
            "\"voices\":[{\"beats\":[]},{\"beats\":[]},{\"beats\":[]},{\"beats\":[]},",
        ),
        with("\"voices\":[", "\"voices\":[]},{\"voices\":["),
        with("\"legato\":true", "\"legato\":true,\"slide_out\":\"shift\""),
        with("\"legato\":true", "\"legato\":true,\"slide_out\":\"up\""),
        with("\"string\":4", "\"string\":3"),
        with("\"E4\"", "\"G7\""),
        with("\"fret\":3,\"length\"", "\"fret\":25,\"length\""),
    ];
    golden.strings("GOLDEN_ODD_FILES", &texts);
    let verdicts: Vec<String> = texts.iter().map(|text| verdict(text)).collect();
    golden.strings("GOLDEN_ODD_VERDICTS", &verdicts);
}

fn sign(alteration: Accidental) -> &'static str {
    match alteration {
        Accidental::DoubleFlat => "bb",
        Accidental::Flat => "b",
        Accidental::Natural => "n",
        Accidental::Sharp => "#",
        Accidental::DoubleSharp => "##",
    }
}

fn pitch(pitch: WrittenPitch) -> String {
    let letter = match pitch.letter {
        Letter::C => "C",
        Letter::D => "D",
        Letter::E => "E",
        Letter::F => "F",
        Letter::G => "G",
        Letter::A => "A",
        Letter::B => "B",
    };
    format!("{letter}{}{}", sign(pitch.alteration), pitch.octave)
}

/// Every key: its label, then the spelling of the octave from middle C.
fn keys(golden: &mut Golden) {
    let keys = (-7..=7).flat_map(|fifths| {
        [Mode::Major, Mode::Minor].map(|mode| Key::new(fifths, mode).expect("a key"))
    });
    let lines: Vec<String> = keys
        .map(|key| {
            let spelled: Vec<String> = (60..72).map(|midi| pitch(key.spell(midi))).collect();
            let file = serde_json::to_string(&key).expect("a key as JSON");
            format!("{}|{file}|{}", key.label(), spelled.join(" "))
        })
        .collect();
    golden.strings("GOLDEN_KEYS", &lines);
}

/// One line per bar of the technique song and the full file: "pitch printed-sign" of each note,
/// grace notes before a colon. Then the overview, as the bits of its numbers.
fn drawn(golden: &mut Golden) {
    let full = decode_song(&full_file().to_string()).expect("a song");
    let mut notation = Vec::new();
    let mut strips = Vec::new();
    for song in [technique_song(), full] {
        let track = &song.tracks[0];
        for (bar, master) in track.bars.iter().zip(&song.bars) {
            let voices = notate_voices(bar, track.sounding_tuning(), master.key);
            let notes = |notes: &[tabslinger_core::NotatedNote]| {
                let of = |note: &tabslinger_core::NotatedNote| {
                    let written = note.pitch.map_or("x".into(), pitch);
                    format!("{written}{}", note.accidental.map_or("", |_| "!"))
                };
                notes.iter().map(of).collect::<Vec<_>>().join(" ")
            };
            let voices = voices.iter().map(|voice| {
                let beats = voice
                    .iter()
                    .map(|beat| format!("{}:{}", notes(&beat.grace), notes(&beat.notes)));
                beats.collect::<Vec<_>>().join(",")
            });
            notation.push(voices.collect::<Vec<_>>().join("|"));
        }
        strips.extend(overview(&song, 0).into_iter().map(|bar| {
            let section = bar
                .section
                .map_or(String::new(), |s| format!("{} {}", s.letter, s.name));
            let ticks = bar.ticks.iter().map(|tick| {
                let bits = [tick.x, tick.width, tick.height].map(f32::to_bits);
                format!("{} {} {}", bits[0], bits[1], bits[2])
            });
            format!("{section}|{}", ticks.collect::<Vec<_>>().join(","))
        }));
    }
    golden.strings("GOLDEN_NOTATION", &notation);
    golden.strings("GOLDEN_OVERVIEW", &strips);
}

pub fn write() -> io::Result<()> {
    let full = decode_song(&full_file().to_string()).expect("a song");
    let mut songs = Golden::new("core", "Song files.");
    songs.strings("GOLDEN_SAMPLE_SONG", &[encode_song(&sample_song())]);
    songs.strings("GOLDEN_LONG_SONG", &[encode_song(&long_sample_song(40))]);
    songs.strings("GOLDEN_TECHNIQUE_SONG", &[encode_song(&technique_song())]);
    songs.strings("GOLDEN_FULL_SONG", &[encode_song(&full)]);
    songs.strings("GOLDEN_FULL_FILE", &[full_file().to_string()]);
    songs.save("core/golden/songs_golden_tests.blood")?;

    let mut files = Golden::new(
        "core",
        "Broken and odd song files, and what is said of them.",
    );
    broken_files(&mut files);
    odd_files(&mut files);
    files.save("core/golden/broken_files_golden_tests.blood")?;

    let mut notation = Golden::new("core", "Keys, notation and the section strip.");
    keys(&mut notation);
    drawn(&mut notation);
    notation.save("core/golden/notation_golden_tests.blood")
}
