//! Export through the dialog and through the agent's tools.

use std::path::Path;
use std::time::Duration;

use rune::{App, AppSpec, Env, QuitReason, Runtime};
use serde_json::{Value, json};
use tabslinger_core::{long_sample_song, sample_song};
use tabslinger_mcp::{Request, Response, WIRE_VERSION};
use tabslinger_sound::PlayState;

use super::{Choice, Outcome, with_wav_extension};
use crate::agent_link::finished;
use crate::app_settings::Listening;
use crate::app_spec;
use crate::app_state::AppState;
use crate::file_actions::quit_requested;
use crate::test_dir::TestDir;

const FRAME: f64 = 1.0 / 60.0;
const PATIENCE: Duration = Duration::from_secs(120);

fn runtime() -> Runtime<AppState> {
    runtime_with(AppState::default)
}

fn runtime_with(init: fn() -> AppState) -> Runtime<AppState> {
    let spec = AppSpec { init, ..app_spec() };
    let mut rt = App::new(spec).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn call(rt: &mut Runtime<AppState>, tool: &str, arguments: Value) -> Response {
    let request = Request {
        v: WIRE_VERSION,
        tool: tool.into(),
        arguments: arguments.as_object().cloned().expect("an object"),
    };
    let reply = rt.state.agent_call(request, 0.0);
    rt.frame(FRAME);
    reply
}

fn wav_seconds(path: &Path) -> f64 {
    let bytes = std::fs::read(path).expect("the file");
    assert_eq!(&bytes[..4], b"RIFF");
    let data = u32::from_le_bytes(bytes[40..44].try_into().expect("four"));
    assert_eq!(bytes.len(), 44 + data as usize);
    f64::from(data) / (48_000.0 * 4.0)
}

#[test]
fn an_agent_exports_bars_to_a_file_and_no_dialog_opens() {
    let dir = TestDir::new();
    let path = dir.path().join("bars.wav");
    let mut rt = runtime();
    let reply = call(
        &mut rt,
        "export_audio",
        json!({"document": "d1", "expected_revision": 0, "path": path, "to_bar": 2}),
    );
    assert!(!reply.is_error, "{}", reply.result);
    let waiter = rt.state.export.waiter.take().expect("a running export");
    let outcome = waiter.recv_timeout(PATIENCE).expect("finishes");
    let reply = finished(reply, Some(outcome));
    assert_eq!(reply.result["export"]["state"], "done");

    // Two bars of five seconds and the ring.
    let seconds = wav_seconds(&path);
    assert!((5.0..20.0).contains(&seconds), "{seconds}");
    assert!(!rt.state.export.open && !rt.state.has_dialog());

    rt.frame(0.2);
    let report = call(&mut rt, "get_playback", json!({}));
    assert_eq!(report.result["export"]["state"], "done");
    let files: Vec<_> = std::fs::read_dir(dir.path()).expect("the folder").collect();
    assert_eq!(files.len(), 1, "no temporary file stays");
}

#[test]
fn a_cancelled_export_leaves_no_file() {
    let dir = TestDir::new();
    let path = dir.path().join("song.wav");
    let mut rt = runtime();
    rt.update(|state, _| state.show_export());
    rt.frame(FRAME);
    assert!(rt.find("export-choose").is_some());
    rt.state.start_export(path.clone(), Choice::default());
    rt.state.close_export();
    let waiter = rt.state.export.waiter.take().expect("an export");
    assert_eq!(waiter.recv_timeout(PATIENCE), Ok(Outcome::Cancelled));
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("the folder").count(),
        0
    );
}

