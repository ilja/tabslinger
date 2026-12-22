//! Runs of random commands on a document, and the JSON of commands, right and wrong.

use std::io;

use serde_json::{Map, Value, json};
use tabslinger_core::{
    Author, BarRef, Beat, Command, Document, Outcome, Song, StepInfo, StepKind, Touched,
    new_document_song, sample_song, technique_song,
};

use crate::random::Random;
use crate::song_text::{bar_lines, hash, json as text, song_lines};
use crate::writer::Golden;

const RUNS: u64 = 240;
const STEPS: usize = 18;

/// The song of run `run`.
fn song_of(run: u64) -> Song {
    match run % 3 {
        0 => sample_song(),
        1 => technique_song(),
        _ => new_document_song(),
    }
}

/// Where a random command goes: mostly a beat of the song, sometimes anywhere.
struct Place {
    track: usize,
    bar: usize,
    voice: usize,
    pos: String,
    string: usize,
}

const POSITIONS: [&str; 14] = [
    "0", "1/16", "1/8", "1/4", "3/8", "1/2", "5/8", "3/4", "7/8", "1/12", "1/6", "1", "15/16",
    "-1/8",
];

fn place(random: &mut Random, song: &Song) -> Place {
    let track = random.below(song.tracks.len());
    // Mostly a bar that holds something.
    let mut bar = random.below(song.tracks[track].bars.len());
    for _ in 0..8 {
        if song.tracks[track].bars[bar].voices[0].beats.is_empty() && random.chance(85) {
            bar = random.below(song.tracks[track].bars.len());
        }
    }
    let voices = &song.tracks[track].bars[bar].voices;
    let voice = random.below(voices.len());
    let starts = voices[voice].starts();
    let mut place = Place {
        track: track + 1,
        bar: bar + 1,
        voice: voice + 1,
        pos: random.pick(&POSITIONS).to_string(),
        string: 1 + random.below(6),
    };
    if !starts.is_empty() && random.chance(85) {
        let beat = random.below(starts.len());
        place.pos = starts[beat].to_string();
        let notes: Vec<_> = voices[voice].beats[beat].content.notes().collect();
        if !notes.is_empty() && random.chance(85) {
            place.string = usize::from(notes[random.below(notes.len())].string);
        }
    }
    if random.chance(4) {
        place.track = random.below(5);
    }
    if random.chance(4) {
        place.bar = random.below(song.bars.len() + 3);
    }
    if song.voices_enabled && random.chance(30) || random.chance(4) {
        place.voice = random.below(6);
    }
    if random.chance(3) {
        place.string = random.below(9);
    }
    place
}

fn at(place: &Place, tool: &str) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("tool".into(), tool.into());
    map.insert("bar".into(), place.bar.into());
    map.insert("pos".into(), place.pos.clone().into());
    if place.track != 1 {
        map.insert("track".into(), place.track.into());
    }
    if place.voice != 1 {
        map.insert("voice".into(), place.voice.into());
    }
    map
}

fn with(mut map: Map<String, Value>, more: Value) -> Value {
    map.extend(more.as_object().expect("an object").clone());
    Value::Object(map)
}

fn fret(random: &mut Random) -> Value {
    if random.chance(10) {
        "x".into()
    } else {
        random.below(26).into()
    }
}

fn value(random: &mut Random) -> Value {
    let mut value = json!({"length": random.pick(&["1", "1/2", "1/4", "1/4", "1/8", "1/8", "1/16", "1/32", "3/8"])});
    if random.chance(25) {
        value["dots"] = random.below(5).into();
    }
    if random.chance(30) {
        value["tuplet"] = random
            .pick(&["3:2", "3:2", "5:4", "7:4", "2:3", "3:2/5:4", "1:32"])
            .into();
    }
    value
}

fn words(random: &mut Random) -> Value {
    let long = "é".repeat(201);
    random
        .pick(&[
            "Verse",
            " Solo\u{a0}",
            "",
            " \u{2003}",
            "Ünïcode \u{1f3b8}",
            "a \"b\" \\ $c",
            &*long,
        ])
        .into()
}

