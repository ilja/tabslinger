//! Wrong and extreme values in files and command arguments are refused or handled; nothing
//! panics.

use proptest::prelude::*;
use serde_json::{Value, json};
use tabslinger_core::{
    Command, Song, bars_text, bars_view, decode_song, encode_song, execute, sample_song,
    tuplet_groups, validate,
};

/// One valid call of each command family, on beats of the sample.
fn commands() -> Vec<Value> {
    let at = |tool: &str, extra: Value| {
        let mut command = json!({"tool": tool, "track": 1, "voice": 1, "bar": 3, "pos": "1/4"});
        for (key, value) in extra.as_object().expect("an object") {
            command[key] = value.clone();
        }
        command
    };
    vec![
        at(
            "write_beat",
            json!({"length": "1/8", "dots": 1, "tuplet": "3:2/5:4",
            "notes": [{"string": 1, "fret": 3}]}),
        ),
        at("set_note", json!({"string": 2, "fret": "x"})),
        at("set_duration", json!({"length": "1", "tuplet": "1:32"})),
        at("make_tuplet", json!({"to_pos": "3/4", "tuplet": "5:4"})),
        at("remove_tuplet", json!({})),
        at("insert_time", json!({"length": "1/8"})),
        at("delete_time", json!({"length": "1/2"})),
        at(
            "set_technique",
            json!({"string": 2, "to": {"bar": 4, "pos": "0"},
            "technique": {"type": "vibrato", "width": "wide"}}),
        ),
        at(
            "set_technique",
            json!({"technique": {"type": "grace",
            "notes": [{"string": 2, "fret": 5, "length": "1/16", "transition": "bend"}]}}),
        ),
        at(
            "set_technique",
            json!({"string": 2, "technique": {"type": "bend",
            "points": [{"time": 0, "quarter_tones": 0}, {"time": 12, "quarter_tones": 4}]}}),
        ),
        at("clear_technique", json!({"string": 2, "type": "legato"})),
        at(
            "set_mark",
            json!({"to": {"bar": 4, "pos": "0"},
            "mark": {"type": "hairpin", "direction": "crescendo"}}),
        ),
        at("clear_mark", json!({"type": "text"})),
        json!({"tool": "set_repeat", "bar": 2, "start": true, "end": true, "count": 3}),
        json!({"tool": "set_ending", "bar": 2, "last_bar": 3, "numbers": [1, 2]}),
    ]
}

fn hostile_value() -> impl Strategy<Value = Value> {
    prop::sample::select(vec![
        json!(null),
        json!(true),
        json!(-1),
        json!(0),
        json!(7),
        json!(255),
        json!(4294967295_u64),
        json!(18446744073709551615_u64),
        json!(1.5),
        json!(""),
        json!("x"),
        json!("0"),
        json!("-1/8"),
        json!("1/0"),
        json!("1/7"),
        json!("31/32"),
        json!("33"),
        json!("9223372036854775807/1"),
        json!("1/9223372036854775783"),
        json!("32:1/32:1/32:1"),
        json!("1:32/1:32/1:32"),
        json!("é".repeat(300)),
        json!([]),
        json!([0, 9]),
        json!({}),
        json!({"bar": 4294967295_u64, "pos": "1/128"}),
    ])
}

/// Every place in `value` that holds a value, as a JSON pointer.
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
    if !at.is_empty() {
        into.push(at);
    }
}

fn mutate(value: &mut Value, choices: &[(prop::sample::Index, Value)]) {
    for (index, replacement) in choices {
        let mut places = Vec::new();
        pointers(value, String::new(), &mut places);
        if places.is_empty() {
            return;
        }
        let place = &places[index.index(places.len())];
        if let Some(slot) = value.pointer_mut(place) {
            *slot = replacement.clone();
        }
    }
}

/// Everything that reads a song.
fn read(song: &Song) {
    let _ = validate(song, None, None);
    for track in 1..=song.tracks.len() {
        let view = bars_view(song, u32::try_from(track).unwrap(), 1, None).unwrap();
        let _ = bars_text(&view);
    }
    for bar in song.tracks.iter().flat_map(|track| &track.bars) {
        for voice in &bar.voices {
            let _ = tuplet_groups(voice);
        }
    }
    if let Err(error) = decode_song(&encode_song(song)) {
        let text = encode_song(song);
        let value: Value = serde_json::from_str(&text).unwrap();
        let tabslinger_core::SongFileError::Invalid { path, .. } = &error else {
            panic!("{error}")
        };
        let pointer = format!("/{}", path.replace(['.', '['], "/").replace(']', ""));
        let beat = value.pointer(pointer.trim_end_matches("/duration"));
        panic!("{error}: {beat:?}")
    }
}

/// The sample after every command of `commands` that applies.
fn marked_song() -> Song {
    let mut song = sample_song();
    for command in commands() {
        let command: Command = serde_json::from_value(command).expect("a command");
        let mut copy = song.clone();
        if execute(&mut copy, &command).is_ok() {
            song = copy;
        }
    }
    song
}

fn changes(count: usize) -> impl Strategy<Value = Vec<(prop::sample::Index, Value)>> {
    prop::collection::vec((any::<prop::sample::Index>(), hostile_value()), 1..=count)
}

proptest! {
    #[test]
    fn hostile_arguments_never_panic(
        calls in prop::collection::vec((any::<prop::sample::Index>(), changes(2)), 1..12)
    ) {
        let templates = commands();
        let mut song = sample_song();
        for (which, changes) in calls {
            let mut call = which.get(&templates).clone();
            mutate(&mut call, &changes);
            let Ok(command) = serde_json::from_value::<Command>(call) else {
                continue;
            };
            let mut copy = song.clone();
            if execute(&mut copy, &command).is_ok() {
                song = copy;
                read(&song);
            }
        }
    }

    #[test]
    fn hostile_files_never_panic(
        changes in changes(3),
        calls in prop::collection::vec(any::<prop::sample::Index>(), 0..6),
    ) {
        let mut file: Value = serde_json::from_str(&encode_song(&marked_song())).unwrap();
        mutate(&mut file, &changes);
        let Ok(mut song) = decode_song(&file.to_string()) else {
            return Ok(());
        };
        read(&song);
        let templates = commands();
        for which in calls {
            let command: Command = serde_json::from_value(which.get(&templates).clone()).unwrap();
            let mut copy = song.clone();
            if execute(&mut copy, &command).is_ok() {
                song = copy;
                read(&song);
            }
        }
    }
}