#[test]
fn the_dialog_shows_the_outcome_and_rests_afterwards() {
    let dir = TestDir::new();
    let mut rt = runtime();
    rt.state.show_export();
    // A folder that is not there.
    let path = dir.path().join("gone").join("song.wav");
    rt.state.start_export(path, Choice::default());
    let waiter = rt.state.export.waiter.take().expect("an export");
    let outcome = waiter.recv_timeout(PATIENCE).expect("finishes");
    assert!(matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
    rt.frame(FRAME);
    let job = rt.state.export.job.as_ref().expect("the job");
    assert!(!job.is_running());
}

#[test]
fn the_agent_plays_bars_and_reads_where_it_is() {
    let mut rt = runtime();
    let reply = call(
        &mut rt,
        "play",
        json!({"from_bar": 3, "to_bar": 4, "speed": 50}),
    );
    assert_eq!(reply.result["state"], "playing", "{}", reply.result);
    assert_eq!(reply.result["bar"], 3);
    assert_eq!(reply.result["speed"], 50);
    rt.frame(5.5);
    let reply = call(&mut rt, "get_playback", json!({}));
    assert_eq!(reply.result["bar"], 4);
    let reply = call(&mut rt, "stop_playback", json!({}));
    assert_eq!(reply.result["state"], "stopped");
    assert!(!rt.state.has_dialog());
}

/// The bytes of the sample song as an agent exports it.
fn exported(rt: &mut Runtime<AppState>, path: &Path) -> Vec<u8> {
    let arguments = json!({"document": "d1", "expected_revision": 0, "path": path,
        "from_bar": 1, "to_bar": 1});
    let reply = call(rt, "export_audio", arguments);
    assert!(!reply.is_error, "{}", reply.result);
    let waiter = rt.state.export.waiter.take().expect("a running export");
    let outcome = waiter.recv_timeout(PATIENCE).expect("finishes");
    assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
    rt.frame(FRAME);
    std::fs::read(path).expect("the file")
}

#[test]
fn an_export_takes_the_written_sounds_while_the_switch_plays_others() {
    let dir = TestDir::new();
    let mut rt = runtime();
    let written = exported(&mut rt, &dir.path().join("written.wav"));

    rt.update(|state, _| state.set_listening(Listening::Distorted));
    call(&mut rt, "play", json!({}));
    let report = call(&mut rt, "get_playback", json!({}));
    assert_eq!(report.result["listening"], "distorted");
    let switched = exported(&mut rt, &dir.path().join("switched.wav"));

    assert!(written == switched);
}

#[test]
fn a_chosen_name_gets_the_wav_extension() {
    let named = |name: &str| with_wav_extension(Path::new(name));
    assert_eq!(named("/x/song"), Path::new("/x/song.wav"));
    assert_eq!(named("/x/v1.2"), Path::new("/x/v1.2.wav"));
    assert_eq!(named("/x/Song.WAV"), Path::new("/x/Song.WAV"));
}

#[test]
fn quitting_cancels_a_running_export_and_leaves_no_file() {
    let dir = TestDir::new();
    let mut rt = runtime_with(|| AppState::with_song(long_sample_song(300)));
    rt.state
        .start_export(dir.path().join("song.wav"), Choice::default());
    rt.update(|state, tx| {
        let _ = quit_requested(state, QuitReason::Unknown, tx);
    });
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("the folder").count(),
        0
    );
    let job = rt.state.export.job.as_ref().expect("the job");
    assert_eq!(job.outcome(), Some(&Outcome::Cancelled));
}

#[test]
fn a_file_chosen_while_another_export_runs_is_refused_and_leaves_that_one_alone() {
    let dir = TestDir::new();
    let mut rt = runtime_with(|| AppState::with_song(long_sample_song(300)));
    rt.state.show_export();
    let theirs = dir.path().join("agent.wav");
    rt.state.start_export(theirs.clone(), Choice::default());
    let mine = dir.path().join("mine.wav");
    let asked_for = rt.state.open.id();
    rt.update(move |state, tx| {
        state.export_chosen(asked_for, Choice::default(), Ok(Some(mine)), tx);
    });
    let message = &rt.state.status_error.as_ref().expect("a reason").message;
    assert!(message.contains("already running"), "{message}");
    assert!(!rt.state.export.open);
    let job = rt.state.export.job.as_mut().expect("the job");
    assert_eq!(job.path, theirs);
    assert!(job.is_running());
    job.abandon();
}

#[test]
fn a_loop_the_agent_plays_with_is_not_kept() {
    let mut rt = runtime();
    let reply = call(&mut rt, "play", json!({"loop": true}));
    assert_eq!(reply.result["loop"], true, "{}", reply.result);
    assert!(!rt.state.settings.looping);
    let reply = call(&mut rt, "stop_playback", json!({}));
    assert_eq!(reply.result["loop"], false);
}

/// Longer than one bar of the sample song and its ring.
const PAST_THE_END: usize = 30;

fn wait_out_the_song(rt: &mut Runtime<AppState>) {
    (0..PAST_THE_END).for_each(|_| {
        rt.frame(0.5);
    });
}

fn one_bar_song() -> AppState {
    let mut song = sample_song();
    song.bars.truncate(1);
    song.tracks
        .iter_mut()
        .for_each(|track| track.bars.truncate(1));
    AppState::with_song(song)
}

#[test]
fn a_loop_the_agent_asks_for_reaches_the_sound_until_that_play_ends() {
    let mut rt = runtime_with(one_bar_song);
    call(&mut rt, "play", json!({"loop": true}));
    wait_out_the_song(&mut rt);
    assert_eq!(rt.state.player.state(), PlayState::Playing);
    call(&mut rt, "stop_playback", json!({}));

    rt.update(|state, _| state.toggle_loop());
    call(&mut rt, "play", json!({"loop": false}));
    assert!(!rt.state.looping());
    wait_out_the_song(&mut rt);
    assert_eq!(rt.state.player.state(), PlayState::Stopped);
    assert!(rt.state.looping(), "the user's Loop is back");
}
