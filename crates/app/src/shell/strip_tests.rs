//! The section strip, driven with the pointer.

use rune::{App, AppSpec, ElementInfo, Env, Runtime};
use tabslinger_core::long_sample_song;

use crate::app_spec;
use crate::app_state::AppState;

const FRAME: f64 = 1.0 / 60.0;

fn runtime(size: (f32, f32)) -> Runtime<AppState> {
    let spec = AppSpec {
        init: || AppState::with_song(long_sample_song(300)),
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime(size, Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..120 {
        rt.frame(FRAME);
    }
}

fn element(rt: &Runtime<AppState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no element {key}"))
}

/// The point of the strip over the start of bar `bar`.
fn over(rt: &Runtime<AppState>, bar: usize) -> (f32, f32) {
    let [x, y, width, height] = element(rt, "strip-map").rect;
    let bar_width = width / 300.0;
    (x + bar_width * (bar as f32 + 0.5), y + height / 2.0)
}

fn click(rt: &mut Runtime<AppState>, (x, y): (f32, f32)) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
}

fn cursor_bar(rt: &Runtime<AppState>) -> usize {
    rt.state.open.session().cursor().bar
}

#[test]
fn a_click_scrolls_the_score_there_and_leaves_the_cursor() {
    let mut rt = runtime((1440.0, 900.0));
    assert!(rt.state.visible_bars().contains(&0));
    let at = over(&rt, 200);
    click(&mut rt, at);
    settle(&mut rt);
    let visible = rt.state.visible_bars();
    assert!(visible.contains(&200), "{visible:?}");
    assert!(visible.len() < 40, "{visible:?}");
    assert_eq!(cursor_bar(&rt), 0);
    let [x, _, width, _] = element(&rt, "strip-frame").rect;
    assert!(x <= at.0 && at.0 <= x + width, "the frame is not at {at:?}");
}

#[test]
fn dragging_scrolls_along() {
    let mut rt = runtime((1440.0, 900.0));
    let (from, to) = (over(&rt, 40), over(&rt, 260));
    rt.pointer_down(from.0, from.1);
    settle(&mut rt);
    assert!(rt.state.visible_bars().contains(&40));
    rt.pointer_move(to.0, to.1);
    settle(&mut rt);
    assert!(rt.state.visible_bars().contains(&260));
    rt.pointer_up(to.0, to.1);
    assert_eq!(cursor_bar(&rt), 0);
}

#[test]
fn a_double_click_moves_the_cursor_there() {
    let mut rt = runtime((1440.0, 900.0));
    let at = over(&rt, 150);
    click(&mut rt, at);
    rt.frame(FRAME);
    click(&mut rt, at);
    settle(&mut rt);
    assert_eq!(cursor_bar(&rt), 150);
    assert!(rt.state.visible_bars().contains(&150));
    assert!(rt.find("score-cursor").is_some());
}

#[test]
fn the_track_block_opens_the_picker_and_a_row_goes_to_its_track() {
    let mut rt = runtime((960.0, 600.0));
    rt.update(|state, tx| state.add_track(tx));
    rt.update(|state, tx| state.go_to_track(0, tx));
    settle(&mut rt);
    rt.click("track-block");
    settle(&mut rt);
    let row = element(&rt, "track-1").rect;
    assert!(
        row[0] + row[2] <= 960.0 && row[1] + row[3] <= 600.0,
        "{row:?}"
    );
    rt.click("track-1");
    settle(&mut rt);
    assert_eq!(rt.state.open.session().cursor().track, 1);
    assert!(rt.state.popup.is_none());
}

#[test]
fn the_picker_renames_in_place_and_keeps_the_song_keys_to_itself() {
    let mut rt = runtime((1440.0, 900.0));
    rt.click("track-block");
    settle(&mut rt);
    rt.click("track-rename-0");
    settle(&mut rt);
    for character in ["S", "o", "l", "o", "3"] {
        rt.key(rune::KeyEvent::from(rune::Key::Text(character.into())));
        rt.frame(FRAME);
    }
    rt.key(rune::KeyEvent::from(rune::Key::Enter));
    settle(&mut rt);
    let song = rt.state.open.document().song();
    assert_eq!(song.tracks[0].name, "Solo3");
    assert_eq!(rt.state.open.document().revision(), 1);

    rt.key(rune::KeyEvent::from(rune::Key::Escape));
    settle(&mut rt);
    assert!(rt.state.popup.is_none());
}

#[test]
fn a_typed_name_is_kept_when_the_picker_closes() {
    let mut rt = runtime((1440.0, 900.0));
    rt.click("track-block");
    settle(&mut rt);
    rt.click("track-rename-0");
    settle(&mut rt);
    for character in ["D", "u", "b"] {
        rt.key(rune::KeyEvent::from(rune::Key::Text(character.into())));
        rt.frame(FRAME);
    }
    // A press on the score, away from the picker.
    rt.pointer_down(900.0, 500.0);
    rt.pointer_up(900.0, 500.0);
    settle(&mut rt);
    assert!(rt.state.popup.is_none());
    assert_eq!(rt.state.open.document().song().tracks[0].name, "Dub");
}
