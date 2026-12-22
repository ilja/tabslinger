//! The technique, mark, tuplet and time tools, one family at a time.

use serde_json::{Value, json};
use tabslinger_core::{BeatContent, OpenDocument, Song, sample_song};
use tabslinger_mcp::{ToolReply, call_tool};

/// The sample with every mark taken off.
fn plain_sample() -> Song {
    let mut song = sample_song();
    for bar in &mut song.tracks[0].bars {
        for beat in bar.voices.iter_mut().flat_map(|voice| &mut voice.beats) {
            beat.marks = Default::default();
            if let BeatContent::Notes { first, others } = &mut beat.content {
                first.marks = Default::default();
                others
                    .iter_mut()
                    .for_each(|note| note.marks = Default::default());
            }
        }
    }
    song
}

/// The plain sample song and calls that keep its revision.
struct Agent(OpenDocument);

impl Agent {
    fn new() -> Self {
        Self(OpenDocument::new(plain_sample()))
    }

    fn call(&mut self, tool: &str, args: Value) -> ToolReply {
        let mut arguments = args.as_object().expect("object args").clone();
        arguments.insert("document".into(), json!("d1"));
        arguments.insert(
            "expected_revision".into(),
            json!(self.0.document().revision()),
        );
        call_tool(&mut self.0, true, tool, arguments)
    }

    fn edit(&mut self, tool: &str, args: Value) -> Value {
        let reply = self.call(tool, args);
        assert!(!reply.is_error, "{tool}: {}", reply.result);
        reply.result
    }

    fn refuse(&mut self, tool: &str, args: Value) -> String {
        let reply = self.call(tool, args);
        assert!(reply.is_error, "{tool}: {}", reply.result);
        reply.result["code"].as_str().expect("a code").to_string()
    }

    /// A read tool's reply; it takes no revision.
    fn read(&mut self, tool: &str, args: Value) -> Value {
        let arguments = args.as_object().expect("object args").clone();
        let reply = call_tool(&mut self.0, true, tool, arguments);
        assert!(!reply.is_error, "{tool}: {}", reply.result);
        reply.result
    }

    /// The get_bars lines of one bar, without the header lines.
    fn bar(&mut self, bar: u32) -> Vec<String> {
        let args = json!({"first_bar": bar, "last_bar": bar});
        let reply = call_tool(
            &mut self.0,
            true,
            "get_bars",
            args.as_object().expect("object args").clone(),
        );
        let text = reply.result["text"].as_str().expect("text");
        text.lines().skip(3).map(str::to_string).collect()
    }
}

#[test]
fn tuplet_and_time_tools_reshape_a_bar() {
    let mut agent = Agent::new();
    agent.edit(
        "make_tuplet",
        json!({"bar": 1, "pos": "0", "to_pos": "1/4", "tuplet": "3:2"}),
    );
    assert_eq!(agent.bar(1)[0], "pos 0 length 1/8 tuplet 3:2 notes 5:9");
    agent.edit("remove_tuplet", json!({"bar": 1, "pos": "1/12"}));
    assert_eq!(agent.bar(1)[1], "pos 1/8 length 1/8 notes 4:7");

    let reply = agent.edit(
        "insert_time",
        json!({"bar": 2, "pos": "1/2", "length": "1/8"}),
    );
    assert_eq!(reply["replaced"][0]["at"]["pos"], "3/4");
    assert_eq!(agent.bar(2)[1], "pos 1/2 length 1/8 rest");
    agent.edit(
        "delete_time",
        json!({"bar": 2, "pos": "1/2", "length": "1/8"}),
    );
    assert_eq!(agent.bar(2)[1], "pos 1/2 length 1/8 notes 3:7");

    let nested = agent.edit(
        "write_beat",
        json!({"bar": 8, "pos": "0", "length": "1/8", "tuplet": "3:2/5:4", "notes": []}),
    );
    assert_eq!(nested["changed"], true);
    assert_eq!(agent.bar(8)[0], "pos 0 length 1/8 tuplet 3:2/5:4 rest");

    assert_eq!(
        agent.refuse("remove_tuplet", json!({"bar": 1, "pos": "0"})),
        "no_tuplet"
    );
    assert_eq!(
        agent.refuse(
            "write_beat",
            json!({"bar": 1, "pos": "0", "length": "1/8", "tuplet": "40:2"})
        ),
        "invalid_arguments"
    );
}

