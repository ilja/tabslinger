//! Seeded random songs, as the JSON of a song file: every mark, several voices, tuplets, odd
//! meters, keys, repeats, sections, signs and ties.

use serde_json::{Map, Value, json};

/// SplitMix64: small, seeded and the same everywhere.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 up to but not including `end`.
    fn below(&mut self, end: u64) -> u64 {
        self.next() % end
    }

    fn percent(&mut self, share: u64) -> bool {
        self.below(100) < share
    }

    fn pick<T: Clone>(&mut self, values: &[T]) -> T {
        values[usize::try_from(self.below(values.len() as u64)).expect("a small index")].clone()
    }
}

/// How full of marks a song is, in percent for each mark.
#[derive(Clone, Copy)]
struct Style {
    marks: u64,
    voices: u64,
    /// Lengths and meters no player writes.
    strange: bool,
}

/// The song of `seed`: its style and its size follow from the seed too.
pub fn random_song(seed: u64) -> Value {
    let mut rng = Rng::new(seed);
    let style = Style {
        marks: [0, 4, 8, 16][usize::try_from(seed % 4).expect("small")],
        voices: 1 + seed / 4 % 4,
        strange: seed % 7 == 6,
    };
    let bars = 1 + rng.below(9);
    let tracks = 1 + rng.below(2);
    let mut song = json!({
        "format_version": 1,
        "title": format!("Song {seed}"),
        "voices_enabled": rng.percent(70),
        "bars": (0..bars).map(|_| master_bar(&mut rng, style)).collect::<Vec<_>>(),
        "tracks": (0..tracks).map(|_| track(&mut rng, style, bars)).collect::<Vec<_>>(),
    });
    // Runs of bars with one key and meter are longer than chance makes them.
    let bars = song["bars"].as_array_mut().expect("a list");
    for index in 1..bars.len() {
        if rng.percent(70) {
            let before = bars[index - 1].clone();
            for field in ["key", "meter"] {
                bars[index][field] = before[field].clone();
            }
        }
    }
    song
}

fn master_bar(rng: &mut Rng, style: Style) -> Value {
    let meters: &[&str] = if style.strange {
        &["1/64", "64/1", "13/16", "11/2", "6/8", "3/64"]
    } else {
        &["4/4", "4/4", "3/4", "2/2", "6/8", "12/8", "7/8", "5/4"]
    };
    let mut bar = Map::new();
    bar.insert("meter".into(), json!(rng.pick(meters)));
    bar.insert(
        "key".into(),
        json!({"fifths": rng.below(15) as i64 - 7, "mode": rng.pick(&["major", "minor"])}),
    );
    bar.insert("tempo_bpm".into(), json!(90 + rng.below(2) * 30));
    let extras: [(&str, u64, Value); 7] = [
        (
            "section",
            20,
            rng.pick(&[
                json!("Verse"),
                json!(""),
                json!("A name much longer than \u{fe} \"the line\" has room for"),
                json!("Mm\u{2014}il|! \\ \u{97f3}"),
            ]),
        ),
        ("repeat_start", 15, json!(true)),
        ("repeat_end", 15, rng.pick(&[json!(2), json!(5), json!(16)])),
        (
            "ending",
            25,
            rng.pick(&[
                json!([1]),
                json!([1, 2, 3]),
                json!([1, 3, 4, 8]),
                json!([2, 3]),
            ]),
        ),
        (
            "swing",
            25,
            rng.pick(&[json!("eighths"), json!("sixteenths")]),
        ),
        ("start_sign", 12, rng.pick(&[json!("segno"), json!("coda")])),
        (
            "end_sign",
            12,
            rng.pick(&[
                json!("to_coda"),
                json!("fine"),
                json!("dc_al_fine"),
                json!("ds_al_coda"),
            ]),
        ),
    ];
    for (name, share, value) in extras {
        if rng.percent(share) {
            bar.insert(name.into(), value);
        }
    }
    Value::Object(bar)
}

fn track(rng: &mut Rng, style: Style, bars: u64) -> Value {
    let mut before: Vec<Option<Vec<(u64, Value)>>> = vec![None; 4];
    let bars: Vec<Value> = (0..bars)
        .map(|_| {
            let voices: Vec<Value> = (0..style.voices)
                .map(|voice| {
                    let last = &mut before[usize::try_from(voice).expect("small")];
                    json!({"beats": voice_beats(rng, style, last)})
                })
                .collect();
            json!({"voices": if rng.percent(3) { Vec::new() } else { voices }})
        })
        .collect();
    json!({
        "name": "Guitar", "tuning": rng.pick(&["standard", "drop_d", "open_c"]),
        "capo": rng.pick(&[0, 0, 0, 2, 12]), "bars": bars,
    })
}

