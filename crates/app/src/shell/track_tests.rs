//! Tracks and the Track menu, driven headlessly.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value, json};
use tabslinger_core::{long_sample_song, sample_song, tuning_preset};
use tabslinger_ui::DrawItem;

use crate::app_spec;
use crate::app_state::AppState;
use crate::shell::action;

const FRAME: f64 = 1.0 / 60.0;

fn runtime() -> Runtime<AppState> {
    runtime_of(AppState::blank())
}

fn runtime_of(state: AppState) -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::blank,
        ..app_spec()
    };
    let mut rt = App::new(spec)
        .init(move || state)
        .headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..30 {
        rt.frame(FRAME);
    }
}

/// Run a menu action, as picking it in the menu bar does.
fn pick(rt: &mut Runtime<AppState>, id: &'static str) {
    rt.update(move |state, tx| state.run_action(&action(id).run, tx));
    settle(rt);
}

fn key(rt: &mut Runtime<AppState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn names(rt: &Runtime<AppState>) -> Vec<String> {
    let song = rt.state.open.document().song();
    song.tracks.iter().map(|track| track.name.clone()).collect()
}

fn current(rt: &Runtime<AppState>) -> usize {
    rt.state.open.session().cursor().track
}

#[test]
fn an_added_track_is_current_and_the_chords_walk_the_tracks() {
    let mut rt = runtime();
    pick(&mut rt, "add-track");
    assert_eq!(names(&rt).len(), 2);
    assert_eq!(current(&rt), 1);
    let up = Mods::CMD.union(Mods::SHIFT);
    key(&mut rt, Key::Up, up);
    assert_eq!(current(&rt), 0);
    key(&mut rt, Key::Down, up);
    assert_eq!(current(&rt), 1);
}

#[test]
fn moving_and_deleting_the_current_track_keeps_a_current_track_and_undo_restores_it() {
    let mut rt = runtime();
    pick(&mut rt, "add-track");
    let added = names(&rt);
    pick(&mut rt, "track-up");
    assert_eq!(names(&rt), [added[1].clone(), added[0].clone()]);
    assert_eq!(current(&rt), 0, "the cursor stays on the moved track");

    pick(&mut rt, "delete-track");
    assert_eq!(names(&rt), [added[0].clone()]);
    assert_eq!(current(&rt), 0);
    pick(&mut rt, "delete-track");
    assert_eq!(names(&rt).len(), 1, "the last track stays");

    key(&mut rt, Key::Command('z'), Mods::CMD);
    assert_eq!(names(&rt), [added[1].clone(), added[0].clone()]);
}

#[test]
fn track_settings_edit_the_current_track() {
    let mut rt = runtime();
    pick(&mut rt, "add-track");
    pick(&mut rt, "track-settings");
    for character in ["B", "a", "s", "s"] {
        key(&mut rt, Key::Text(character.into()), Mods::NONE);
    }
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(names(&rt)[1], "Bass");
    assert_eq!(
        names(&rt)[0],
        rt.state.open.document().song().tracks[0].name
    );
    assert!(!rt.state.has_dialog());
}

#[test]
fn enabling_voices_from_the_menu_toggles_the_song() {
    let mut rt = runtime();
    pick(&mut rt, "enable-voices");
    assert!(rt.state.open.document().song().voices_enabled);
    assert!(rt.state.menu_state().place.voices_enabled);
    pick(&mut rt, "enable-voices");
    assert!(!rt.state.open.document().song().voices_enabled);
}

fn agent_write(rt: &mut Runtime<AppState>, track: u32) {
    let arguments: Value = json!({
        "document": "d1",
        "expected_revision": rt.state.open.document().revision(),
        "track": track,
        "bar": 1,
        "pos": "0",
        "length": "1/4",
        "notes": [{"string": 1, "fret": 3}]
    });
    let request = tabslinger_mcp::Request {
        v: tabslinger_mcp::WIRE_VERSION,
        tool: "write_beat".into(),
        arguments: arguments.as_object().expect("an object").clone(),
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
}

#[test]
fn an_agent_edit_flashes_the_bar_only_when_it_is_in_the_current_track() {
    let mut rt = runtime();
    pick(&mut rt, "add-track");
    agent_write(&mut rt, 1);
    assert!(rt.state.score.flash.is_empty());
    agent_write(&mut rt, 2);
    assert_eq!(rt.state.score.flash, vec![0]);
}

#[test]
fn the_voice_switch_shows_only_with_voices_on_and_switches_by_click_and_chord() {
    let mut rt = runtime();
    assert!(rt.find("voice-switch").is_none());
    let chord = Mods::CTRL.union(Mods::ALT);
    pick(&mut rt, "enable-voices");

    rt.click("voice-2");
    settle(&mut rt);
    assert_eq!(rt.state.open.session().cursor().voice, 1);
    assert!(!rt.has_focus(), "the editor keys stay with the score");
    key(&mut rt, Key::Text("3".into()), chord);
    assert_eq!(rt.state.open.session().cursor().voice, 2);
    key(&mut rt, Key::Text("5".into()), Mods::NONE);
    assert!(rt.state.readout().position_text().ends_with("voice 3"));
    let note = |rt: &Runtime<AppState>, voice: usize| {
        let element = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(&format!("voice-{voice}")))
            .expect("the button");
        element.help.unwrap_or_default()
    };
    assert!(note(&rt, 3).contains("has notes"), "{}", note(&rt, 3));
    assert!(note(&rt, 2).contains("empty"), "{}", note(&rt, 2));

    pick(&mut rt, "enable-voices");
    assert!(
        rt.find("status-error").is_some(),
        "notes in voice 3 keep voices on"
    );
    key(&mut rt, Key::Delete, Mods::NONE);
    pick(&mut rt, "enable-voices");
    assert!(rt.find("voice-switch").is_none());
    assert_eq!(rt.state.open.session().cursor().voice, 0);
}

#[test]
fn a_rename_follows_its_track_when_an_agent_moves_it() {
    let mut rt = runtime();
    pick(&mut rt, "add-track");
    let added = names(&rt)[1].clone();
    rt.update(|state, tx| state.rename_track(0, tx));
    settle(&mut rt);
    for character in ["L", "e", "a", "d"] {
        key(&mut rt, Key::Text(character.into()), Mods::NONE);
    }
    let arguments = json!({
        "document": "d1",
        "expected_revision": rt.state.open.document().revision(),
        "track": 1,
        "to": 2
    });
    let request = tabslinger_mcp::Request {
        v: tabslinger_mcp::WIRE_VERSION,
        tool: "move_track".into(),
        arguments: arguments.as_object().expect("an object").clone(),
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
    rt.invalidate();
    settle(&mut rt);
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(names(&rt), [added, "Lead".to_string()]);
}

/// The bars of the score's viewport, after the last layout.
fn shows_bar(rt: &Runtime<AppState>, bar: usize) -> bool {
    rt.state.visible_bars().contains(&bar)
}

#[test]
fn switching_tracks_shows_that_track_with_the_bar_in_view() {
    let mut song = long_sample_song(200);
    let mut bass = song.tracks[0].clone();
    bass.name = "Bass".into();
    bass.tuning = tuning_preset("drop_d").expect("a preset");
    // The second track has wider bars, so its systems stand elsewhere.
    for bar in &mut bass.bars[..100] {
        let beats = &mut bar.voices[0].beats;
        let twice: Vec<_> = beats.iter().chain(beats.iter()).cloned().collect();
        *beats = twice;
    }
    song.tracks.push(bass);
    let mut rt = runtime_of(AppState::with_song(song));
    rt.update(|state, tx| state.go_to_bar(150, tx));
    settle(&mut rt);
    assert!(shows_bar(&rt, 150));

    let up_down = Mods::CMD.union(Mods::SHIFT);
    for (chord, track) in [(Key::Down, 1), (Key::Up, 0)] {
        key(&mut rt, chord, up_down);
        assert_eq!(current(&rt), track);
        assert_eq!(rt.state.score.track(), track);
        assert_eq!(rt.state.open.session().cursor().bar, 150);
        assert!(shows_bar(&rt, 150), "{:?}", rt.state.visible_bars());
        let cursor = rt.state.open.session().cursor_address();
        let geometry = rt.state.score.layout.locate_cursor(cursor);
        assert!(geometry.is_some(), "the cursor shows on track {track}");
    }
}

#[test]
fn a_click_on_a_dimmed_note_switches_to_its_voice() {
    let mut rt = runtime_of(AppState::with_song(sample_song()));
    pick(&mut rt, "enable-voices");
    let arguments = json!({
        "document": "d1",
        "expected_revision": rt.state.open.document().revision(),
        "bar": 1,
        "voice": 2,
        "pos": "0",
        "length": "1/2",
        "notes": [{"string": 6, "fret": 7}]
    });
    let request = tabslinger_mcp::Request {
        v: tabslinger_mcp::WIRE_VERSION,
        tool: "write_beat".into(),
        arguments: arguments.as_object().expect("an object").clone(),
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
    rt.invalidate();
    settle(&mut rt);

    let layout = &rt.state.score.layout;
    let system = &layout.systems[0];
    let number = system
        .items
        .iter()
        .find_map(|item| match item {
            DrawItem::Text {
                at,
                address: Some(address),
                ..
            } if address.voice == 1 => Some(*at),
            _ => None,
        })
        .expect("the number of voice 2");
    let row = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("system-0"))
        .expect("row is mounted")
        .rect;
    let p = f64::from(row[3]) / system.height;
    let (x, y) = (
        row[0] + (number.x * p) as f32,
        row[1] + ((number.y - 0.55) * p) as f32,
    );
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(&mut rt);
    let cursor = rt.state.open.session().cursor();
    assert_eq!((cursor.voice, cursor.bar, cursor.string), (1, 0, 6));
}