#[test]
fn note_technique_tools_mark_notes_and_validate_finds_lost_targets() {
    let mut agent = Agent::new();
    agent.edit(
        "set_technique",
        json!({"bar": 1, "pos": "1/8", "string": 4, "technique": {"type": "legato"}}),
    );
    agent.edit(
        "set_technique",
        json!({"bar": 2, "pos": "3/4", "string": 2,
            "technique": {"type": "harmonic", "kind": "artificial"}}),
    );
    agent.edit(
        "set_technique",
        json!({"bar": 5, "pos": "0", "to": {"bar": 5, "pos": "7/8"},
            "technique": {"type": "palm_mute"}}),
    );
    assert_eq!(agent.bar(1)[1], "pos 1/8 length 1/8 notes 4:7{legato}");
    assert_eq!(
        agent.bar(2)[3],
        "pos 3/4 length 1/4 notes 2:8{harm artificial 12}"
    );
    assert_eq!(agent.bar(5)[3], "pos 3/8 length 1/8 notes 5:x{pm}");
    agent.edit(
        "set_note",
        json!({"bar": 5, "pos": "0", "string": 5, "fret": "x"}),
    );
    assert_eq!(agent.bar(5)[0], "pos 0 length 1/8 notes 5:x{pm}");

    agent.edit("delete_beat", json!({"bar": 1, "pos": "1/4"}));
    agent.edit("clear_range", json!({"first_bar": 2, "last_bar": 8}));
    agent.edit("delete_beat", json!({"bar": 1, "pos": "5/8"}));
    let reply = call_tool(&mut agent.0, true, "validate", Default::default());
    assert!(
        reply.result["dangling_techniques"]
            .as_array()
            .expect("warnings")
            .iter()
            .any(|warning| warning["code"] == "dangling_technique" && warning["pos"] == "1/8"),
        "{}",
        reply.result
    );

    agent.edit(
        "clear_technique",
        json!({"bar": 1, "pos": "1/8", "string": 4, "type": "legato"}),
    );
    assert_eq!(agent.bar(1)[1], "pos 1/8 length 1/8 notes 4:7");
    assert_eq!(
        agent.refuse(
            "set_technique",
            json!({"bar": 1, "pos": "0", "technique": {"type": "ghost"}})
        ),
        "string_required"
    );
    assert_eq!(
        agent.refuse(
            "set_technique",
            json!({"bar": 1, "pos": "0", "string": 5, "technique": {"type": "trill", "fret": 40}})
        ),
        "invalid_arguments"
    );
}

#[test]
fn curve_tools_bend_a_note_and_dive_a_beat() {
    let mut agent = Agent::new();
    let points = json!([
        {"time": 0, "quarter_tones": 0},
        {"time": 4, "quarter_tones": 4},
        {"time": 8, "quarter_tones": 4},
        {"time": 12, "quarter_tones": 0}
    ]);
    agent.edit(
        "set_technique",
        json!({"bar": 6, "pos": "1/4", "string": 2,
            "technique": {"type": "bend", "points": points}}),
    );
    agent.edit(
        "set_technique",
        json!({"bar": 8, "pos": "0", "technique": {"type": "whammy", "points": [
            {"time": 0, "quarter_tones": 0}, {"time": 12, "quarter_tones": -8}
        ]}}),
    );
    assert_eq!(
        agent.bar(6)[1],
        "pos 1/4 length 1/2 notes 2:10{bend 0@0 4@4 4@8 0@12}"
    );
    assert_eq!(
        agent.bar(8)[0],
        "pos 0 length 1 notes 3:9 4:9 5:7 beat{whammy 0@0 -8@12}"
    );
    assert_eq!(
        agent.refuse(
            "set_technique",
            json!({"bar": 6, "pos": "1/4", "string": 2, "technique": {"type": "bend", "points": [
                {"time": 0, "quarter_tones": 0}, {"time": 6, "quarter_tones": 4}
            ]}})
        ),
        "invalid_arguments"
    );
    agent.edit(
        "clear_technique",
        json!({"bar": 8, "pos": "0", "type": "whammy"}),
    );
    assert_eq!(agent.bar(8)[0], "pos 0 length 1 notes 3:9 4:9 5:7");
}