const NOTE_TECHNIQUES: [&str; 24] = [
    r#"{"type":"legato"}"#,
    r#"{"type":"slide_out","slide":"shift"}"#,
    r#"{"type":"slide_out","slide":"legato"}"#,
    r#"{"type":"slide_out","slide":"down"}"#,
    r#"{"type":"slide_in","from":"above"}"#,
    r#"{"type":"vibrato"}"#,
    r#"{"type":"vibrato","width":"wide"}"#,
    r#"{"type":"palm_mute"}"#,
    r#"{"type":"let_ring"}"#,
    r#"{"type":"ghost"}"#,
    r#"{"type":"staccato"}"#,
    r#"{"type":"accent","strength":"heavy"}"#,
    r#"{"type":"attack","attack":"slap"}"#,
    r#"{"type":"trill","fret":12}"#,
    r#"{"type":"harmonic","kind":"pinch"}"#,
    r#"{"type":"harmonic","kind":"tapped","fret":19}"#,
    r#"{"type":"harmonic","kind":"artificial"}"#,
    r#"{"type":"bend","points":[{"time":0,"quarter_tones":0},{"time":12,"quarter_tones":4}]}"#,
    r#"{"type":"pick_scrape","direction":"down"}"#,
    r#"{"type":"pick_scrape","direction":"up"}"#,
    r#"{"type":"left_finger","finger":"thumb"}"#,
    r#"{"type":"right_finger","finger":"a"}"#,
    r#"{"type":"legato"}"#,
    r#"{"type":"palm_mute"}"#,
];

const BEAT_TECHNIQUES: [&str; 12] = [
    r#"{"type":"whammy","points":[{"time":0,"quarter_tones":-8},{"time":12,"quarter_tones":0}]}"#,
    r#"{"type":"grace","on_beat":true,"notes":[{"string":2,"fret":5,"transition":"bend"}]}"#,
    r#"{"type":"grace","notes":[{"string":6,"fret":1},{"string":5,"fret":"x","length":"1/16"}]}"#,
    r#"{"type":"grace","notes":[]}"#,
    r#"{"type":"tremolo_picking","speed":"1/8"}"#,
    r#"{"type":"strum","direction":"down"}"#,
    r#"{"type":"strum","direction":"up"}"#,
    r#"{"type":"rasgueado","pattern":"peami"}"#,
    r#"{"type":"pick_stroke","direction":"down"}"#,
    r#"{"type":"rake","direction":"up","strings":2}"#,
    r#"{"type":"rake","direction":"down"}"#,
    r#"{"type":"arpeggio","direction":"up","speed":"1/16"}"#,
];

const MARKS: [&str; 17] = [
    r#"{"type":"dynamic","level":"ff"}"#,
    r#"{"type":"hairpin","direction":"diminuendo"}"#,
    r#"{"type":"fermata"}"#,
    r#"{"type":"chord_name","name":"Am"}"#,
    r#"{"type":"text","text":" rit. "}"#,
    r#"{"type":"barre","fret":7}"#,
    r#"{"type":"barre","fret":5,"half":true}"#,
    r#"{"type":"octave","shift":"8va"}"#,
    r#"{"type":"octave","shift":"15mb"}"#,
    r#"{"type":"swell","shape":"in"}"#,
    r#"{"type":"swell","shape":"both"}"#,
    r#"{"type":"wah","pedal":"open"}"#,
    r#"{"type":"wah","pedal":"off"}"#,
    r#"{"type":"sound","sound":"distorted"}"#,
    r#"{"type":"sound","sound":"clean"}"#,
    r#"{"type":"barre","fret":7}"#,
    r#"{"type":"octave","shift":"8va"}"#,
];

/// A beat of the song that `wanted` holds for, by the numbers of commands.
fn find(random: &mut Random, song: &Song, wanted: impl Fn(&Beat) -> bool) -> Option<Place> {
    let mut found = Vec::new();
    for (track, data) in song.tracks.iter().enumerate() {
        for (bar, data) in data.bars.iter().enumerate() {
            for (voice, data) in data.voices.iter().enumerate() {
                for (beat, pos) in data.beats.iter().zip(data.starts()) {
                    if wanted(beat) {
                        let mut notes = beat.content.notes();
                        let string = notes.next().map_or(1, |note| usize::from(note.string));
                        found.push(Place {
                            track: track + 1,
                            bar: bar + 1,
                            voice: voice + 1,
                            pos: pos.to_string(),
                            string,
                        });
                    }
                }
            }
        }
    }
    let index = random.below(found.len().max(1));
    (index < found.len()).then(|| found.swap_remove(index))
}

