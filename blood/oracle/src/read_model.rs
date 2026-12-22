//! What agents and the window read of a song: views, texts, warnings, readouts, sounds and pedals.

use std::fmt::Display;
use std::path::Path;
use std::{fs, io};

use serde_json::{Value, json};
use tabslinger_core::{
    BarRef, Cursor, Fraction, NoteValue, PedalLine, Song, Touched, TrackSound, bars_text,
    bars_view, cursor_readout, decode_song, long_sample_song, outline, playability_warnings,
    sample_song, technique_song, validate,
};

use crate::commands::run_document;
use crate::random::Random;
use crate::song_text::{hash, json as text};
use crate::writer::Golden;

/// How many of the runs of `commands` end in a song that is read here.
const SONGS: u64 = 120;
/// Texts whose quoted form Rust writes with escapes, and some it leaves as they are.
const QUOTED: [&str; 8] = [
    "Am7♭5 \"x\" \\ é 音",
    "\0\u{1}\t\r\n\u{1b}\u{7f}\u{80}\u{9f}",
    "a\u{a0}b\u{ad}c\u{2003}d\u{200b}e\u{2028}f",
    "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} \u{1f3b8} \u{2764}\u{fe0f}",
    "e\u{301}\u{301} \u{302}",
    "\u{202e}rtl\u{202c} \u{feff}",
    "\u{e000}\u{fffd}\u{ffff}\u{10ffff}",
    "\u{378}\u{e01ef}\u{e01f0}'",
];
const FINGERINGS: usize = 180;

/// Every bar alone, every two neighbours, the whole song, and ranges that are not there.
fn ranges(bars: usize) -> Vec<(u32, Option<u32>)> {
    let bars = u32::try_from(bars).expect("few bars");
    let alone = (1..=bars).map(|bar| (bar, Some(bar)));
    let pairs = (1..bars).map(|bar| (bar, Some(bar + 1)));
    alone
        .chain(pairs)
        .chain([
            (1, None),
            (bars, None),
            (0, None),
            (2, Some(1)),
            (1, Some(bars + 1)),
        ])
        .collect()
}

fn or_refusal<T, E: Display>(result: Result<T, E>, text: impl Fn(&T) -> String) -> String {
    result.map_or_else(|error| format!("!{error}"), |value| text(&value))
}

fn sound(sound: TrackSound) -> &'static str {
    match sound {
        TrackSound::Clean => "clean",
        TrackSound::Distorted => "distorted",
    }
}

fn readout_lines(song: &Song) -> Vec<String> {
    let mut lines = Vec::new();
    for (track, data) in song.tracks.iter().enumerate() {
        for (bar, data) in data.bars.iter().enumerate() {
            for (voice, data) in data.voices.iter().enumerate() {
                let mut places = data.starts();
                places.push(data.length());
                for pos in places {
                    for string in 1..=6 {
                        let cursor = Cursor {
                            track,
                            bar,
                            voice,
                            pos,
                            string,
                        };
                        let r = cursor_readout(song, cursor, NoteValue::plain(8));
                        let key = r.length_key().unwrap_or(0);
                        lines.push(format!(
                            "{}|{}|{}|{}|{}|{key}|{} {} {} {}",
                            r.position_text(),
                            r.counter_text(),
                            r.note_name(),
                            r.note_place(),
                            r.detail_text(),
                            r.on_beat,
                            r.dotted(),
                            r.in_tuplet(),
                            r.tied(),
                        ));
                    }
                }
            }
        }
    }
    lines
}