#[test]
fn beat_technique_tools_add_grace_notes_and_strums() {
    let mut agent = Agent::new();
    agent.edit(
        "set_technique",
        json!({"bar": 8, "pos": "0", "technique": {"type": "grace", "notes": [
            {"string": 5, "fret": 5, "transition": "slide"}
        ]}}),
    );
    agent.edit(
        "set_technique",
        json!({"bar": 8, "pos": "0", "technique": {"type": "strum", "direction": "down"}}),
    );
    agent.edit(
        "set_technique",
        json!({"bar": 8, "pos": "0", "technique": {"type": "rasgueado", "pattern": "mi"}}),
    );
    assert_eq!(
        agent.bar(8)[0],
        "pos 0 length 1 notes 3:9 4:9 5:7 beat{grace 5:5 1/32 slide; strum down; rasg mi}"
    );
    assert_eq!(
        agent.refuse(
            "set_technique",
            json!({"bar": 8, "pos": "0", "string": 5,
                "technique": {"type": "tremolo_picking"}})
        ),
        "string_not_allowed"
    );
}

#[test]
fn a_rake_is_set_printed_refused_and_cleared() {
    let mut agent = Agent::new();
    agent.edit(
        "set_technique",
        json!({"bar": 8, "pos": "0", "technique": {"type": "rake", "direction": "up"}}),
    );
    assert_eq!(
        agent.bar(8)[0],
        "pos 0 length 1 notes 3:9 4:9 5:7 beat{rake up 3}"
    );
    assert_eq!(
        agent.refuse(
            "set_technique",
            json!({"bar": 8, "pos": "0",
                "technique": {"type": "rake", "direction": "up", "strings": 6}})
        ),
        "invalid_arguments"
    );
    agent.edit(
        "clear_technique",
        json!({"bar": 8, "pos": "0", "type": "rake"}),
    );
    assert_eq!(agent.bar(8)[0], "pos 0 length 1 notes 3:9 4:9 5:7");
}

#[test]
fn mark_repeat_and_ending_tools_print_on_beats_and_bars() {
    let mut agent = Agent::new();
    agent.edit(
        "set_mark",
        json!({"bar": 8, "pos": "0", "mark": {"type": "fermata"}}),
    );
    agent.edit(
        "set_mark",
        json!({"bar": 1, "pos": "0", "to": {"bar": 1, "pos": "1/8"},
            "mark": {"type": "hairpin", "direction": "crescendo"}}),
    );
    agent.edit(
        "batch",
        json!({"steps": [
            {"tool": "set_mark", "bar": 1, "pos": "0", "mark": {"type": "dynamic", "level": "p"}},
            {"tool": "set_mark", "bar": 1, "pos": "0",
                "mark": {"type": "chord_name", "name": "Em"}},
            {"tool": "set_repeat", "bar": 1, "start": true},
            {"tool": "set_repeat", "bar": 4, "count": 3},
            {"tool": "set_ending", "bar": 4, "numbers": [1]}
        ]}),
    );
    assert_eq!(
        agent.bar(1)[0],
        "pos 0 length 1/8 notes 5:9 beat{p; cresc; chord \"Em\"}"
    );
    assert_eq!(agent.bar(1)[1], "pos 1/8 length 1/8 notes 4:7 beat{cresc}");
    assert_eq!(
        agent.bar(8)[0],
        "pos 0 length 1 notes 3:9 4:9 5:7 beat{fermata}"
    );
    let song = agent.0.document().song();
    assert!(song.bars[0].repeat_start);
    assert_eq!(song.bars[3].repeat_end.map(|count| count.get()), Some(3));
    assert_eq!(song.bars[3].ending.numbers().collect::<Vec<_>>(), [1]);
    agent.edit(
        "clear_mark",
        json!({"bar": 8, "pos": "0", "type": "fermata"}),
    );
    assert_eq!(agent.bar(8)[0], "pos 0 length 1 notes 3:9 4:9 5:7");
}