/// The names in JSON of the marks that `marks` holds.
fn held(marks: &impl serde::Serialize) -> Vec<String> {
    let marks = serde_json::to_value(marks).expect("marks");
    let fields = marks.as_object().expect("an object");
    fields.keys().cloned().collect()
}

/// A command that takes a mark or technique off a beat that has it.
fn clearing(random: &mut Random, song: &Song) -> Option<Value> {
    const SCORE: [&str; 10] = [
        "dynamic",
        "hairpin",
        "fermata",
        "chord_name",
        "text",
        "barre",
        "octave",
        "swell",
        "wah",
        "sound",
    ];
    let place = find(random, song, |beat| {
        !held(&beat.marks).is_empty()
            || beat
                .content
                .notes()
                .any(|note| !held(&note.marks).is_empty())
    })?;
    let bar = &song.tracks[place.track - 1].bars[place.bar - 1];
    let voice = &bar.voices[place.voice - 1];
    let index = voice
        .starts()
        .iter()
        .position(|pos| pos.to_string() == place.pos)?;
    let beat = &voice.beats[index];
    let mut choices: Vec<Value> = Vec::new();
    for name in held(&beat.marks) {
        let name = if name == "tremolo" {
            "tremolo_picking"
        } else {
            &name
        };
        if name == "swell_joined" || name == "grace_on_beat" {
            continue;
        }
        let tool = if SCORE.contains(&name) {
            "clear_mark"
        } else {
            "clear_technique"
        };
        choices.push(with(at(&place, tool), json!({"type": name})));
    }
    for note in beat.content.notes() {
        for name in held(&note.marks) {
            choices.push(with(
                at(&place, "clear_technique"),
                json!({"type": name, "string": note.string}),
            ));
        }
    }
    (!choices.is_empty()).then(|| choices.swap_remove(random.below(choices.len())))
}

/// A `to` a little after `place`.
fn range_end(random: &mut Random, song: &Song, place: &Place) -> Value {
    let bar = place.bar + random.below(3);
    let voice = song
        .tracks
        .get(place.track.wrapping_sub(1))
        .and_then(|track| track.bars.get(bar.wrapping_sub(1)))
        .and_then(|bar| bar.voices.get(place.voice.wrapping_sub(1)));
    let starts = voice.map(|voice| voice.starts()).unwrap_or_default();
    if starts.is_empty() || random.chance(10) {
        return json!({"bar": bar, "pos": random.pick(&POSITIONS)});
    }
    json!({"bar": bar, "pos": starts[random.below(starts.len())]})
}

fn marked(random: &mut Random, song: &Song, place: &Place) -> Value {
    let mark: Value = serde_json::from_str(random.pick(&MARKS)).expect("a mark");
    let clear = random.chance(25);
    let mut map = at(place, if clear { "clear_mark" } else { "set_mark" });
    let kind = mark["type"].as_str().expect("a type");
    let ranged = ["hairpin", "barre", "octave", "swell", "sound"].contains(&kind);
    if random.chance(if ranged { 70 } else { 5 }) {
        map.insert("to".into(), range_end(random, song, place));
    }
    if clear {
        map.insert("type".into(), mark["type"].clone());
    } else {
        map.insert("mark".into(), mark);
    }
    Value::Object(map)
}

fn technique(random: &mut Random, song: &Song, place: &Place) -> Value {
    let on_beat = random.chance(40);
    let table: &[&str] = if on_beat {
        &BEAT_TECHNIQUES
    } else {
        &NOTE_TECHNIQUES
    };
    let technique: Value = serde_json::from_str(random.pick(table)).expect("a technique");
    let clear = random.chance(20);
    let mut map = at(
        place,
        if clear {
            "clear_technique"
        } else {
            "set_technique"
        },
    );
    let kind = technique["type"].as_str().expect("a type");
    let single = [
        "legato",
        "slide_out",
        "slide_in",
        "attack",
        "trill",
        "harmonic",
        "bend",
        "pick_scrape",
        "left_finger",
        "right_finger",
        "whammy",
        "grace",
        "rasgueado",
    ];
    let ranged = random.chance(if single.contains(&kind) { 5 } else { 50 });
    if on_beat == random.chance(5) && !(ranged && random.chance(50)) {
        map.insert("string".into(), place.string.into());
    }
    if ranged {
        map.insert("to".into(), range_end(random, song, place));
    }
    if clear {
        map.insert("type".into(), technique["type"].clone());
    } else {
        map.insert("technique".into(), technique);
    }
    Value::Object(map)
}