/// The beats of one bar's voice. `last` holds the notes of the beat before, for ties.
fn voice_beats(rng: &mut Rng, style: Style, last: &mut Option<Vec<(u64, Value)>>) -> Vec<Value> {
    let count = if rng.percent(10) { 0 } else { rng.below(10) };
    let usual = rng.pick(&["1/8", "1/16", "1/4", "1/8", "1/2"]);
    let tuplet = rng
        .percent(25)
        .then(|| rng.pick(&["3:2", "3:2", "5:4", "5:3", "7:4", "3:2/3:2", "10:8", "13:8"]));
    let mut beats = Vec::new();
    for _ in 0..count {
        let lengths: &[&str] = if style.strange {
            &["32/1", "1/899", "5/7", "1/128", "1/1", "3/16", "7/12"]
        } else {
            &[
                "1/1", "1/2", "1/4", "1/8", "1/16", "1/32", "1/64", "1/128", "1/12",
            ]
        };
        let length = if rng.percent(60) {
            usual
        } else {
            rng.pick(lengths)
        };
        let mut beat = Map::new();
        beat.insert("duration".into(), json!(length));
        if is_note_value(length) {
            if rng.percent(12) {
                beat.insert("dots".into(), json!(1 + rng.below(3)));
            }
            if let Some(tuplet) = tuplet.filter(|_| rng.percent(85)) {
                beat.insert("tuplet".into(), json!(tuplet));
            }
        }
        let notes = notes(rng, style, last.as_deref());
        *last = Some(
            notes
                .iter()
                .map(|note| {
                    (
                        note["string"].as_u64().expect("a string"),
                        note["fret"].clone(),
                    )
                })
                .collect(),
        );
        if !notes.is_empty() {
            beat.insert("notes".into(), json!(notes));
        }
        let marks = beat_marks(rng, style);
        if !marks.is_empty() {
            beat.insert("marks".into(), Value::Object(marks));
        }
        beats.push(Value::Object(beat));
    }
    if count == 0 {
        *last = None;
    }
    beats
}

fn is_note_value(length: &str) -> bool {
    let denominator = length
        .strip_prefix("1/")
        .and_then(|text| text.parse::<u32>().ok());
    denominator.is_some_and(|value| value.is_power_of_two() && value <= 128)
}

fn notes(rng: &mut Rng, style: Style, before: Option<&[(u64, Value)]>) -> Vec<Value> {
    if rng.percent(12) {
        return Vec::new();
    }
    // The notes of the beat before, tied.
    if let Some(before) = before.filter(|before| !before.is_empty())
        && rng.percent(15)
    {
        return before
            .iter()
            .filter(|(_, fret)| fret.is_number())
            .map(|(string, fret)| json!({"string": string, "fret": fret, "tied": true}))
            .collect();
    }
    let count = rng.pick(&[1, 1, 1, 2, 3, 4, 6]);
    let mut strings: Vec<u64> = (1..=6).collect();
    let low = rng.below(12);
    (0..count)
        .map(|_| {
            let place = usize::try_from(rng.below(strings.len() as u64)).expect("small");
            let string = strings.remove(place);
            let muted = rng.percent(6);
            let fret = if muted {
                json!("x")
            } else if rng.percent(20) {
                json!(rng.below(25))
            } else {
                json!(low + rng.below(4))
            };
            let mut note = json!({"string": string, "fret": fret});
            let marks = note_marks(rng, style, muted, string);
            if !marks.is_empty() {
                note["marks"] = Value::Object(marks);
            }
            note
        })
        .collect()
}

/// Adds each value with the chance of `style`.
fn add(rng: &mut Rng, style: Style, into: &mut Map<String, Value>, name: &str, values: &[Value]) {
    if rng.percent(style.marks) {
        into.insert(name.into(), rng.pick(values));
    }
}

fn curve(points: &[(i64, i64)]) -> Value {
    points
        .iter()
        .map(|(time, tones)| json!({"time": time, "quarter_tones": tones}))
        .collect()
}

