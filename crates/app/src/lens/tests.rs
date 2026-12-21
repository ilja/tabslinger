//! Lenses driven headlessly, with real key and pointer events.

use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use tabslinger_core::{Cursor, Fraction, LensKind, Note, SlideOut, encode_song, sample_song};
use tabslinger_mcp::Request;

use crate::app_spec;
use crate::app_state::AppState;

const FRAME: f64 = 1.0 / 60.0;

/// The sample with the cursor on a note: bar 6 beat 2 is the bent half note on string 2.
fn runtime_at(bar: usize, pos: Fraction, string: u8) -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::default,
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.state.open.session_mut().set_cursor(Cursor {
        track: 0,
        bar,
        voice: 0,
        pos,
        string,
    });
    rt.state.refresh_score();
    settle(&mut rt);
    rt
}

/// The quarter of bar 1 on string 5: a note without techniques that a slide can leave.
fn first_note() -> Runtime<AppState> {
    runtime_at(0, Fraction::ZERO, 5)
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..4 {
        rt.frame(FRAME);
    }
}

fn send(rt: &mut Runtime<AppState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn press(rt: &mut Runtime<AppState>, key: Key) {
    send(rt, key, Mods::NONE);
}

fn typed(rt: &mut Runtime<AppState>, text: &str) {
    press(rt, Key::Text(text.into()));
}

fn element(rt: &Runtime<AppState>, key: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)
}

/// The lens's pointer sits under the middle of the note's column.
fn assert_points_at(rt: &Runtime<AppState>, anchor: [f32; 4]) {
    let [x, _, width, _] = element(rt, "lens-arrow").expect("the pointer").rect;
    let off = (x + width / 2.0) - (anchor[0] + anchor[2] / 2.0);
    assert!(off.abs() < 1.5, "the pointer is {off} off the note");
}

fn click_at(rt: &mut Runtime<AppState>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn click(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    click_at(rt, x, y);
}

fn note(rt: &Runtime<AppState>, bar: usize, beat: usize) -> Note {
    let bar = &rt.state.open.document().song().tracks[0].bars[bar];
    bar.voices[0].beats[beat]
        .content
        .notes()
        .next()
        .expect("a note")
}

fn agent(
    rt: &mut Runtime<AppState>,
    tool: &str,
    arguments: serde_json::Value,
) -> serde_json::Value {
    let revision = rt.state.open.document().revision();
    let mut arguments = arguments.as_object().cloned().unwrap_or_default();
    if tool != "get_bars" {
        arguments.insert("document".into(), "d1".into());
        arguments.insert("expected_revision".into(), revision.into());
    }
    let request = Request {
        v: tabslinger_mcp::WIRE_VERSION,
        tool: tool.into(),
        arguments,
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
    // The state changed outside a handler, as the agent link's update does.
    rt.invalidate();
    settle(rt);
    reply.result
}

#[test]
fn a_lens_opens_beside_the_note_and_keeps_the_song_until_applied() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide));
    let panel = element(&rt, "lens").expect("the lens").rect;
    let anchor = element(&rt, "score-lens-anchor").expect("the note").rect;
    let below = panel[1] - (anchor[1] + anchor[3]);
    assert!((below - 9.0).abs() < 1.0, "{panel:?} {anchor:?}");
    assert_points_at(&rt, anchor);
    assert!(!rt.state.draft_commands().is_empty());

    typed(&mut rt, "2");
    assert_eq!(rt.state.open.document().revision(), 0);
    assert_eq!(note(&rt, 0, 0).marks.slide_out, None);
    let saved = encode_song(rt.state.open.document().song());
    assert_eq!(saved, encode_song(&sample_song()));
}

#[test]
fn the_lens_follows_a_zoomed_and_scrolled_score() {
    let mut rt = first_note();
    rt.state.set_zoom(crate::zoom::Zoom::nearest(200));
    rt.invalidate();
    settle(&mut rt);
    typed(&mut rt, "s");
    for _ in 0..90 {
        rt.frame(FRAME);
    }
    let anchor = element(&rt, "score-lens-anchor").expect("the note").rect;
    assert_points_at(&rt, anchor);
}

