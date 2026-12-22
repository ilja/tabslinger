//! Bar commands and the Right arrow at the end of the song, through a headless window.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, Runtime};

use crate::app_spec;
use crate::app_state::AppState;

const FRAME: f64 = 1.0 / 60.0;

fn blank() -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::blank,
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..30 {
        rt.frame(FRAME);
    }
}

fn press(rt: &mut Runtime<AppState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn type_text(rt: &mut Runtime<AppState>, text: &str) {
    for character in text.chars() {
        press(rt, Key::Text(character.to_string()), Mods::NONE);
    }
}

fn bars(rt: &Runtime<AppState>) -> usize {
    rt.state.open.document().song().bars.len()
}

fn cursor_bar(rt: &Runtime<AppState>) -> usize {
    rt.state.open.session().cursor().bar
}

#[test]
fn right_past_a_note_in_the_last_bar_adds_a_bar() {
    let mut rt = blank();
    for _ in 0..3 {
        press(&mut rt, Key::Right, Mods::NONE);
    }
    type_text(&mut rt, "3");
    press(&mut rt, Key::Right, Mods::NONE);
    press(&mut rt, Key::Right, Mods::NONE);
    assert_eq!((bars(&rt), cursor_bar(&rt)), (5, 4));
}

#[test]
fn command_return_and_command_delete_add_clear_and_remove_bars() {
    let shift_cmd = Mods::CMD.union(Mods::SHIFT);
    let mut rt = blank();
    type_text(&mut rt, "3");

    press(&mut rt, Key::Enter, Mods::CMD);
    assert_eq!((bars(&rt), cursor_bar(&rt)), (5, 1));
    press(&mut rt, Key::Enter, shift_cmd);
    assert_eq!((bars(&rt), cursor_bar(&rt)), (6, 1));
    press(&mut rt, Key::Backspace, shift_cmd);
    assert_eq!((bars(&rt), cursor_bar(&rt)), (5, 1));

    press(&mut rt, Key::Left, Mods::NONE);
    press(&mut rt, Key::Backspace, Mods::CMD);
    let first = &rt.state.open.document().song().tracks[0].bars[0];
    assert!(first.voices[0].beats.is_empty());
}

#[test]
fn the_palette_inserts_a_bar() {
    let mut rt = blank();
    press(&mut rt, Key::Command('k'), Mods::CMD);
    type_text(&mut rt, "insert bar after");
    press(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(bars(&rt), 5);
}

#[test]
fn the_palette_toggles_a_sign_and_refuses_a_second_one_at_the_same_end() {
    let mut rt = blank();
    let choose = |rt: &mut Runtime<AppState>, name: &str| {
        press(rt, Key::Command('k'), Mods::CMD);
        type_text(rt, name);
        press(rt, Key::Enter, Mods::NONE);
    };
    let course = |rt: &Runtime<AppState>| rt.state.bar_course();

    choose(&mut rt, "sign: fine");
    choose(&mut rt, "sign: segno");
    choose(&mut rt, "swing: eighths");
    assert_eq!(course(&rt).end_sign, Some(tabslinger_core::EndSign::Fine));
    assert_eq!(course(&rt).swing, tabslinger_core::Swing::Eighths);

    choose(&mut rt, "sign: to coda");
    assert_eq!(course(&rt).end_sign, Some(tabslinger_core::EndSign::Fine));
    assert!(rt.state.status_error.is_some());

    choose(&mut rt, "sign: fine");
    choose(&mut rt, "sign: segno");
    assert_eq!((course(&rt).start_sign, course(&rt).end_sign), (None, None));
}
