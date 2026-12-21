//! Both dialogs through a headless window.

use rune::{App, AppSpec, Env, Key, KeyEvent, Runtime};
use tabslinger_core::{
    Author, Command, Cursor, Document, EditorKey, KeepOnRetune, SetSongInfo, SetTempo, sample_song,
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