fn setting(random: &mut Random, song: &Song) -> Value {
    let bar = random.below(song.bars.len() + 2);
    let tracks = song.tracks.len();
    match random.below(17) {
        0 => json!({"tool": "set_song_info", "title": words(random)}),
        1 => json!({"tool": "set_song_info", "subtitle": words(random), "artist": words(random)}),
        2 => {
            json!({"tool": "set_tempo", "bar": bar, "bpm": random.pick(&[&19, &90, &120, &400, &401])})
        }
        3 => {
            json!({"tool": "set_key", "bar": bar, "key": random.pick(&["D minor", "Bb major", "E minor", "C# major"])})
        }
        4 | 5 => {
            json!({"tool": "set_time_signature", "bar": bar, "sig": random.pick(&["3/4", "4/4", "6/8", "2/2", "2/4", "5/4"])})
        }
        6 => {
            json!({"tool": "set_section", "bar": bar, "name": if random.chance(20) { Value::Null } else { words(random) }})
        }
        7 => {
            json!({"tool": "set_swing", "bar": bar, "swing": random.pick(&["straight", "eighths", "sixteenths"])})
        }
        8 => {
            json!({"tool": "set_sign", "bar": bar, "sign": random.pick(&["segno", "coda", "to_coda", "fine", "dc_al_fine", "ds_al_coda"])})
        }
        9 => json!({"tool": "clear_sign", "bar": bar}),
        10 => json!({"tool": "set_repeat", "bar": bar, "start": random.chance(50)}),
        11 => {
            json!({"tool": "set_repeat", "bar": bar, "end": random.pick(&[&json!(true), &json!(false), &json!(null)]).clone()})
        }
        12 => json!({"tool": "set_repeat", "bar": bar, "count": 2 + random.below(15)}),
        13 => {
            json!({"tool": "set_ending", "bar": bar, "last_bar": bar + random.below(3), "numbers": [1 + random.below(8)]})
        }
        14 | 15 => {
            let mut command = json!({"tool": "set_track", "track": 1 + random.below(tracks),
                "tuning": random.pick(&["standard", "drop_d", "open_e", "dadgad", "open_c", "half_step_down"]),
                "keep": random.pick(&["pitches", "pitches", "frets"])});
            if random.chance(30) {
                command["capo"] = random.below(14).into();
            }
            command
        }
        _ => {
            json!({"tool": "set_track", "track": 1 + random.below(tracks), "name": words(random), "volume": random.below(101),
            "muted": random.chance(50)})
        }
    }
}

fn structure(random: &mut Random, song: &Song) -> Value {
    let bars = song.bars.len();
    let tracks = song.tracks.len();
    match random.below(8) {
        0 | 1 => {
            json!({"tool": "insert_bars", "bar": 1 + random.below(bars + 2), "count": random.below(4)})
        }
        2 => {
            json!({"tool": "delete_bars", "bar": 1 + random.below(bars), "count": random.below(4)})
        }
        3 => {
            json!({"tool": "add_track", "name": words(random), "at": 1 + random.below(tracks + 1)})
        }
        4 => json!({"tool": "delete_track", "track": 1 + random.below(tracks)}),
        5 => json!({"tool": "duplicate_track", "track": 1 + random.below(tracks)}),
        6 => {
            json!({"tool": "move_track", "track": 1 + random.below(tracks), "to": 1 + random.below(tracks)})
        }
        _ => json!({"tool": "set_voices_enabled", "enabled": random.chance(75)}),
    }
}

/// A command that writes notes or changes lengths.
fn writing(random: &mut Random, place: &Place) -> Value {
    let string = place.string;
    match random.below(8) {
        0..=2 => {
            let mut notes = Vec::new();
            for string in 1..=6 {
                if random.chance(25) {
                    notes.push(json!({"string": string, "fret": fret(random)}));
                }
            }
            if random.chance(30) {
                notes.reverse();
            }
            let mut command = with(at(place, "write_beat"), value(random));
            if !notes.is_empty() {
                command["notes"] = notes.into();
            }
            command
        }
        3 | 4 => with(
            at(place, "set_note"),
            json!({"string": string, "fret": fret(random)}),
        ),
        5 => with(at(place, "delete_note"), json!({"string": string})),
        6 => with(at(place, "set_duration"), value(random)),
        _ => with(
            at(place, "set_tie"),
            json!({"string": string, "tied": random.chance(70)}),
        ),
    }
}

