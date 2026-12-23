//! Runs of keys, presses on the score and calls of agents on the whole state of the window, as the
//! window gets them, with what the status bar says after each and the song at the end.

use std::fmt::Write;
use std::io;

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};
use tabslinger::{AppState, app_spec};
use tabslinger_core::{
    EditorKey, Song, encode_song, long_sample_song, new_document_song, sample_song, technique_song,
    technique_status,
};
use tabslinger_mcp::Request;
use tabslinger_ui::{ScoreGesture, SystemHit};

use crate::random::Random;
use crate::song_text::hash;
use crate::writer::Golden;

const RUNS: u64 = 60;
const STEPS: usize = 40;

/// What a run starts from, as the test picks it.
fn song_of(run: u64) -> Song {
    match run % 4 {
        0 => new_document_song(),
        1 => sample_song(),
        2 => technique_song(),
        _ => long_sample_song(12),
    }
}

/// A key as the script writes it: its modifiers, a dash, and its name or character.
struct ScriptKey {
    text: String,
    event: KeyEvent,
}

fn key(random: &mut Random) -> ScriptKey {
    let named = |mods: &str, name: &str, key: Key| ScriptKey {
        text: format!("{mods}-{name}"),
        event: KeyEvent {
            key,
            mods: mods_of(mods),
        },
    };
    let typed = |mods: &str, sign: char| ScriptKey {
        text: format!("{mods}-{sign}"),
        event: KeyEvent {
            key: if mods.contains('c') {
                Key::Command(sign)
            } else {
                Key::Text(sign.to_string())
            },
            mods: mods_of(mods),
        },
    };
    let sign = |random: &mut Random, signs: &str| {
        let signs: Vec<char> = signs.chars().collect();
        signs[random.below(signs.len())]
    };
    match random.below(100) {
        0..=21 => typed("", sign(random, "0112235779")),
        22..=43 => {
            let (name, key) = arrow(random);
            named("", name, key)
        }
        44..=49 => {
            let (name, key) = arrow(random);
            named("s", name, key)
        }
        50..=61 => typed("", sign(random, "trkuahilmopvx[].'<>qQ")),
        62..=69 => typed("s", sign(random, "TRKIASDGHQJ>")),
        // Those that open a lens where the note takes it, and say why where it does not.
        70..=73 => typed("", sign(random, "fbcdegnsw/")),
        74..=75 => typed("s", sign(random, "UPVWXBOF")),
        76..=81 => typed("t", sign(random, "123456789")),
        82..=83 => typed("to", sign(random, "12345")),
        84..=89 => typed(if random.chance(60) { "c" } else { "cs" }, 'z'),
        90 => typed("c", 'a'),
        91 => named("", "esc", Key::Escape),
        92..=93 => named("", "del", Key::Backspace),
        94 => named("s", "space", Key::Text(" ".into())),
        95 => named("", "enter", Key::Enter),
        96 => named(
            if random.chance(50) { "c" } else { "cs" },
            "enter",
            Key::Enter,
        ),
        97 => named(
            if random.chance(50) { "c" } else { "cs" },
            "del",
            Key::Backspace,
        ),
        98 => typed("o", 'a'),
        _ => named("cs", "up", Key::Up),
    }
}

fn arrow(random: &mut Random) -> (&'static str, Key) {
    match random.below(8) {
        0 | 1 => ("left", Key::Left),
        2..=5 => ("right", Key::Right),
        6 => ("up", Key::Up),
        _ => ("down", Key::Down),
    }
}

fn mods_of(letters: &str) -> Mods {
    Mods {
        cmd: letters.contains('c'),
        shift: letters.contains('s'),
        alt: letters.contains('o'),
        ctrl: letters.contains('t'),
        ..Mods::NONE
    }
}

/// The key opens a lens, which the scripts leave out: its views are tested by themselves.
fn opens_lens(state: &AppState, event: &KeyEvent) -> bool {
    let Some(key @ EditorKey::Lens(_)) = tabslinger_ui::editor_key(event) else {
        return false;
    };
    let session = state.open.session();
    let status = technique_status(key, &session.targets());
    // With string keys a letter after a fret number moves the note.
    status.blocked.is_none() || session.string_keys()
}

