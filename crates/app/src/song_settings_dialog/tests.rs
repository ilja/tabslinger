//! Both dialogs through a headless window.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};
use tabslinger_core::{
    Author, Command, Cursor, Document, EditorKey, EndSign, InsertBars, KeepOnRetune, SetSongInfo,
    SetTempo, StartSign, Swing, TrackSound, sample_song,
};

use crate::app_state::AppState;
use crate::{WINDOW_SIZE, app_spec};

fn runtime() -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::default,
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime(WINDOW_SIZE, Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent::from(key));
    settle(rt);
}

fn type_text(rt: &mut Runtime<AppState>, text: &str) {
    press(rt, Key::Text(text.into()));
}

fn element(rt: &Runtime<AppState>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("{key} is mounted"))
        .rect
}

fn click(rt: &mut Runtime<AppState>, key: &str) {
    let [x, y, width, height] = element(rt, key);
    rt.pointer_down(x + width / 2.0, y + height / 2.0);
    rt.pointer_up(x + width / 2.0, y + height / 2.0);
    settle(rt);
}

fn open_song_settings(rt: &mut Runtime<AppState>) {
    rt.update(|state, _| state.show_song_settings());
    settle(rt);
}

fn history(state: &AppState) -> Vec<String> {
    let steps = state.open.document().history();
    steps.into_iter().map(|step| step.label).collect()
}

fn agent_edit(state: &mut AppState, command: &Command) {
    state
        .open
        .session_mut()
        .edit_document(|document| document.apply(Author::Agent, "Agent", command))
        .expect("command applies");
}

#[test]
fn typing_over_fields_and_pressing_return_is_one_undo_step() {
    let mut rt = runtime();
    open_song_settings(&mut rt);
    type_text(&mut rt, "Night 3");
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Tab);
    type_text(&mut rt, "140");
    press(&mut rt, Key::Enter);

    let song = rt.state.open.document().song();
    assert_eq!(song.title, "Night 3");
    assert_eq!(song.bars[0].tempo_bpm, 140);
    assert_eq!(history(&rt.state), ["Song settings"]);
    assert!(!rt.state.song_dialogs.is_open());

    rt.state
        .open
        .session_mut()
        .edit_document(Document::undo)
        .expect("one step");
    assert_eq!(rt.state.open.document().song(), &sample_song());

    // The score has the keys again.
    type_text(&mut rt, "3");
    assert_eq!(history(&rt.state).len(), 1);
}