/// The sounds at each beat, and what the wah and the volume knob do in each bar.
fn control_lines(song: &Song) -> Vec<String> {
    let meters: Vec<Fraction> = song.bars.iter().map(|bar| bar.meter.length()).collect();
    let mut lines = Vec::new();
    let segments = |line: &PedalLine, bar: usize| {
        let segments = line
            .in_bar(bar)
            .map(|s| format!("{} {} {} {}", s.from, s.to, text(&s.start), text(&s.end)));
        segments.collect::<Vec<_>>().join(",")
    };
    for track in &song.tracks {
        let sounds = track.sounds();
        let (wah, volume) = (track.wah_line(&meters), track.volume_line(&meters));
        for (bar, data) in track.bars.iter().enumerate() {
            for pos in data.voices.iter().flat_map(|voice| voice.starts()) {
                let (at, alone) = (sounds.at(bar, pos), track.sound_at(bar, pos));
                assert_eq!(at, alone);
                lines.push(sound(at).into());
            }
            lines.push(format!("{} {}", sounds.marks(bar).len(), sounds.changes()));
            lines.push(segments(&wah, bar));
            lines.push(segments(&volume, bar));
        }
    }
    lines
}

/// "outline text json validate readout controls", a hash each.
fn views(song: &Song) -> String {
    let (mut texts, mut jsons, mut checks) = (Vec::new(), Vec::new(), Vec::new());
    for (first, last) in ranges(song.bars.len()) {
        for track in 1..=u32::try_from(song.tracks.len()).expect("few tracks") {
            let view = bars_view(song, track, first, last);
            texts.push(or_refusal(view.as_ref(), |view| bars_text(view)));
            jsons.push(or_refusal(view, |view| text(&view)));
        }
        checks.push(or_refusal(validate(song, Some(first), last), |view| {
            text(&view)
        }));
    }
    [
        vec![text(&outline(song))],
        texts,
        jsons,
        checks,
        readout_lines(song),
        control_lines(song),
    ]
    .map(|lines| hash(&lines))
    .join(" ")
}

fn fingered_note(random: &mut Random, string: usize, base: usize) -> Value {
    let fret = match random.below(20) {
        0 => json!("x"),
        1 => json!(0),
        4 | 5 => json!(random.below(25)),
        _ => json!((base + random.below(6)).min(24)),
    };
    let mut marks = json!({});
    if random.chance(20) {
        marks["let_ring"] = json!(true);
    }
    if fret != "x" {
        if random.chance(5) {
            let top = 1 + random.below(12);
            marks["bend"] =
                json!([{"time": 0, "quarter_tones": 0}, {"time": 12, "quarter_tones": top}]);
        }
        if random.chance(5) {
            marks["harmonic"] = json!({"kind": random.pick(&["natural", "pinch"])});
        }
        if random.chance(5) {
            marks["legato"] = json!(true);
        }
    }
    if random.chance(5) {
        marks["attack"] = json!(random.pick(&["tap", "slap"]));
    }
    if random.chance(5) && marks["legato"].is_null() {
        marks["slide_out"] = json!(random.pick(&["shift", "down"]));
    }
    if random.chance(4) {
        marks["slide_in"] = json!("below");
    }
    json!({"string": string, "fret": fret, "tied": random.chance(6), "marks": marks})
}

fn fingered_voice(random: &mut Random) -> Value {
    let short = random.chance(50);
    let mut base = 1 + random.below(18);
    let mut beats = Vec::new();
    for _ in 0..1 + random.below(if short { 9 } else { 4 }) {
        if random.chance(60) {
            base = 1 + random.below(18);
        }
        let mut notes = Vec::new();
        let density = [14, 14, 20, 80][random.below(4)];
        for string in 1..=6 {
            if random.chance(density) {
                notes.push(fingered_note(random, string, base));
            }
        }
        if random.chance(20) {
            notes.reverse();
        }
        let length = random.pick(if short {
            &["1/32", "1/64", "1/16"]
        } else {
            &["1/4", "1/8", "1/2"]
        });
        let mut beat = json!({"duration": length, "notes": notes});
        if random.chance(10) {
            beat["tuplet"] = json!("3:2");
        }
        if random.chance(10) {
            beat["marks"] = json!({"barre": {"fret": base, "half": random.chance(40)}});
        }
        beats.push(beat);
    }
    json!({ "beats": beats })
}

