//! The section strip, driven with the pointer.

use rune::{App, AppSpec, Cursor, ElementInfo, Env, Runtime};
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

fn drag(rt: &mut Runtime<AppState>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.frame(FRAME);
    for step in 1..=10 {
        let part = step as f32 / 10.0;
        rt.pointer_move(from.0 + (to.0 - from.0) * part, from.1);
        rt.frame(FRAME);
    }
    rt.pointer_up(to.0, to.1);
    settle(rt);
}

/// The strip's point at the boundary before bar `bar`.
fn edge(rt: &Runtime<AppState>, bar: usize) -> (f32, f32) {
    let (x, y) = over(rt, bar);
    (x - element(rt, "strip-map").rect[2] / 600.0, y)
}

#[test]
fn a_click_moves_nothing() {
    let mut rt = runtime((1440.0, 900.0));
    let window = rt.state.window_bars();
    for bar in [200, window.start + 2] {
        let at = over(&rt, bar);
        click(&mut rt, at);
        settle(&mut rt);
        rt.frame(1.0);
        assert_eq!(rt.state.score_scroll, 0.0);
        assert_eq!(
            (rt.state.window_bars(), cursor_bar(&rt)),
            (window.clone(), 0)
        );
    }
}

#[test]
fn the_window_is_dragged_with_the_score_and_keeps_its_size() {
    let mut rt = runtime((1440.0, 900.0));
    let window = rt.state.window_bars();
    assert_eq!(window, rt.state.visible_bars());
    let (from, to) = (over(&rt, 2), over(&rt, 202));
    drag(&mut rt, from, to);
    let moved = rt.state.window_bars();
    assert_eq!(moved, window.start + 200..window.end + 200);
    assert!(rt.state.visible_bars().contains(&moved.start));
    assert_eq!(cursor_bar(&rt), 0);
    let [x, _, width, _] = element(&rt, "strip-frame").rect;
    assert!(x <= to.0 && to.0 <= x + width);
}

/// The middle of the cursor's mark.
fn mark(rt: &Runtime<AppState>) -> (f32, f32) {
    let [x, y, width, height] = element(rt, "strip-cursor").rect;
    (x + width / 2.0, y + height / 2.0)
}

#[test]
fn the_cursor_mark_moves_alone_until_it_is_let_go_out_of_sight() {
    let mut rt = runtime((1440.0, 900.0));
    let window = rt.state.window_bars();
    let inside = over(&rt, 8);
    let from = mark(&rt);
    drag(&mut rt, from, (inside.0, from.1));
    assert!((8..=9).contains(&cursor_bar(&rt)));
    assert_eq!(
        (rt.state.window_bars(), rt.state.score_scroll),
        (window.clone(), 0.0)
    );

    let from = mark(&rt);
    let to = over(&rt, 150);
    rt.pointer_down(from.0, from.1);
    rt.frame(FRAME);
    rt.pointer_move(to.0, to.1);
    settle(&mut rt);
    assert!((150..=151).contains(&cursor_bar(&rt)));
    assert_eq!(
        (rt.state.window_bars(), rt.state.score_scroll),
        (window, 0.0)
    );
    rt.pointer_up(to.0, to.1);
    settle(&mut rt);
    assert!(rt.state.visible_bars().contains(&cursor_bar(&rt)));
}

#[test]
fn a_mark_on_the_edge_of_the_window_is_taken_and_not_the_edge() {
    let mut rt = runtime((1440.0, 900.0));
    let window = rt.state.window_bars();
    let (from, to) = (mark(&rt), over(&rt, 6));
    drag(&mut rt, (from.0 + 3.0, from.1), to);
    assert_eq!(rt.state.window_bars(), window);
    assert!(cursor_bar(&rt) >= 6);
}

#[test]
fn the_pointer_shows_what_it_can_take_and_that_it_has_it() {
    let mut rt = runtime((1440.0, 900.0));
    let window = rt.state.window_bars();
    let middle = over(&rt, window.len() / 2);
    let end = edge(&rt, window.end);
    let outside = over(&rt, 200);
    let mark = mark(&rt);
    let mut shape = |(x, y): (f32, f32)| {
        rt.pointer_move(x, y);
        rt.frame(FRAME);
        rt.cursor()
    };
    assert_eq!(shape(middle), Cursor::Grab);
    assert_eq!(shape(end), Cursor::ResizeEw);
    assert_eq!(shape(mark), Cursor::Grab);
    assert_eq!(shape(outside), Cursor::Default);

    for (from, held) in [
        (middle, Cursor::Grabbing),
        (end, Cursor::ResizeEw),
        (mark, Cursor::Grabbing),
    ] {
        rt.pointer_move(from.0, from.1);
        rt.pointer_down(from.0, from.1);
        rt.frame(FRAME);
        assert_eq!(rt.cursor(), held, "pressed");
        rt.pointer_move(from.0 + 3.0, from.1 + 60.0);
        rt.frame(FRAME);
        assert_eq!(rt.cursor(), held, "dragged off the strip");
        rt.pointer_up(from.0, from.1);
        settle(&mut rt);
    }
}

#[test]
fn an_edge_sizes_the_window_and_scrolling_takes_it_along() {
    let mut rt = runtime((1440.0, 900.0));
    let end = rt.state.window_bars().end;
    // The lit notes are those in the window, not those that the score shows.
    let lit_in_frame = |rt: &Runtime<AppState>| {
        let (lit, frame) = (element(rt, "strip-lit"), element(rt, "strip-frame"));
        assert!((lit.rect[0] - frame.rect[0]).abs() < 0.1);
        assert!((lit.rect[2] - frame.rect[2]).abs() < 0.1);
    };
    let (from, to) = (edge(&rt, end), edge(&rt, 30));
    drag(&mut rt, from, to);
    assert_eq!(rt.state.window_bars(), 0..30);
    lit_in_frame(&rt);
    let (from, to) = (edge(&rt, 30), edge(&rt, 3));
    drag(&mut rt, from, to);
    assert_eq!(rt.state.window_bars(), 0..3);
    lit_in_frame(&rt);
    rt.update(|state, tx| state.scroll_to_bar(100, tx));
    settle(&mut rt);
    let visible = rt.state.visible_bars();
    assert_eq!(rt.state.window_bars(), visible.start..visible.start + 3);
}

#[test]
fn loop_holds_the_window_while_the_score_scrolls() {
    let mut rt = runtime((1440.0, 900.0));
    let window = rt.state.window_bars();
    rt.update(|state, _| state.toggle_loop());
    rt.update(|state, tx| state.scroll_to_bar(100, tx));
    settle(&mut rt);
    assert_eq!(rt.state.window_bars(), window);
    rt.update(|state, _| state.loop_whole_song());
    assert_eq!(rt.state.window_bars(), 0..300);
}

#[test]
fn a_loop_that_was_on_at_launch_holds_the_window_when_the_user_scrolls() {
    let mut rt = runtime((1440.0, 900.0));
    rt.update(|state, _| state.settings.looping = true);
    settle(&mut rt);
    let window = rt.state.window_bars();
    let [x, y, width, height] = element(&rt, "score-scroll").rect;
    rt.wheel(x + width / 2.0, y + height / 2.0, -3000.0);
    settle(&mut rt);
    assert!(rt.state.score_scroll > 500.0, "{}", rt.state.score_scroll);
    assert_eq!(rt.state.window_bars(), window);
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