#[test]
fn escape_and_untouched_ok_change_nothing() {
    let mut rt = runtime();
    open_song_settings(&mut rt);
    type_text(&mut rt, "Night");
    press(&mut rt, Key::Escape);
    assert!(!rt.state.song_dialogs.is_open());
    open_song_settings(&mut rt);
    press(&mut rt, Key::Enter);
    assert!(!rt.state.song_dialogs.is_open());
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn ok_keeps_the_fields_an_agent_changed_meanwhile() {
    let mut rt = runtime();
    open_song_settings(&mut rt);
    rt.update(|state, _| agent_edit(state, &Command::SetTempo(SetTempo { bar: 1, bpm: 77 })));
    type_text(&mut rt, "Mine");
    click(&mut rt, "song-dialog-ok");

    let song = rt.state.open.document().song();
    assert_eq!((song.title.as_str(), song.bars[0].tempo_bpm), ("Mine", 77));
}

#[test]
fn a_bad_entry_keeps_the_dialog_open_with_a_message() {
    let mut rt = runtime();
    open_song_settings(&mut rt);
    for _ in 0..3 {
        press(&mut rt, Key::Tab);
    }
    type_text(&mut rt, "9");
    press(&mut rt, Key::Enter);
    assert!(rt.state.song_dialogs.is_open());
    assert_eq!(
        rt.state.song_dialogs.form.error.as_deref(),
        Some("Tempo is a number from 20 to 400.")
    );
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn a_replaced_song_is_not_changed() {
    let mut rt = runtime();
    open_song_settings(&mut rt);
    rt.update(|state, _| {
        state.open.replace(sample_song(), None);
        let command = Command::SetSongInfo(SetSongInfo {
            artist: Some("Agent".into()),
            ..SetSongInfo::default()
        });
        agent_edit(state, &command);
    });
    type_text(&mut rt, "Mine");
    press(&mut rt, Key::Enter);
    assert!(rt.state.song_dialogs.form.error.is_some());
    assert_eq!(rt.state.open.document().song().title, sample_song().title);
}

#[test]
fn bar_settings_change_the_cursor_bar() {
    let mut rt = runtime();
    rt.update(|state, _| {
        let session = state.open.session_mut();
        session.set_cursor(Cursor {
            bar: 2,
            ..session.cursor()
        });
    });
    settle(&mut rt);
    rt.update(|state, _| state.show_bar_settings());
    settle(&mut rt);
    type_text(&mut rt, "70");
    press(&mut rt, Key::Enter);

    let bars = &rt.state.open.document().song().bars;
    assert_eq!((bars[0].tempo_bpm, bars[2].tempo_bpm), (96, 70));
    assert_eq!(history(&rt.state), ["Bar settings"]);
}

#[test]
fn double_clicking_the_title_block_opens_song_settings() {
    let mut rt = runtime();
    let [x, y, _, _] = element(&rt, "title-block");
    let click_title = |rt: &mut Runtime<AppState>| {
        rt.pointer_down(x + 40.0, y + 20.0);
        rt.pointer_up(x + 40.0, y + 20.0);
    };
    click_title(&mut rt);
    settle(&mut rt);
    assert!(!rt.state.song_dialogs.is_open());

    click_title(&mut rt);
    rt.frame(1.0 / 60.0);
    click_title(&mut rt);
    settle(&mut rt);
    assert!(rt.state.song_dialogs.is_open());
}

#[test]
fn return_applies_with_a_select_focused_and_reports_notes_that_did_not_fit() {
    let mut rt = runtime();
    // An open low E, which no string can play above capo 12.
    rt.update(|state, _| {
        let session = state.open.session_mut();
        session.set_cursor(Cursor {
            string: 6,
            ..session.cursor()
        });
        let _ = state.press(EditorKey::Digit(0));
    });
    open_song_settings(&mut rt);
    rt.update(|state, _| {
        state.song_dialogs.form.capo = rune::TextEdit::new("12");
        state.song_dialogs.form.keep = KeepOnRetune::Pitches;
    });
    settle(&mut rt);
    // Title, subtitle, artist, tempo, key.
    for _ in 0..4 {
        press(&mut rt, Key::Tab);
    }
    press(&mut rt, Key::Enter);

    assert_eq!(rt.state.open.document().song().tracks[0].capo, 12);
    let report = rt.state.song_dialogs.report.clone().expect("a report");
    assert!(report.contains("did not fit"), "{report}");

    press(&mut rt, Key::Enter);
    assert!(!rt.state.song_dialogs.is_open());
}

fn agent_call(rt: &mut Runtime<AppState>, tool: &str, mut arguments: serde_json::Value) {
    arguments["document"] = rt.state.open.id().to_string().into();
    arguments["expected_revision"] = rt.state.open.document().revision().into();
    let request = tabslinger_mcp::Request {
        v: tabslinger_mcp::WIRE_VERSION,
        tool: tool.into(),
        arguments: arguments.as_object().expect("an object").clone(),
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
    rt.invalidate();
    settle(rt);
}

/// Two tracks, the dialog open on the second.
fn second_track_settings() -> Runtime<AppState> {
    let mut rt = runtime();
    agent_call(&mut rt, "add_track", serde_json::json!({"name": "Bass"}));
    rt.update(|state, tx| state.go_to_track(1, tx));
    rt.update(|state, _| state.show_track_settings());
    settle(&mut rt);
    rt
}

#[test]
fn a_dialog_closes_when_an_agent_deletes_its_track() {
    let mut rt = second_track_settings();
    agent_call(&mut rt, "delete_track", serde_json::json!({"track": 2}));
    assert!(!rt.state.song_dialogs.is_open());
    let error = rt.state.status_error.as_ref().expect("a message");
    assert!(
        error.message.contains("settings closed"),
        "{}",
        error.message
    );
}

#[test]
fn song_settings_keep_typed_text_when_an_agent_deletes_the_current_track() {
    let mut rt = runtime();
    agent_call(&mut rt, "add_track", serde_json::json!({"name": "Bass"}));
    rt.update(|state, tx| state.go_to_track(1, tx));
    open_song_settings(&mut rt);
    type_text(&mut rt, "Night 3");
    agent_call(&mut rt, "delete_track", serde_json::json!({"track": 2}));
    assert!(rt.state.song_dialogs.is_open());
    press(&mut rt, Key::Enter);

    let song = rt.state.open.document().song();
    assert_eq!(song.title, "Night 3");
    assert_eq!(song.tracks[0].name, sample_song().tracks[0].name);
}

#[test]
fn a_dialog_follows_its_track_when_an_agent_moves_it() {
    let mut rt = second_track_settings();
    agent_call(
        &mut rt,
        "move_track",
        serde_json::json!({"track": 2, "to": 1}),
    );
    type_text(&mut rt, "Low end");
    press(&mut rt, Key::Enter);
    let tracks = &rt.state.open.document().song().tracks;
    assert_eq!(tracks[0].name, "Low end");
    assert_ne!(tracks[1].name, "Low end");
}

#[test]
fn bar_settings_follow_their_bar_past_an_inserted_one() {
    let mut rt = runtime();
    rt.update(|state, _| state.show_bar_settings());
    settle(&mut rt);
    agent_call(
        &mut rt,
        "insert_bars",
        serde_json::json!({"bar": 1, "count": 1}),
    );
    rt.state.song_dialogs.form.section = rune::TextEdit::new("Intro");
    rt.update(|state, _| state.accept_song_dialog());
    settle(&mut rt);
    let bars = &rt.state.open.document().song().bars;
    assert_eq!(bars[1].section.as_deref(), Some("Intro"));
}

#[test]
fn sound_and_double_take_clicked_in_the_dialog_reach_the_track() {
    let mut rt = runtime();
    open_song_settings(&mut rt);
    click(&mut rt, "Double take");
    rt.update(|state, _| state.song_dialogs.form.sound = TrackSound::Distorted);
    settle(&mut rt);
    click(&mut rt, "song-dialog-ok");

    let mix = rt.state.open.document().song().tracks[0].mix;
    assert_eq!((mix.sound, mix.double_take), (TrackSound::Distorted, true));
    assert_eq!(history(&rt.state), ["Song settings"]);
}

fn open_bar_settings(rt: &mut Runtime<AppState>) {
    rt.update(|state, _| state.show_bar_settings());
    settle(rt);
}

/// Replace what the field labelled `field` holds.
fn retype(rt: &mut Runtime<AppState>, field: &str, text: &str) {
    click(rt, field);
    rt.key(KeyEvent {
        key: Key::Command('a'),
        mods: Mods::CMD,
    });
    type_text(rt, text);
}

#[test]
fn repeats_and_endings_set_in_bar_settings_are_one_undo_step() {
    let mut rt = runtime();
    open_bar_settings(&mut rt);
    click(&mut rt, "Repeat start");
    click(&mut rt, "Repeat end");
    retype(&mut rt, "Times played", "3");
    retype(&mut rt, "Ending numbers", "1, 2");
    retype(&mut rt, "Ending's last bar", "2");
    press(&mut rt, Key::Enter);

    assert!(!rt.state.song_dialogs.is_open());
    assert_eq!(history(&rt.state), ["Bar settings"]);
    let bars = &rt.state.open.document().song().bars;
    assert!(bars[0].repeat_start);
    assert_eq!(bars[0].repeat_end.map(|count| count.get()), Some(3));
    for bar in &bars[..2] {
        assert_eq!(bar.ending.numbers().collect::<Vec<_>>(), [1, 2]);
    }
    assert!(bars[2].ending.is_empty());
}

#[test]
fn the_ending_stays_with_its_bar_when_an_agent_inserts_one_before() {
    let mut rt = runtime();
    open_bar_settings(&mut rt);
    retype(&mut rt, "Ending numbers", "1");
    rt.update(|state, _| {
        agent_edit(state, &Command::InsertBars(InsertBars { bar: 1, count: 1 }));
        state.follow_song_dialog();
    });
    settle(&mut rt);
    press(&mut rt, Key::Enter);

    let bars = &rt.state.open.document().song().bars;
    assert!(bars[0].ending.is_empty());
    assert_eq!(bars[1].ending.numbers().collect::<Vec<_>>(), [1]);
}

#[test]
fn swing_and_signs_chosen_in_bar_settings_are_one_undo_step() {
    let mut rt = runtime();
    open_bar_settings(&mut rt);
    let choose = |rt: &mut Runtime<AppState>, select: &str, downs: usize| {
        click(rt, select);
        for _ in 0..downs {
            press(rt, Key::Down);
        }
        press(rt, Key::Enter);
    };
    choose(&mut rt, "settings-start-sign-trigger", 2);
    choose(&mut rt, "settings-end-sign-trigger", 3);
    rt.update(|state, _| state.song_dialogs.form.swing = Swing::Eighths);
    settle(&mut rt);
    click(&mut rt, "song-dialog-ok");

    let bar = &rt.state.open.document().song().bars[0];
    assert_eq!(bar.start_sign, Some(StartSign::Segno));
    assert_eq!(bar.end_sign, Some(EndSign::Fine));
    assert_eq!(bar.swing, Swing::Eighths);
    assert_eq!(history(&rt.state), ["Bar settings"]);
}

#[test]
fn bar_settings_fit_the_smallest_window() {
    let spec = AppSpec {
        init: AppState::default,
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime((960.0, 600.0), Env::new(false, 1.0));
    settle(&mut rt);
    open_bar_settings(&mut rt);
    click(&mut rt, "Repeat end");
    for key in ["song-dialog-ok", "song-dialog-cancel"] {
        let [_, y, _, height] = element(&rt, key);
        assert!(y + height <= 600.0, "{key} at {y}");
    }
}
