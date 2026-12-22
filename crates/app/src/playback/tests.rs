//! The transport driven headlessly: the silent output advances with the frame clock.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};
use serde_json::{Value, json};
use tabslinger_core::{Fraction, long_sample_song, sample_song};
use tabslinger_mcp::{HostRequest, Request, WIRE_VERSION};
use tabslinger_sound::PlayState;

use super::Playhead;
use crate::app_spec;
use crate::app_state::AppState;
use crate::shell::action;

const FRAME: f64 = 1.0 / 60.0;
/// A bar of the sample song: 4/4 at 96 BPM.
const BAR: f64 = 2.5;
/// Longer than the output stays open with nothing to sound.
const IDLE: f64 = 6.0;

fn runtime_with(init: fn() -> AppState) -> Runtime<AppState> {
    let spec = AppSpec { init, ..app_spec() };
    let mut rt = App::new(spec).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn runtime() -> Runtime<AppState> {
    runtime_with(AppState::default)
}

fn key(rt: &mut Runtime<AppState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(FRAME);
}

fn space(rt: &mut Runtime<AppState>) {
    key(rt, Key::Text(" ".into()), Mods::NONE);
}

fn text(rt: &mut Runtime<AppState>, value: &str) {
    key(rt, Key::Text(value.into()), Mods::NONE);
}

fn click(rt: &mut Runtime<AppState>, element: &str) {
    let (x, y) = rt
        .find(element)
        .unwrap_or_else(|| panic!("no element {element}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

/// Frames of half a second or less until `seconds` have gone by.
fn wait(rt: &mut Runtime<AppState>, seconds: f64) {
    let steps = (seconds * 2.0).ceil() as usize;
    for _ in 0..steps {
        rt.frame(seconds / steps as f64);
    }
}

fn output_rests(rt: &Runtime<AppState>) -> bool {
    rt.state.player.output_rests()
}

fn playhead(rt: &Runtime<AppState>) -> Playhead {
    rt.state.player.playhead().expect("a playhead")
}

fn state(rt: &Runtime<AppState>) -> PlayState {
    rt.state.player.state()
}

#[test]
fn space_plays_from_the_cursor_and_stops_and_the_window_rests_again() {
    let mut rt = runtime();
    key(&mut rt, Key::Right, Mods::NONE);
    space(&mut rt);
    assert_eq!(state(&rt), PlayState::Playing);
    wait(&mut rt, BAR);
    let now = playhead(&rt);
    assert_eq!(now.bar, 1);
    assert!((now.pos - 0.125).abs() < 0.02, "{}", now.pos);
    assert_eq!(rt.state.score.playhead, Some((now.bar, now.pos)));
    assert!(rt.find("strip-playhead").is_some());

    space(&mut rt);
    wait(&mut rt, 0.5);
    assert_eq!(state(&rt), PlayState::Stopped);
    assert_eq!(rt.state.player.playhead(), None);
    assert!(rt.find("strip-playhead").is_none());
    assert!(!rt.animating());
    wait(&mut rt, IDLE);
    assert!(output_rests(&rt));
    assert_eq!(rt.next_wake(), None);
}

#[test]
fn the_output_rests_once_quiet_and_wakes_for_the_next_sound() {
    let mut rt = runtime_with(AppState::blank);
    text(&mut rt, "3");
    wait(&mut rt, 1.0);
    assert!(!output_rests(&rt), "the typed note still sounds");
    wait(&mut rt, IDLE);
    assert!(output_rests(&rt));

    text(&mut rt, "5");
    assert!(!output_rests(&rt));
    wait(&mut rt, IDLE);
    space(&mut rt);
    assert!(!output_rests(&rt));
    wait(&mut rt, IDLE);
    assert!(!output_rests(&rt), "a playing song keeps the output");
}

#[test]
fn a_played_song_shows_its_place_in_the_counter_until_it_ends() {
    let mut rt = runtime();
    click(&mut rt, "transport-play");
    wait(&mut rt, BAR + 0.7);
    let (counter, tempo) = rt.state.playhead_counter().expect("playing");
    assert!(counter.starts_with("002.02."), "{counter}");
    assert_eq!(tempo, 96);
    // Eight bars and their ring.
    wait(&mut rt, 8.0 * BAR + 12.0);
    assert_eq!(state(&rt), PlayState::Stopped);
    wait(&mut rt, IDLE);
    assert_eq!(rt.next_wake(), None);
}

#[test]
fn pause_holds_the_place_and_return_to_start_goes_back() {
    let mut rt = runtime();
    click(&mut rt, "transport-play");
    wait(&mut rt, BAR);
    click(&mut rt, "transport-play");
    let paused = playhead(&rt);
    assert_eq!((state(&rt), paused.bar), (PlayState::Paused, 1));
    wait(&mut rt, BAR);
    assert_eq!(playhead(&rt), paused);

    click(&mut rt, "transport-play");
    wait(&mut rt, BAR);
    assert_eq!(playhead(&rt).bar, 2);
    key(&mut rt, Key::Enter, Mods::NONE);
    wait(&mut rt, 0.2);
    assert_eq!(playhead(&rt).bar, 0);
}

#[test]
fn return_to_start_while_stopped_moves_the_cursor_and_play_follows_the_cursor() {
    let mut rt = runtime();
    for _ in 0..12 {
        key(&mut rt, Key::Right, Mods::NONE);
    }
    key(&mut rt, Key::Enter, Mods::NONE);
    let cursor = rt.state.open.session().cursor();
    assert_eq!((cursor.bar, cursor.pos), (0, Fraction::ZERO));
    assert_eq!(rt.state.player.playhead(), None);

    for _ in 0..12 {
        key(&mut rt, Key::Right, Mods::NONE);
    }
    assert_eq!(rt.state.player.playhead(), None);
    let bar = rt.state.open.session().cursor().bar;
    assert!(bar > 0);
    click(&mut rt, "transport-play");
    wait(&mut rt, 0.2);
    assert_eq!(playhead(&rt).bar, bar);
}

#[test]
fn a_selection_plays_to_its_end_and_loops_when_loop_is_on() {
    let mut rt = runtime();
    for _ in 0..3 {
        key(&mut rt, Key::Right, Mods::SHIFT);
    }
    space(&mut rt);
    // Four eighths are a quarter of a second each and a bit.
    wait(&mut rt, BAR);
    assert_eq!(state(&rt), PlayState::Stopped);

    click(&mut rt, "transport-loop");
    space(&mut rt);
    wait(&mut rt, 2.0 * BAR);
    assert_eq!(state(&rt), PlayState::Playing);
    let now = playhead(&rt);
    assert!(now.bar == 0 && now.pos <= 0.5, "{now:?}");
}

fn strip_map(rt: &Runtime<AppState>) -> [f32; 4] {
    let elements = rt.elements().into_iter();
    let mut found = elements.filter(|element| element.key.as_deref() == Some("strip-map"));
    found.next().expect("the strip").rect
}

/// Drags the edges of the strip's window until it frames `bars`.
fn loop_bars(rt: &mut Runtime<AppState>, bars: std::ops::Range<usize>) {
    let map = strip_map(rt);
    let all = rt.state.open.document().song().bars.len();
    let x = |bar: usize| map[0] + map[2] * bar as f32 / all as f32;
    let y = map[1] + map[3] / 2.0;
    let now = rt.state.window_bars();
    // From just outside each edge, clear of a mark on it.
    for (from, to, beside) in [(now.end, bars.end, 4.0), (now.start, bars.start, -4.0)] {
        rt.pointer_down(x(from) + beside, y);
        rt.pointer_move(x(to) + beside, y);
        rt.pointer_up(x(to) + beside, y);
        rt.frame(FRAME);
    }
    assert_eq!(rt.state.window_bars(), bars);
}

#[test]
fn loop_repeats_only_the_bars_in_the_window() {
    let mut rt = runtime();
    loop_bars(&mut rt, 2..4);
    click(&mut rt, "transport-loop");
    space(&mut rt);
    assert_eq!(playhead(&rt).bar, 2, "the cursor in bar 1 is outside");
    for _ in 0..8 {
        wait(&mut rt, 0.7 * BAR);
        assert!((2..4).contains(&playhead(&rt).bar));
    }
    key(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(playhead(&rt).bar, 2);

    click(&mut rt, "transport-loop");
    wait(&mut rt, 2.5 * BAR);
    assert_eq!(playhead(&rt).bar, 4, "without Loop the song goes on");
    click(&mut rt, "transport-loop");
}

#[test]
fn the_playhead_is_dragged_to_another_bar_and_plays_on() {
    let mut rt = runtime();
    space(&mut rt);
    wait(&mut rt, 1.5 * BAR);
    let [left, top, width, height] = strip_map(&rt);
    let bar = width / rt.state.open.document().song().bars.len() as f32;
    let now = playhead(&rt);
    let (x, y) = (
        left + (now.bar as f32 + now.pos as f32) * bar,
        top + height / 2.0,
    );
    let to = x + 3.6 * bar;
    rt.pointer_down(x, y);
    rt.frame(FRAME);
    rt.pointer_move(to, y);
    rt.pointer_up(to, y);
    wait(&mut rt, 0.2);
    assert_eq!((state(&rt), playhead(&rt).bar), (PlayState::Playing, 5));
    assert_eq!(rt.state.open.session().cursor().bar, 0);
}

#[test]
fn a_window_moved_while_it_loops_takes_play_along() {
    let mut rt = runtime();
    loop_bars(&mut rt, 0..2);
    click(&mut rt, "transport-loop");
    space(&mut rt);
    wait(&mut rt, 0.5 * BAR);
    loop_bars(&mut rt, 0..6);
    assert_eq!(playhead(&rt).bar, 0, "still inside");
    loop_bars(&mut rt, 4..6);
    wait(&mut rt, 0.2);
    for _ in 0..5 {
        assert!((4..6).contains(&playhead(&rt).bar));
        wait(&mut rt, 0.7 * BAR);
    }
}

#[test]
fn the_loop_keeps_the_bars_that_are_left_when_one_is_deleted() {
    for (deleted, left) in [(3, 2..3), (4, 2..3)] {
        let mut rt = runtime();
        loop_bars(&mut rt, 2..4);
        click(&mut rt, "transport-loop");
        space(&mut rt);
        wait(&mut rt, 0.2);
        agent(&mut rt, "delete_bars", json!({"bar": deleted, "count": 1}));
        assert_eq!(rt.state.window_bars(), left);
        for _ in 0..6 {
            wait(&mut rt, 0.7 * BAR);
            assert!(left.contains(&playhead(&rt).bar), "{:?}", playhead(&rt));
        }
    }
}

#[test]
fn undo_after_deletes_around_the_loop_does_not_widen_it() {
    let mut rt = runtime();
    loop_bars(&mut rt, 2..4);
    click(&mut rt, "transport-loop");
    space(&mut rt);
    agent(&mut rt, "delete_bars", json!({"bar": 5, "count": 4}));
    agent(&mut rt, "delete_bars", json!({"bar": 1, "count": 2}));
    assert_eq!(rt.state.window_bars(), 0..2);
    for _ in 0..2 {
        let command = tabslinger_core::EditorKey::Undo;
        rt.update(move |state, tx| state.press_key(command, tx));
        rt.frame(FRAME);
    }
    assert_eq!(rt.state.window_bars(), 2..4);
}

#[test]
fn a_count_in_stands_at_the_bar_that_it_leads_to() {
    let mut rt = runtime_with(|| AppState::with_song(long_sample_song(30)));
    rt.update(|state, tx| {
        state.settings.count_in = true;
        state.go_to_bar(21, tx);
    });
    for bar in [21, 22, 23, 25] {
        rt.update(move |state, tx| state.go_to_bar(bar, tx));
        space(&mut rt);
        wait(&mut rt, 0.2);
        assert_eq!(
            (state(&rt), playhead(&rt).bar),
            (PlayState::CountingIn, bar)
        );
        space(&mut rt);
    }
}

#[test]
fn the_window_leaves_what_an_agent_plays_alone() {
    let mut rt = runtime();
    rt.state.host_call(HostRequest::Play {
        from: 0,
        to: None,
        looping: Some(true),
        speed: None,
    });
    wait(&mut rt, 0.2);
    loop_bars(&mut rt, 4..6);
    wait(&mut rt, 0.5 * BAR);
    assert_eq!(playhead(&rt).bar, 0);
}

#[test]
fn a_window_dragged_while_the_song_plays_stays_there() {
    let mut rt = runtime_with(|| AppState::with_song(long_sample_song(60)));
    space(&mut rt);
    wait(&mut rt, 0.2);
    let [left, top, width, height] = strip_map(&rt);
    let (x, y) = (left + width * 3.5 / 60.0, top + height / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x + width * 40.0 / 60.0, y);
    rt.pointer_up(x + width * 40.0 / 60.0, y);
    wait(&mut rt, 6.0 * BAR);
    assert_eq!(rt.state.window_bars().start, 40);
    assert!(rt.state.visible_bars().contains(&40));
}

#[test]
fn half_speed_takes_twice_as_long_and_changes_while_playing() {
    let mut rt = runtime();
    rt.state.set_speed(50);
    space(&mut rt);
    wait(&mut rt, BAR);
    assert_eq!(playhead(&rt).bar, 0);
    assert!((playhead(&rt).pos - 0.5).abs() < 0.02);

    rt.state.set_speed(200);
    rt.frame(FRAME);
    wait(&mut rt, BAR / 2.0);
    let now = playhead(&rt);
    assert_eq!(now.bar, 1, "{now:?}");
    assert!((now.pos - 0.5).abs() < 0.03, "{}", now.pos);
}

#[test]
fn edits_go_over_while_playing_and_another_song_stops_play() {
    let mut rt = runtime();
    space(&mut rt);
    wait(&mut rt, BAR);
    text(&mut rt, "3");
    wait(&mut rt, 0.5);
    assert_eq!(state(&rt), PlayState::Playing);
    assert_eq!(playhead(&rt).bar, 1);

    // An agent deletes the playing bar: play moves on to what was the next one.
    let next = rt.state.open.document().bar_id(2);
    agent(&mut rt, "delete_bars", json!({"bar": 2, "count": 1}));
    assert_eq!(state(&rt), PlayState::Playing);
    let now = playhead(&rt);
    assert_eq!(rt.state.open.document().bar_id(now.bar), next, "{now:?}");
}

#[test]
fn opening_another_song_stops_play() {
    let mut rt = runtime();
    space(&mut rt);
    wait(&mut rt, 1.0);
    agent(&mut rt, "new_document", json!({}));
    wait(&mut rt, 0.5);
    assert_eq!(state(&rt), PlayState::Stopped);
    assert_eq!(rt.state.player.playhead(), None);
}

/// One agent call with the current document and revision.
fn agent(rt: &mut Runtime<AppState>, tool: &str, mut arguments: Value) {
    arguments["document"] = json!(rt.state.open.id().to_string());
    arguments["expected_revision"] = json!(rt.state.open.document().revision());
    let request = Request {
        v: WIRE_VERSION,
        tool: tool.into(),
        arguments: arguments.as_object().cloned().expect("an object"),
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
    rt.frame(FRAME);
}

#[test]
fn a_typed_note_is_heard_unless_switched_off() {
    let mut rt = runtime_with(AppState::blank);
    text(&mut rt, "3");
    assert!(rt.state.player.has_preview_guitars);
    assert_eq!(state(&rt), PlayState::Stopped);
    wait(&mut rt, IDLE);
    assert_eq!(rt.next_wake(), None);

    let mut silent = runtime_with(AppState::blank);
    silent.state.change_settings(|s| s.sound_typing = false);
    text(&mut silent, "3");
    assert!(!silent.state.player.has_preview_guitars);
}

#[test]
fn the_picker_mutes_and_solos_a_track_as_one_undo_step() {
    let mut rt = runtime();
    click(&mut rt, "track-block");
    click(&mut rt, "track-mute-0");
    let mix = |rt: &Runtime<AppState>| rt.state.open.document().song().tracks[0].mix;
    assert!(mix(&rt).muted);
    click(&mut rt, "track-solo-0");
    assert!(mix(&rt).solo);
    assert_eq!(rt.state.open.document().revision(), 2);
    assert_eq!(
        sample_song().tracks[0].mix.volume.get(),
        mix(&rt).volume.get()
    );
}

#[test]
fn the_score_follows_the_playhead_until_the_user_scrolls() {
    let mut rt = runtime_with(|| AppState::with_song(long_sample_song(28)));
    space(&mut rt);
    wait(&mut rt, 12.0 * BAR);
    let followed = rt.state.score_scroll;
    assert!(followed > 100.0, "{followed}");
    assert!(rt.state.visible_bars().contains(&playhead(&rt).bar));

    rt.state.scrolled_by_hand();
    wait(&mut rt, 6.0 * BAR);
    assert_eq!(rt.state.score_scroll, followed);

    space(&mut rt);
    space(&mut rt);
    wait(&mut rt, 0.5);
    assert!(rt.state.score_scroll < followed, "back at the cursor's bar");
}

#[test]
fn the_play_menu_turns_the_volume_up_and_down_within_its_range() {
    let mut rt = runtime();
    let run = |rt: &mut Runtime<AppState>, id: &str| {
        let action = action(id).run.clone();
        rt.update(|state, tx| state.run_action(&action, tx));
        rt.state.settings.volume
    };
    assert_eq!(run(&mut rt, "volume-up"), 90);
    assert_eq!(run(&mut rt, "volume-up"), 100);
    assert_eq!(run(&mut rt, "volume-up"), 100);
    assert_eq!(run(&mut rt, "volume-down"), 90);
}

#[test]
fn the_playhead_trails_the_engine_by_the_output_latency() {
    let mut rt = runtime();
    rt.state.player.latency = 0.5;
    space(&mut rt);
    wait(&mut rt, 0.3);
    assert_eq!(playhead(&rt), Playhead { bar: 0, pos: 0.0 });
    wait(&mut rt, BAR - 0.3);
    let now = playhead(&rt);
    assert_eq!(now.bar, 0, "{now:?}");
    assert!((now.pos - 0.8).abs() < 0.02, "{}", now.pos);
}

#[test]
fn a_new_play_names_its_start_before_the_audio_thread_has_taken_it() {
    let mut rt = runtime();
    let play = |from| HostRequest::Play {
        from,
        to: None,
        looping: None,
        speed: None,
    };
    rt.state.host_call(play(0));
    wait(&mut rt, BAR);
    rt.state.host_call(HostRequest::Stop);
    rt.state.player.line.as_mut().expect("a line").held = true;

    rt.state.host_call(play(4));
    assert_eq!(playhead(&rt).bar, 4);
}