fn timing(random: &mut Random, song: &Song, place: &Place) -> Value {
    let length = random.pick(&["1/4", "1/8", "1/16", "1/2", "1/12", "1", "0"]);
    match random.below(6) {
        0 | 1 => {
            let end = range_end(random, song, place);
            let to_pos = end["pos"].clone();
            let tuplet = random.pick(&["3:2", "3:2", "5:4", "7:4", "2:3", "1:32"]);
            with(
                at(place, "make_tuplet"),
                json!({"to_pos": to_pos, "tuplet": tuplet}),
            )
        }
        2 => Value::Object(at(place, "remove_tuplet")),
        3 => with(at(place, "insert_time"), json!({"length": length})),
        4 => with(at(place, "delete_time"), json!({"length": length})),
        _ => Value::Object(at(place, "delete_beat")),
    }
}

pub fn command(random: &mut Random, song: &Song) -> Value {
    let place = place(random, song);
    if random.chance(6)
        && let Some(command) = clearing(random, song)
    {
        return command;
    }
    if random.chance(3)
        && let Some(place) = find(random, song, |beat| !beat.duration.tuplets.is_empty())
    {
        return Value::Object(at(&place, "remove_tuplet"));
    }
    match random.below(100) {
        0..=29 => writing(random, &place),
        30..=46 => timing(random, song, &place),
        47..=62 => technique(random, song, &place),
        63..=78 => marked(random, song, &place),
        79..=88 => setting(random, song),
        89..=97 => structure(random, song),
        _ => {
            json!({"tool": "clear_range", "track": place.track, "voice": place.voice, "first_bar": place.bar,
            "last_bar": place.bar + random.below(3)})
        }
    }
}

pub fn touched_text(touched: &Touched) -> String {
    match touched {
        Touched::AllBars => "*".into(),
        Touched::Bars(refs) => {
            let bar = |at: &BarRef| format!("{}:{}", at.track, at.bar);
            refs.iter().map(bar).collect::<Vec<_>>().join(",")
        }
    }
}

/// "3+ 0:1 <hash>": the revision, whether the song changed, the touched bars, and the hash of
/// all else the reply says and of the touched bars.
pub fn outcome_text(outcome: &Outcome, song: &Song) -> String {
    let mut lines = vec![
        text(&outcome.created),
        text(&outcome.replaced),
        text(&outcome.unfit),
        text(&outcome.tracks),
        text(&outcome.warnings),
    ];
    match &outcome.touched {
        Touched::AllBars => lines.extend(song_lines(song)),
        Touched::Bars(refs) => {
            for at in refs {
                bar_lines(&song.tracks[at.track].bars[at.bar], &mut lines);
            }
        }
    }
    let changed = if outcome.changed { "+" } else { "=" };
    let touched = touched_text(&outcome.touched);
    format!("{}{changed} {touched} {}", outcome.revision, hash(&lines))
}

fn history_lines(document: &Document) -> Vec<String> {
    let steps = document.history();
    let line = |step: &StepInfo| {
        let kind = match step.kind {
            StepKind::Edit => "edit".to_string(),
            StepKind::Undo { of } => format!("undo {of}"),
            StepKind::Redo { of } => format!("redo {of}"),
        };
        let touched = touched_text(&step.touched);
        format!(
            "{} {} {} {touched} {} {kind} {}",
            step.revision, step.author, step.label, step.applied, step.undone
        )
    };
    steps.iter().map(line).collect()
}