/// A beat of the cursor's voice, or the end of its bar.
fn place(random: &mut Random, state: &AppState) -> (usize, usize) {
    let session = state.open.session();
    let cursor = session.cursor();
    let bars = &session.document().song().tracks[cursor.track].bars;
    let bar = random.below(bars.len());
    let beats = bars[bar]
        .voices
        .get(cursor.voice)
        .map_or(0, |voice| voice.beats.len());
    (bar, random.below(beats + 1))
}

fn hit((bar, beat): (usize, usize), voice: usize, string: Option<u8>) -> SystemHit {
    SystemHit {
        bar,
        voice,
        beat,
        string,
    }
}

/// Does one step and names it.
fn step(random: &mut Random, window: &mut Runtime<AppState>) -> String {
    let voice = window.state.open.session().cursor().voice;
    match random.below(100) {
        0..=79 => loop {
            let key = key(random);
            if opens_lens(&window.state, &key.event) {
                continue;
            }
            window.key(key.event);
            break format!("key {}", key.text);
        },
        80..=86 => {
            let at = place(random, &window.state);
            let string = u8::try_from(random.below(6)).expect("a string") + 1;
            window
                .state
                .point(ScoreGesture::Click(hit(at, voice, Some(string))));
            format!("click {} {} {string}", at.0, at.1)
        }
        87..=89 => {
            let at = place(random, &window.state);
            window
                .state
                .point(ScoreGesture::Extend(hit(at, voice, None)));
            format!("extend {} {}", at.0, at.1)
        }
        90..=93 => {
            let (from, to) = (place(random, &window.state), place(random, &window.state));
            window.state.point(ScoreGesture::Drag {
                anchor: hit(from, voice, None),
                focus: hit(to, voice, None),
            });
            format!("drag {} {} {} {}", from.0, from.1, to.0, to.1)
        }
        94..=97 => {
            let bar = random.below(window.state.open.document().song().bars.len()) + 1;
            let fret = random.below(20);
            let arguments = serde_json::json!({
                "document": "d1",
                "expected_revision": window.state.open.document().revision(),
                "bar": bar, "pos": "0", "length": "1/4",
                "notes": [{"string": 1, "fret": fret}],
            });
            let request = Request {
                v: tabslinger_mcp::WIRE_VERSION,
                tool: "write_beat".into(),
                arguments: arguments.as_object().expect("an object").clone(),
            };
            let _ = window.state.agent_call(request, 0.0);
            format!("agent {bar} {fret}")
        }
        _ => {
            let on = random.chance(70);
            window.state.change_settings(|settings| {
                settings.string_keys = on;
                settings.sound_typing = false;
            });
            format!("strings {on}")
        }
    }
}

/// What the status bar says, how many beats are selected, the bars that flash and the revision.
fn state_text(state: &AppState) -> String {
    let session = state.open.session();
    let flash: Vec<String> = state.score.flash.iter().map(usize::to_string).collect();
    let error = state.status_error.as_ref().map(|error| &*error.message);
    format!(
        "{}\t{}\t{}\t{}\t{}",
        state.readout().position_text(),
        error.unwrap_or("-"),
        session.selected_beats().count(),
        flash.join(" "),
        state.open.document().revision()
    )
}

/// One line for each step, then the hash of the saved song.
fn run(run: u64) -> Vec<String> {
    let spec = AppSpec {
        init: AppState::blank,
        ..app_spec()
    };
    let mut window = App::new(spec)
        .init(move || AppState::with_song(song_of(run)))
        .headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    window.frame(0.0);
    let mut random = Random(9000 + run);
    let mut lines = Vec::new();
    for _ in 0..STEPS {
        let what = step(&mut random, &mut window);
        window.frame(0.0);
        lines.push(format!("{what}\t{}", state_text(&window.state)));
    }
    let saved = encode_song(window.state.open.document().song());
    let mut last = String::from("saved\t");
    write!(last, "{}", hash(&[saved])).expect("a string");
    lines.push(last);
    lines
}

pub fn write() -> io::Result<()> {
    let mut golden = Golden::new("app", "Runs of keys on the whole window.");
    let runs: Vec<String> = (0..RUNS).map(|number| run(number).join("\n")).collect();
    golden.strings("GOLDEN_KEY_RUNS", &runs);
    golden.save("app/golden/key_runs_golden_tests.blood")
}