fn note_marks(rng: &mut Rng, style: Style, muted: bool, string: u64) -> Map<String, Value> {
    let mut marks = Map::new();
    let m = &mut marks;
    let slides = [json!("shift"), json!("legato"), json!("down"), json!("up")];
    add(rng, style, m, "slide_out", &slides);
    add(rng, style, m, "slide_in", &[json!("below"), json!("above")]);
    for flag in ["palm_mute", "let_ring", "ghost", "staccato"] {
        add(rng, style, m, flag, &[json!(true)]);
    }
    add(rng, style, m, "accent", &[json!("normal"), json!("heavy")]);
    add(
        rng,
        style,
        m,
        "attack",
        &[json!("tap"), json!("slap"), json!("pop")],
    );
    let left = ["thumb", "index", "middle", "ring", "little"].map(Value::from);
    add(rng, style, m, "left_finger", &left);
    let right = ["p", "i", "m", "a", "c"].map(Value::from);
    add(rng, style, m, "right_finger", &right);
    if muted {
        if string >= 4 && rng.percent(50) {
            m.insert("pick_scrape".into(), json!(rng.pick(&["down", "up"])));
        }
        return marks;
    }
    if !matches!(
        m.get("slide_out").and_then(Value::as_str),
        Some("shift" | "legato")
    ) {
        add(rng, style, m, "legato", &[json!(true)]);
    }
    add(rng, style, m, "vibrato", &[json!("slight"), json!("wide")]);
    add(
        rng,
        style,
        m,
        "trill",
        &[json!({"fret": 7}), json!({"fret": 24, "speed": "1/64"})],
    );
    let harmonics = [
        json!({"kind": "natural"}),
        json!({"kind": "artificial"}),
        json!({"kind": "artificial", "touch": 24}),
        json!({"kind": "pinch"}),
        json!({"kind": "tapped", "fret": 17}),
        json!({"kind": "semi"}),
        json!({"kind": "feedback"}),
    ];
    add(rng, style, m, "harmonic", &harmonics);
    let bends = [
        curve(&[(0, 0), (6, 4), (12, 4)]),
        curve(&[(0, 0), (4, 4), (8, 4), (12, 0)]),
        curve(&[(0, 4), (4, 4), (8, 0), (12, 0)]),
        curve(&[(0, 0), (6, 1), (6, 4), (9, 3), (12, 12)]),
        curve(&[(0, 2), (12, 2)]),
        curve(&[(0, 0), (12, 0)]),
    ];
    add(rng, style, m, "bend", &bends);
    marks
}

fn grace_notes(rng: &mut Rng) -> Value {
    (0..1 + rng.below(3))
        .map(|_| {
            let mut note = json!({
                "string": 1 + rng.below(6), "length": rng.pick(&["1/16", "1/32", "1/64"]),
                "fret": if rng.percent(10) { json!("x") } else { json!(rng.below(25)) },
            });
            if rng.percent(60) {
                note["transition"] = json!(rng.pick(&["legato", "slide", "bend"]));
            }
            note
        })
        .collect()
}

fn beat_marks(rng: &mut Rng, style: Style) -> Map<String, Value> {
    let mut marks = Map::new();
    let m = &mut marks;
    let strokes = [json!("down"), json!("up")];
    if rng.percent(style.marks) {
        m.insert("grace".into(), grace_notes(rng));
    }
    add(rng, style, m, "grace_on_beat", &[json!(true)]);
    let whammy = [
        curve(&[(0, 0), (6, -4), (12, 0)]),
        curve(&[(0, -8), (4, -8), (8, 0), (12, 0)]),
        curve(&[(0, 0), (3, 12), (9, -24), (12, -24)]),
        curve(&[(0, 0), (12, 0)]),
    ];
    add(rng, style, m, "whammy", &whammy);
    add(
        rng,
        style,
        m,
        "tremolo",
        &[json!("1/8"), json!("1/16"), json!("1/32")],
    );
    add(rng, style, m, "strum", &strokes);
    add(
        rng,
        style,
        m,
        "rasgueado",
        &[json!("ii"), json!("mii_triplet"), json!("peami")],
    );
    add(rng, style, m, "pick_stroke", &strokes);
    let rakes = [
        json!({"direction": "down"}),
        json!({"direction": "up", "strings": 5}),
        json!({"direction": "down", "strings": 1}),
    ];
    add(rng, style, m, "rake", &rakes);
    add(
        rng,
        style,
        m,
        "arpeggio",
        &[json!({"direction": "down"}), json!({"direction": "up"})],
    );
    let dynamics = ["ppp", "pp", "p", "mp", "mf", "f", "ff", "fff"].map(Value::from);
    add(rng, style, m, "dynamic", &dynamics);
    add(rng, style, m, "fermata", &[json!(true)]);
    add(
        rng,
        style,
        m,
        "chord_name",
        &[json!("F\u{266f}m7\u{266d}5"), json!("C")],
    );
    let words = [
        json!("rit."),
        json!("let the \"strings\" ring out here, for a long while, until it ends"),
    ];
    add(rng, style, m, "text", &words);
    add(
        rng,
        style,
        m,
        "wah",
        &[json!("open"), json!("closed"), json!("off")],
    );
    add(
        rng,
        style,
        m,
        "sound",
        &[json!("clean"), json!("distorted")],
    );
    // Marks that run over beats are common, so that neighbours share them.
    let runs = if style.marks > 0 { 35 } else { 0 };
    for (name, values) in [
        ("hairpin", vec![json!("crescendo"), json!("diminuendo")]),
        (
            "barre",
            vec![json!({"fret": 7}), json!({"fret": 24, "half": true})],
        ),
        (
            "octave",
            vec![json!("8va"), json!("8vb"), json!("15ma"), json!("15mb")],
        ),
        ("swell", vec![json!("in"), json!("out"), json!("both")]),
        ("swell_joined", vec![json!(true)]),
    ] {
        if rng.percent(runs) {
            let wanted = if rng.percent(75) {
                &values[..1]
            } else {
                &values[..]
            };
            m.insert(name.into(), rng.pick(wanted));
        }
    }
    marks
}