/// One step of a run as "<how>\t<commands>\t<result>".
fn step(random: &mut Random, document: &mut Document, amendable: &mut bool) -> String {
    let history = document.history();
    let agent_step = |step: &StepInfo| {
        step.applied && step.author == Author::Agent && step.kind == StepKind::Edit
    };
    let result = |document: &Document, outcome: Result<Outcome, String>| match outcome {
        Ok(outcome) => outcome_text(&outcome, document.song()),
        Err(message) => format!("!{message}"),
    };
    let roll = random.below(100);
    let (how, commands, outcome) = if roll < 9 {
        (
            "undo",
            Vec::new(),
            document.undo().map_err(|e| e.to_string()),
        )
    } else if roll < 18 && (document.can_redo() || roll < 10) {
        (
            "redo",
            Vec::new(),
            document.redo().map_err(|e| e.to_string()),
        )
    } else if roll < 28 && (history.iter().any(agent_step) || roll < 19) {
        let redo = random.chance(if history.iter().any(|step| step.undone) {
            60
        } else {
            4
        });
        let done = if redo {
            document.agent_redo(None)
        } else {
            document.agent_undo(None)
        };
        let done = done.map(|done| done.outcome).map_err(|e| e.to_string());
        (
            if redo { "agent_redo" } else { "agent_undo" },
            Vec::new(),
            done,
        )
    } else if roll < 36 {
        // The commands of a batch are made for the song before it.
        let count = 2 + random.below(3);
        let commands: Vec<Value> = (0..count)
            .map(|_| command(random, document.song()))
            .collect();
        let parsed: Vec<Command> = commands.iter().map(parsed).collect();
        let outcome = document.apply_all(Author::Agent, "batch", &parsed);
        ("batch", commands, outcome.map_err(|e| e.to_string()))
    } else if roll < 46 && *amendable {
        let place = place(random, document.song());
        let command = with(
            at(&place, "set_note"),
            json!({"string": place.string, "fret": fret(random)}),
        );
        let outcome = document.amend_last(Author::User, "amend", &parsed(&command));
        ("amend", vec![command], outcome.map_err(|e| e.to_string()))
    } else {
        let command = command(random, document.song());
        let author = if random.chance(50) {
            Author::Agent
        } else {
            Author::User
        };
        let outcome = document.apply(author, "edit", &parsed(&command));
        (
            if author == Author::Agent {
                "agent"
            } else {
                "user"
            },
            vec![command],
            outcome.map_err(|e| e.to_string()),
        )
    };
    // Rust can fold only into a step that moved no bar or track.
    let plain = |command: &Value| {
        let tool = command["tool"].as_str().expect("a tool");
        ["write_beat", "set_note", "set_duration"].contains(&tool)
    };
    match &outcome {
        Ok(done) if done.changed => {
            *amendable = matches!(how, "user" | "amend") && commands.iter().all(plain)
        }
        _ => {}
    }
    let commands: Vec<String> = commands.iter().map(Value::to_string).collect();
    format!(
        "{how}\t{}\t{}",
        commands.join("\r"),
        result(document, outcome)
    )
}

pub fn parsed(command: &Value) -> Command {
    serde_json::from_value(command.clone()).unwrap_or_else(|error| panic!("{command}: {error}"))
}

/// The commands that make two tracks with notes in two voices of a new document.
pub fn two_voice_commands(random: &mut Random) -> Vec<Value> {
    let mut commands = vec![json!({"tool": "set_voices_enabled", "enabled": true})];
    for voice in 1..=2 {
        for bar in 1..=3 {
            for quarter in 0..4 {
                let string = 1 + random.below(3) + 3 * (voice - 1);
                let notes = json!([{"string": string, "fret": random.below(3) * 2 + 5}]);
                let notes = if random.chance(15) { json!([]) } else { notes };
                let pos = format!("{quarter}/4");
                commands.push(json!({"tool": "write_beat", "bar": bar, "voice": voice, "pos": pos, "length": "1/4",
                    "notes": notes}));
            }
        }
    }
    commands.push(json!({"tool": "duplicate_track", "track": 1}));
    commands
}

/// Two tracks with notes in two voices, as the first step of a run on a new document.
fn set_up(random: &mut Random, document: &mut Document) -> String {
    let commands = two_voice_commands(random);
    let parsed: Vec<Command> = commands.iter().map(parsed).collect();
    let outcome = document
        .apply_all(Author::Agent, "batch", &parsed)
        .expect("commands that run");
    let commands: Vec<String> = commands.iter().map(Value::to_string).collect();
    format!(
        "batch\t{}\t{}",
        commands.join("\r"),
        outcome_text(&outcome, document.song())
    )
}

/// The document after run `run`, and its steps.
pub fn run_document(run: u64) -> (Document, Vec<String>) {
    let mut random = Random(run + 1);
    let mut document = Document::new(song_of(run));
    let mut amendable = false;
    let mut lines = Vec::new();
    if run % 3 == 2 {
        lines.push(set_up(&mut random, &mut document));
    }
    for _ in 0..STEPS {
        lines.push(step(&mut random, &mut document, &mut amendable));
    }
    (document, lines)
}