#[test]
fn a_sound_mark_is_set_read_as_text_and_json_and_cleared() {
    let mut agent = Agent::new();
    agent.edit(
        "set_mark",
        json!({"bar": 8, "pos": "0", "mark": {"type": "sound", "sound": "distorted"}}),
    );
    assert_eq!(
        agent.bar(8)[0],
        "pos 0 length 1 notes 3:9 4:9 5:7 beat{sound distorted}"
    );
    let args = json!({"first_bar": 8, "last_bar": 8, "format": "json"});
    let reply = call_tool(
        &mut agent.0,
        true,
        "get_bars",
        args.as_object().expect("object args").clone(),
    );
    let text = reply.result.to_string();
    assert!(text.contains(r#""sound":"distorted""#), "{text}");
    agent.edit(
        "set_mark",
        json!({"bar": 7, "pos": "0", "to": {"bar": 7, "pos": "0"},
            "mark": {"type": "sound", "sound": "distorted"}}),
    );
    assert!(agent.bar(7)[0].ends_with("beat{sound distorted}"));
    assert!(
        agent.bar(7)[1].ends_with("beat{sound clean}"),
        "{:?}",
        agent.bar(7)
    );
    agent.edit("clear_mark", json!({"bar": 8, "pos": "0", "type": "sound"}));
    assert_eq!(agent.bar(8)[0], "pos 0 length 1 notes 3:9 4:9 5:7");
}

#[test]
fn swing_and_sign_tools_show_in_bars_outline_and_validate() {
    let mut agent = Agent::new();
    agent.edit("set_swing", json!({"bar": 2, "swing": "eighths"}));
    agent.edit("set_sign", json!({"bar": 2, "sign": "segno"}));
    agent.edit("set_sign", json!({"bar": 2, "sign": "ds_al_coda"}));
    assert_eq!(
        agent.refuse("set_sign", json!({"bar": 2, "sign": "fine"})),
        "sign_taken"
    );

    let reply = agent.read("get_bars", json!({"first_bar": 2, "last_bar": 2}));
    let line = reply["text"].as_str().expect("text");
    assert!(line.contains("swing eighths"), "{line}");
    assert!(line.contains("sign segno sign ds_al_coda"), "{line}");

    let json = agent.read(
        "get_bars",
        json!({"first_bar": 2, "last_bar": 2, "format": "json"}),
    );
    assert_eq!(json["bars"][0]["swing"], "eighths");
    assert_eq!(json["bars"][0]["end_sign"], "ds_al_coda");

    let outline = agent.read("get_outline", json!({}));
    assert_eq!(
        outline["swing_changes"][0],
        json!({"bar": 2, "swing": "eighths"})
    );
    assert_eq!(outline["signs"][1], json!({"bar": 2, "sign": "ds_al_coda"}));

    let validated = agent.read("validate", json!({}));
    assert_eq!(validated["signs"][0]["code"], "no_target", "{validated}");

    agent.edit("clear_sign", json!({"bar": 2, "at": "end"}));
    agent.edit("set_swing", json!({"bar": 2, "swing": "straight"}));
    let outline = agent.read("get_outline", json!({}));
    assert_eq!(outline["signs"], json!([{"bar": 2, "sign": "segno"}]));
    assert_eq!(outline["swing_changes"], Value::Null);
}

#[test]
fn pick_strokes_barres_and_octave_signs_are_set_read_and_cleared() {
    let mut agent = Agent::new();
    agent.edit(
        "set_technique",
        json!({"bar": 1, "pos": "0", "technique": {"type": "pick_stroke", "direction": "up"}}),
    );
    let to = json!({"bar": 1, "pos": "1/8"});
    for mark in [
        json!({"type": "barre", "fret": 7, "half": true}),
        json!({"type": "octave", "shift": "15mb"}),
    ] {
        agent.edit(
            "set_mark",
            json!({"bar": 1, "pos": "0", "to": to, "mark": mark}),
        );
    }
    let reply = agent.read("get_bars", json!({"first_bar": 1, "last_bar": 1}));
    let text = reply["text"].as_str().expect("text");
    assert!(text.contains("pick up"), "{text}");
    assert!(text.contains("half barre 7; 15mb"), "{text}");
    let reply = agent.read(
        "get_bars",
        json!({"first_bar": 1, "last_bar": 1, "format": "json"}),
    );
    let marks = &reply["bars"][0]["voices"][0]["beats"][0];
    assert_eq!(marks["pick_stroke"], "up");
    assert_eq!(marks["barre"], json!({"fret": 7, "half": true}));
    assert_eq!(marks["octave"], "15mb");

    agent.edit(
        "clear_technique",
        json!({"bar": 1, "pos": "0", "type": "pick_stroke"}),
    );
    for kind in ["barre", "octave"] {
        agent.edit(
            "clear_mark",
            json!({"bar": 1, "pos": "0", "to": to, "type": kind}),
        );
    }
    let reply = agent.read("get_bars", json!({"first_bar": 1, "last_bar": 1}));
    let text = reply["text"].as_str().expect("text");
    assert!(
        !text.contains("pick") && !text.contains("barre") && !text.contains("15mb"),
        "{text}"
    );
}

#[test]
fn arpeggio_scrape_swell_and_wah_are_set_read_and_cleared() {
    let mut agent = Agent::new();
    agent.edit("clear_range", json!({"first_bar": 1, "last_bar": 1}));
    agent.edit(
        "write_beat",
        json!({"bar": 1, "pos": "0", "length": "1/4",
               "notes": [{"string": 6, "fret": "x"}, {"string": 3, "fret": 2}]}),
    );
    let set = |technique: Value| json!({"bar": 1, "pos": "0", "technique": technique});
    agent.edit(
        "set_technique",
        set(json!({"type": "arpeggio", "direction": "up", "speed": "1/64"})),
    );
    for mark in [
        json!({"type": "swell", "shape": "out"}),
        json!({"type": "wah", "pedal": "closed"}),
    ] {
        agent.edit("set_mark", json!({"bar": 1, "pos": "0", "mark": mark}));
    }
    let line = agent.bar(1)[0].clone();
    for word in ["arpeggio up 1/64", "swell out", "wah closed"] {
        assert!(line.contains(word), "{line}");
    }
    let reply = agent.read(
        "get_bars",
        json!({"first_bar": 1, "last_bar": 1, "format": "json"}),
    );
    let beat = &reply["bars"][0]["voices"][0]["beats"][0];
    assert_eq!(
        beat["arpeggio"],
        json!({"direction": "up", "speed": "1/64"})
    );
    assert_eq!(beat["swell"], "out");
    assert_eq!(beat["wah"], "closed");

    let scrape = json!({"type": "pick_scrape", "direction": "down"});
    let on_string =
        |string: u8| json!({"bar": 1, "pos": "0", "string": string, "technique": scrape});
    assert_eq!(agent.refuse("set_technique", on_string(3)), "scrape_string");
    agent.edit("set_technique", on_string(6));
    let line = agent.bar(1)[0].clone();
    assert!(line.contains("6:x{scrape down}"), "{line}");
    assert!(!line.contains("arpeggio"), "{line}");
    let report = agent.read("validate", json!({}));
    assert_eq!(report["errors"], json!([]));

    agent.edit(
        "clear_technique",
        json!({"bar": 1, "pos": "0", "string": 6, "type": "pick_scrape"}),
    );
    for kind in ["swell", "wah"] {
        agent.edit("clear_mark", json!({"bar": 1, "pos": "0", "type": kind}));
    }
    let line = agent.bar(1)[0].clone();
    for word in ["scrape", "swell", "wah"] {
        assert!(!line.contains(word), "{line}");
    }
}