/// A file with random fingerings: two or three bars, in one or two voices.
fn fingering(random: &mut Random) -> Value {
    let bars = 2 + random.below(2);
    let tempo = [30, 60, 96, 120, 180, 240, 400][random.below(7)];
    let meter = random.pick(&["4/4", "1/8", "1/4"]);
    let master = json!({"meter": meter, "key": {"fifths": 0, "mode": "major"}, "tempo_bpm": tempo});
    let content: Vec<Value> = (0..bars)
        .map(|_| {
            let mut voices = vec![fingered_voice(random)];
            if random.chance(20) {
                voices.push(fingered_voice(random));
            }
            json!({ "voices": voices })
        })
        .collect();
    let capo = if random.chance(30) {
        random.below(8)
    } else {
        0
    };
    json!({
        "format_version": 1, "title": "", "voices_enabled": true, "bars": vec![master; bars],
        "tracks": [{"name": "", "tuning": "standard", "capo": capo, "bars": content}],
    })
}

/// "<file>\t<warnings>\t<warnings of the second bar>".
fn fingering_line(random: &mut Random) -> String {
    let file = fingering(random).to_string();
    let song = decode_song(&file).unwrap_or_else(|error| panic!("{file}: {error}"));
    let second = Touched::Bars(vec![BarRef { track: 0, bar: 1 }]);
    let all = text(&playability_warnings(&song, &Touched::AllBars));
    format!(
        "{file}\t{all}\t{}",
        text(&playability_warnings(&song, &second))
    )
}

/// Where the characters that `{:?}` writes as `\u{..}` begin and end, in turn.
fn escaped_chars() -> Vec<u32> {
    let is_escaped = |code: &u32| {
        let escaped = |c| format!("{:?}", format!("a{c}")).contains("\\u{");
        char::from_u32(*code).is_some_and(escaped)
    };
    let mut bounds = Vec::new();
    let mut inside = false;
    for code in (0..=u32::from(char::MAX)).chain([u32::from(char::MAX) + 1]) {
        if is_escaped(&code) != inside {
            bounds.push(code);
            inside = !inside;
        }
    }
    bounds
}

fn write_escaped_chars() -> io::Result<()> {
    let bounds = escaped_chars();
    let lines: Vec<String> = bounds
        .chunks(16)
        .map(|line| {
            let numbers: Vec<String> = line.iter().map(u32::to_string).collect();
            format!("    {},\n", numbers.join(", "))
        })
        .collect();
    let source = format!(
        "/// The characters that quoted text in messages and marks escapes. Written by `blood/oracle`.\n\
         namespace core\n\n\
         /// Every first one of a run that is escaped, and the first after it, in turn.\n\
         const ESCAPED_CHARS: [u32; {}] = [\n{}]\n",
        bounds.len(),
        lines.concat()
    );
    let directory = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::write(directory.join("../core/escaped_chars.blood"), source)
}

pub fn write() -> io::Result<()> {
    write_escaped_chars()?;
    let mut golden = Golden::new("core", "What is read of songs.");
    let quoted = QUOTED.map(|text| format!("{text:?}"));
    golden.strings("GOLDEN_UNQUOTED", &QUOTED.map(String::from));
    golden.strings("GOLDEN_QUOTED", &quoted);
    for (name, song) in [("SAMPLE", sample_song()), ("TECHNIQUE", technique_song())] {
        let view = bars_view(&song, 1, 1, None).expect("the whole song");
        let whole = [
            bars_text(&view),
            text(&view),
            text(&outline(&song)),
            text(&validate(&song, None, None).expect("the whole song")),
        ];
        golden.strings(&format!("GOLDEN_{name}_READ"), &whole);
    }
    let fixed = [sample_song(), technique_song(), long_sample_song(40)];
    golden.strings("GOLDEN_FIXED_VIEWS", &fixed.each_ref().map(views));
    let runs: Vec<String> = (0..SONGS)
        .map(|run| views(run_document(run).0.song()))
        .collect();
    golden.strings("GOLDEN_RUN_VIEWS", &runs);
    let mut random = Random(11);
    let fingerings: Vec<String> = (0..FINGERINGS)
        .map(|_| fingering_line(&mut random))
        .collect();
    golden.strings("GOLDEN_FINGERINGS", &fingerings);
    golden.save("core/golden/read_model_golden_tests.blood")
}
