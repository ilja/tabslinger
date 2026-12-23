//! String keys and the playability notes, driven headlessly.

use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Runtime};
use tabslinger_core::Fret;

use crate::app_spec;
use crate::app_state::AppState;

const FRAME: f64 = 1.0 / 60.0;

fn runtime() -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::blank,
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..60 {
        rt.frame(FRAME);
    }
}

fn keys(rt: &mut Runtime<AppState>, keys: &[Key]) {
    for key in keys {
        rt.key(KeyEvent::from(key.clone()));
        rt.frame(FRAME);
    }
    settle(rt);
}

fn text(value: &str) -> Key {
    Key::Text(value.to_string())
}

fn notes(rt: &Runtime<AppState>) -> Vec<(u8, Fret)> {
    let bar = &rt.state.open.document().song().tracks[0].bars[0];
    let beats = bar.voices[0].beats.iter();
    beats
        .flat_map(|beat| beat.content.notes())
        .map(|note| (note.string, note.fret))
        .collect()
}

fn labelled(rt: &Runtime<AppState>, label: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.label.as_deref() == Some(label))
        .unwrap_or_else(|| panic!("no element labelled {label}"))
}

#[test]
fn the_string_keys_switch_makes_ten_f_fret_ten_on_string_four() {
    let mut rt = runtime();
    rt.update(|state, _| state.settings_dialog.show());
    settle(&mut rt);
    let [x, y, width, height] = labelled(&rt, "String keys (10F)").rect;
    rt.pointer_down(x + width / 2.0, y + height / 2.0);
    rt.pointer_up(x + width / 2.0, y + height / 2.0);
    settle(&mut rt);
    assert!(rt.state.settings.string_keys);
    keys(&mut rt, &[Key::Escape]);

    keys(&mut rt, &[text("1"), text("0"), text("f")]);
    assert_eq!(notes(&rt), [(4, Fret::Number(10))]);
    assert!(rt.state.status_error.is_none());

    let relaunched = AppState::launch(rt.state.prefs, None);
    assert!(relaunched.open.session().string_keys());
}

#[test]
fn a_stretch_is_counted_and_its_note_takes_the_cursor_there() {
    let mut rt = runtime();
    assert!(rt.find("status-playability").is_none());
    keys(&mut rt, &[text("1"), Key::Down, text("1"), text("2")]);
    assert_eq!(rt.state.playability.warnings.len(), 1);
    labelled(&rt, "1 playability note");
    keys(&mut rt, &[Key::Right, Key::Right]);

    rt.click("status-playability");
    settle(&mut rt);
    rt.click("warning-0");
    settle(&mut rt);
    let cursor = rt.state.open.session().cursor();
    assert_eq!((cursor.bar, cursor.pos.numer()), (0, 0));
    assert!(rt.state.popup.is_none());

    keys(&mut rt, &[Key::Delete]);
    assert!(rt.find("status-playability").is_none());
}

#[test]
fn space_presses_the_focused_switch_of_a_dialog_and_does_not_play() {
    let mut rt = runtime();
    rt.update(|state, _| state.settings_dialog.show());
    settle(&mut rt);
    let before = rt.state.settings.clone();
    for _ in 0..12 {
        keys(&mut rt, &[Key::Tab, text(" ")]);
        assert!(!rt.state.player.is_running());
        if rt.state.settings != before {
            return;
        }
    }
    panic!("no switch took the key");
}