#[test]
fn applying_is_one_step_that_undo_takes_back() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    typed(&mut rt, "2");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 0, 0).marks.slide_out, Some(SlideOut::Legato));
    let history = rt.state.open.document().history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].label, "Slide");
    send(&mut rt, Key::Command('z'), Mods::CMD);
    assert_eq!(note(&rt, 0, 0).marks.slide_out, None);
}

#[test]
fn escape_leaves_the_song_as_it_was() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    typed(&mut rt, "2");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.lens_kind(), None);
    assert!(element(&rt, "lens").is_none());
    assert_eq!(rt.state.open.document().revision(), 0);
    assert!(rt.state.draft_commands().is_empty());
}

#[test]
fn an_unchanged_draft_makes_no_step() {
    // The eighth of bar 2 has a legato slide.
    let mut rt = runtime_at(1, Fraction::new(1, 2), 3);
    typed(&mut rt, "s");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn delete_removes_the_slide() {
    let mut rt = runtime_at(1, Fraction::new(1, 2), 3);
    typed(&mut rt, "s");
    press(&mut rt, Key::Delete);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 1, 1).marks.slide_out, None);
    assert_eq!(rt.state.open.document().revision(), 1);
}

#[test]
fn the_lens_takes_the_keys_from_the_song() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    typed(&mut rt, "7");
    press(&mut rt, Key::Right);
    typed(&mut rt, "p");
    assert_eq!(rt.state.open.document().revision(), 0);
    assert_eq!(rt.state.open.session().cursor().pos, Fraction::ZERO);
}

#[test]
fn a_press_on_the_score_or_beside_it_applies() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    let panel = element(&rt, "lens").expect("the lens").rect;
    click_at(&mut rt, panel[0] + 4.0, panel[1] + 4.0);
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide), "on the panel");

    let page = element(&rt, "score-page").expect("the page").rect;
    click_at(&mut rt, page[0] + 10.0, page[1] + page[3] - 20.0);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 0, 0).marks.slide_out, Some(SlideOut::Shift));
}

#[test]
fn a_tile_click_picks_and_the_close_button_cancels() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    click(&mut rt, "slide-4");
    let choice = element(&rt, "slide-4").expect("the tile");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide), "{choice:?}");
    click(&mut rt, "lens-close");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn another_lens_key_applies_and_moves_on() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    typed(&mut rt, "g");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(rt.state.open.document().revision(), 1);
    let error = rt.state.status_error.as_ref().expect("a message");
    assert_eq!(error.message, "Grace notes is not available yet");
}

#[test]
fn an_agent_edit_keeps_the_lens_and_one_that_removes_the_note_closes_it() {
    let mut rt = first_note();
    typed(&mut rt, "s");
    typed(&mut rt, "2");
    let seen = agent(&mut rt, "get_bars", serde_json::json!({"from": 1, "to": 1}));
    let text = seen["text"].as_str().expect("bars as text");
    assert!(text.contains("pos 0 length 1/8 notes 5:9\n"), "{text}");

    let elsewhere = serde_json::json!({"bar": 2, "pos": "0", "string": 2, "fret": 3});
    agent(&mut rt, "set_note", elsewhere);
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide));

    agent(
        &mut rt,
        "delete_note",
        serde_json::json!({"bar": 1, "pos": "0", "string": 5}),
    );
    assert_eq!(rt.state.lens_kind(), None);
    assert!(element(&rt, "lens").is_none());
}

#[test]
fn a_press_on_the_desk_or_the_palette_applies_too() {
    for key in ["score-scroll", "palette"] {
        let mut rt = first_note();
        typed(&mut rt, "s");
        let area = element(&rt, key).expect("the area").rect;
        click_at(&mut rt, area[0] + 3.0, area[1] + area[3] / 2.0);
        assert_eq!(rt.state.lens_kind(), None, "{key}");
        assert_eq!(rt.state.open.document().revision(), 1, "{key}");
    }
}