/// The steps of run `run`, then "end" with the history and the song after undoing all, and after
/// redoing all.
fn run_lines(run: u64) -> Vec<String> {
    let (mut document, mut lines) = run_document(run);
    let history = hash(&history_lines(&document));
    while document.undo().is_ok() {}
    let undone = hash(&song_lines(document.song()));
    while document.redo().is_ok() {}
    let redone = hash(&song_lines(document.song()));
    lines.push(format!("end\t\t{history} {undone} {redone}"));
    lines
}

/// Calls of each command family that read, for `broken` to change.
pub fn templates() -> Vec<Value> {
    let mut templates: Vec<Value> = [
        json!({"tool": "write_beat", "track": 1, "bar": 3, "voice": 1, "pos": "1/4", "length": "1/8", "dots": 1,
            "tuplet": "3:2/5:4", "notes": [{"string": 1, "fret": 3}, {"string": 2, "fret": "x"}]}),
        json!({"tool": "write_beat", "bar": 1, "pos": "0", "length": "1/4"}),
        json!({"tool": "set_note", "track": 2, "bar": 3, "voice": 4, "pos": "3/8", "string": 2, "fret": "x"}),
        json!({"tool": "delete_note", "bar": 3, "pos": "3/8", "string": 2}),
        json!({"tool": "set_duration", "bar": 3, "pos": "3/8", "length": "1", "tuplet": "1:32"}),
        json!({"tool": "delete_beat", "bar": 3, "pos": "3/8"}),
        json!({"tool": "set_tie", "bar": 3, "pos": "3/8", "string": 2, "tied": true}),
        json!({"tool": "insert_bars", "bar": 1, "count": 2}),
        json!({"tool": "delete_bars", "bar": 1, "count": 2}),
        json!({"tool": "clear_range", "track": 1, "voice": 2, "first_bar": 1, "last_bar": 2}),
        json!({"tool": "set_song_info", "title": "T", "subtitle": "S \"q\"", "artist": "Å"}),
        json!({"tool": "set_tempo", "bar": 2, "bpm": 96}),
        json!({"tool": "set_key", "bar": 2, "key": "F♯ minor"}),
        json!({"tool": "set_time_signature", "bar": 2, "sig": "7/8"}),
        json!({"tool": "set_section", "bar": 2, "name": "Verse"}),
        json!({"tool": "set_track", "track": 1, "name": "Lead", "instrument": "Clean", "tuning": "drop_d", "capo": 2,
            "keep": "pitches", "sound": "distorted", "double_take": true, "volume": 60, "muted": false, "solo": true}),
        json!({"tool": "set_track", "tuning": {"1": "E4", "2": "B3", "3": "G3", "4": "D3", "5": "A2", "6": "D2"}}),
        json!({"tool": "make_tuplet", "bar": 3, "pos": "1/4", "to_pos": "3/4", "tuplet": "5:4"}),
        json!({"tool": "remove_tuplet", "bar": 3, "pos": "1/4"}),
        json!({"tool": "insert_time", "bar": 3, "pos": "1/4", "length": "1/8"}),
        json!({"tool": "delete_time", "bar": 3, "pos": "1/4", "length": "1/2"}),
        json!({"tool": "clear_technique", "bar": 3, "pos": "1/4", "string": 2, "to": {"bar": 4, "pos": "0"}, "type": "legato"}),
        json!({"tool": "clear_mark", "bar": 3, "pos": "1/4", "to": {"bar": 4, "pos": "0"}, "type": "chord_name"}),
        json!({"tool": "set_repeat", "bar": 2, "start": true, "end": true, "count": 3}),
        json!({"tool": "set_ending", "bar": 2, "last_bar": 3, "numbers": [1, 2]}),
        json!({"tool": "set_swing", "bar": 2, "swing": "eighths"}),
        json!({"tool": "set_sign", "bar": 2, "sign": "ds_al_coda"}),
        json!({"tool": "clear_sign", "bar": 2, "at": "end"}),
        json!({"tool": "add_track", "name": "Bass", "instrument": "Fretless", "tuning": "standard", "capo": 1, "at": 2}),
        json!({"tool": "delete_track", "track": 2}),
        json!({"tool": "duplicate_track", "track": 2}),
        json!({"tool": "move_track", "track": 2, "to": 1}),
        json!({"tool": "set_voices_enabled", "enabled": true}),
    ]
    .into();
    for technique in NOTE_TECHNIQUES.iter().chain(&BEAT_TECHNIQUES) {
        let technique: Value = serde_json::from_str(technique).expect("a technique");
        templates.push(json!({"tool": "set_technique", "bar": 3, "pos": "1/4", "string": 2, "to": {"bar": 4, "pos": "0"},
            "technique": technique}));
    }
    for mark in MARKS {
        let mark: Value = serde_json::from_str(mark).expect("a mark");
        templates.push(json!({"tool": "set_mark", "bar": 3, "pos": "1/4", "mark": mark}));
    }
    templates
}

