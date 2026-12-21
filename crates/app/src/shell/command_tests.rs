//! The command palette and the key sheet, driven with keys.

use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use tabslinger_core::{long_sample_song, sample_song};

use crate::app_spec;
use crate::app_state::AppState;
use crate::shell::Popup;

const FRAME: f64 = 1.0 / 60.0;

fn runtime(init: fn() -> AppState, size: (f32, f32)) -> Runtime<AppState> {
    let spec = AppSpec { init, ..app_spec() };
    let mut rt = App::new(spec).headless_runtime(size, Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn blank() -> Runtime<AppState> {
    runtime(AppState::blank, (1440.0, 900.0))
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..60 {
        rt.frame(FRAME);
    }
}

fn key(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent::from(key));
    settle(rt);
}

fn type_text(rt: &mut Runtime<AppState>, text: &str) {
    for character in text.chars() {
        rt.key(KeyEvent::from(Key::Text(character.to_string())));
        rt.frame(FRAME);
    }
    settle(rt);
}

fn command_p(rt: &mut Runtime<AppState>) {
    rt.key(KeyEvent {
        key: Key::Command('p'),
        mods: Mods::CMD,
    });
    settle(rt);
}

/// Open the palette, type `query` and press Return.
fn run(rt: &mut Runtime<AppState>, query: &str) {
    command_p(rt);
    type_text(rt, query);
    key(rt, Key::Enter);
}

fn element(rt: &Runtime<AppState>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

fn lines(rt: &Runtime<AppState>) -> Vec<String> {
    let (found, _) = rt.state.command_matches().expect("the palette is open");
    found.into_iter().map(|entry| entry.label).collect()
}

fn first_bar_frets(rt: &Runtime<AppState>) -> usize {
    let bar = &rt.state.open.document().song().tracks[0].bars[0];
    bar.voices[0]
        .beats
        .iter()
        .map(|beat| beat.content.notes().count())
        .sum()
}

#[test]
fn return_runs_the_best_match_and_the_keys_go_back_to_the_song() {
    let mut rt = blank();
    type_text(&mut rt, "3");
    run(&mut rt, "palm");
    assert!(rt.state.popup.is_none());
    let bar = &rt.state.open.document().song().tracks[0].bars[0];
    let note = bar.voices[0].beats[0]
        .content
        .notes()
        .next()
        .expect("a note");
    assert!(note.marks.palm_mute);
    key(&mut rt, Key::Right);
    type_text(&mut rt, "5");
    assert_eq!(first_bar_frets(&rt), 2);
}

#[test]
fn escape_and_command_p_close_the_palette_without_running_anything() {
    let mut rt = blank();
    command_p(&mut rt);
    assert!(rt.find("command-search").is_some());
    type_text(&mut rt, "new");
    key(&mut rt, Key::Escape);
    assert!(rt.state.popup.is_none());
    command_p(&mut rt);
    command_p(&mut rt);
    assert!(rt.state.popup.is_none());
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn arrows_choose_a_line_and_keep_it_in_view() {
    let mut rt = blank();
    command_p(&mut rt);
    for _ in 0..30 {
        rt.key(KeyEvent::from(Key::Down));
        rt.frame(FRAME);
    }
    settle(&mut rt);
    let (found, selected) = rt.state.command_matches().expect("open");
    assert_eq!(selected, 30);
    let list = element(&rt, "command-list").expect("the list").rect;
    let row = element(&rt, &format!("command-{}", found[30].id))
        .expect("the chosen row")
        .rect;
    assert!(row[1] >= list[1] - 1.0 && row[1] + row[3] <= list[1] + list[3] + 1.0);
}

#[test]
fn a_used_command_comes_first_next_time() {
    let mut rt = blank();
    run(&mut rt, "zoom in");
    command_p(&mut rt);
    assert_eq!(lines(&rt)[0], "Zoom In");
}

#[test]
fn a_typed_number_goes_to_that_bar_and_a_section_name_to_its_start() {
    let mut rt = runtime(
        || AppState::with_song(long_sample_song(300)),
        (1440.0, 900.0),
    );
    run(&mut rt, "212");
    assert_eq!(rt.state.open.session().cursor().bar, 211);
    assert!(rt.state.visible_bars().contains(&211));
    run(&mut rt, "go intro");
    assert_eq!(rt.state.open.session().cursor().bar, 0);
}

#[test]
fn a_command_that_cannot_run_says_why_and_changes_nothing() {
    let mut rt = blank();
    run(&mut rt, "delete track");
    assert!(rt.find("status-error").is_some());
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn a_dialog_from_the_palette_takes_the_typing() {
    let mut rt = runtime(|| AppState::with_song(sample_song()), (1440.0, 900.0));
    run(&mut rt, "song settings");
    type_text(&mut rt, "Dawn");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.open.document().song().title, "Dawn");
}

#[test]
fn a_theme_from_the_palette_is_shown() {
    let mut rt = blank();
    run(&mut rt, "theme nord dark");
    assert_eq!(rt.state.settings.dark_theme, "Nord Dark");
    assert!(rt.state.appearance.is_dark());
}

#[test]
fn the_top_bar_button_opens_the_palette_in_a_small_window() {
    let mut rt = runtime(AppState::blank, (960.0, 600.0));
    let button = element(&rt, "commands").expect("the button").rect;
    assert!(button[0] + button[2] <= 960.0);
    rt.click("commands");
    settle(&mut rt);
    let list = element(&rt, "command-list").expect("the list").rect;
    assert!(list[1] + list[3] <= 600.0, "{list:?}");
}

#[test]
fn the_question_mark_and_the_status_bar_show_the_key_sheet() {
    let mut rt = blank();
    type_text(&mut rt, "?");
    assert!(matches!(rt.state.popup, Some(Popup::Keys)));
    let sheet = element(&rt, "key-sheet").expect("the sheet").rect;
    assert!(sheet[1] + sheet[3] <= 900.0, "one view: {sheet:?}");
    key(&mut rt, Key::Escape);
    assert!(rt.state.popup.is_none());
    rt.click("status-keys");
    settle(&mut rt);
    assert!(matches!(rt.state.popup, Some(Popup::Keys)));
    type_text(&mut rt, "?");
    assert!(rt.state.popup.is_none());
    assert_eq!(rt.state.open.document().revision(), 0);
}