fn hostile(random: &mut Random) -> Value {
    let values = [
        json!(null),
        json!(true),
        json!(-1),
        json!(0),
        json!(7),
        json!(255),
        json!(256),
        json!(4294967296_u64),
        json!(18446744073709551615_u64),
        json!(1.5),
        json!(1e30),
        json!(""),
        json!("x"),
        json!("X"),
        json!("0"),
        json!("-1/8"),
        json!("1/0"),
        json!("1/7"),
        json!("31/32"),
        json!("33:2"),
        json!("1/9223372036854775783"),
        json!("32:1/32:1/32:1"),
        json!("a \"b\"\n\u{7}"),
        json!([]),
        json!([0, 9]),
        json!([4, "0"]),
        json!([4, "0", 1]),
        json!({}),
        json!({"down": null}),
        json!({"down": 1}),
        json!({"a": 1, "b": 2}),
        json!({"bar": 4294967295_u64, "pos": "1/128"}),
        json!("down"),
        json!("open_g"),
    ];
    values[random.below(values.len())].clone()
}

/// Every object in `value`, as a JSON pointer, and every value in one.
fn pointers(value: &Value, at: &str, objects: &mut Vec<String>, values: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            objects.push(at.into());
            for (key, value) in fields {
                let place = format!("{at}/{key}");
                pointers(value, &place, objects, values);
                values.push(place);
            }
        }
        Value::Array(items) => {
            for (index, value) in items.iter().enumerate() {
                let place = format!("{at}/{index}");
                pointers(value, &place, objects, values);
                values.push(place);
            }
        }
        _ => {}
    }
}

/// A template with one or two members taken out, added or given another value.
pub fn broken(random: &mut Random, template: &Value) -> Value {
    let mut call = template.clone();
    for _ in 0..1 + random.below(2) {
        let (mut objects, mut values) = (Vec::new(), Vec::new());
        pointers(&call, "", &mut objects, &mut values);
        if values.is_empty() {
            break;
        }
        let place = values[random.below(values.len())].clone();
        match random.below(5) {
            0 | 1 => {
                let (parent, key) = place.rsplit_once('/').expect("a place in a value");
                if let Some(Value::Object(fields)) = call.pointer_mut(parent) {
                    fields.remove(key);
                }
            }
            2 => {
                let object = objects[random.below(objects.len())].clone();
                if let Some(Value::Object(fields)) = call.pointer_mut(&object) {
                    fields.insert("other".into(), hostile(random));
                }
            }
            _ => *call.pointer_mut(&place).expect("the place") = hostile(random),
        }
    }
    call
}

/// "<json>\t<json again>", or "<json>\t!<refusal>".
fn reading(call: &Value) -> String {
    let result = match serde_json::from_value::<Command>(call.clone()) {
        Ok(command) => text(&command),
        Err(error) => format!("!{error}"),
    };
    format!("{call}\t{result}")
}

pub fn write() -> io::Result<()> {
    let runs: Vec<String> = (0..RUNS).map(|run| run_lines(run).join("\n")).collect();
    let mut random = Random(7);
    let templates = templates();
    let mut readings: Vec<String> = templates.iter().map(reading).collect();
    for template in &templates {
        readings.extend((0..16).map(|_| reading(&broken(&mut random, template))));
    }
    let mut golden = Golden::new("core", "Commands on documents, and their JSON.");
    golden.strings("GOLDEN_TECHNIQUE_LINES", &song_lines(&technique_song()));
    golden.strings("GOLDEN_COMMAND_JSON", &readings);
    golden.strings("GOLDEN_RUNS", &runs);
    golden.save("core/golden/command_golden_tests.blood")
}
