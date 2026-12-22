//! Lenses driven headlessly, with real key and pointer events.

use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use tabslinger_core::Pending;
use tabslinger_core::{
    BendCurve, Cursor, CurvePoint, Fraction, FretNumber, Harmonic, LensKind, Note, SlideOut, Song,
    WhammyCurve, draft_song, encode_song, sample_song,
};
use tabslinger_mcp::Request;

use crate::app_spec;
use crate::app_state::AppState;

const FRAME: f64 = 1.0 / 60.0;

/// The sample with the cursor on a note: bar 6 beat 2 is the bent half note on string 2.
pub(super) fn runtime_at(bar: usize, pos: Fraction, string: u8) -> Runtime<AppState> {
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

/// The first eighth of bar 5: a note that a slide can lead to the next one from.
pub(super) fn slide_note() -> Runtime<AppState> {
    runtime_at(4, Fraction::ZERO, 5)
}

pub(super) fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..4 {
        rt.frame(FRAME);
    }
}

pub(super) fn send(rt: &mut Runtime<AppState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

pub(super) fn press(rt: &mut Runtime<AppState>, key: Key) {
    send(rt, key, Mods::NONE);
}

pub(super) fn typed(rt: &mut Runtime<AppState>, text: &str) {
    press(rt, Key::Text(text.into()));
}

pub(super) fn element(rt: &Runtime<AppState>, key: &str) -> Option<ElementInfo> {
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

pub(super) fn click_at(rt: &mut Runtime<AppState>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

pub(super) fn click(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    click_at(rt, x, y);
}

/// The marks stand at the foot of the palette, which scrolls.
pub(super) fn click_tile(rt: &mut Runtime<AppState>, key: &str) {
    let [x, y, width, height] = element(rt, "technique-list").expect("the palette").rect;
    rt.wheel_xy(x + width / 2.0, y + height / 2.0, 0.0, -2000.0);
    for frame in 0..60 {
        rt.frame(10.0 + f64::from(frame) / 60.0);
    }
    click(rt, key);
}

pub(super) fn note(rt: &Runtime<AppState>, bar: usize, beat: usize) -> Note {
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
    let mut rt = slide_note();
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
    assert_eq!(note(&rt, 4, 0).marks.slide_out, None);
    let saved = encode_song(rt.state.open.document().song());
    assert_eq!(saved, encode_song(&sample_song()));
}

#[test]
fn the_lens_follows_a_zoomed_and_scrolled_score() {
    let mut rt = slide_note();
    rt.update(|state, tx| state.set_zoom(crate::zoom::Zoom::nearest(200), tx));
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
    let mut rt = slide_note();
    typed(&mut rt, "s");
    typed(&mut rt, "2");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 4, 0).marks.slide_out, Some(SlideOut::Legato));
    let history = rt.state.open.document().history();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].label, "Slide");
    send(&mut rt, Key::Command('z'), Mods::CMD);
    assert_eq!(note(&rt, 4, 0).marks.slide_out, None);
}

#[test]
fn escape_leaves_the_song_as_it_was() {
    let mut rt = slide_note();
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
    let mut rt = slide_note();
    typed(&mut rt, "s");
    typed(&mut rt, "7");
    press(&mut rt, Key::Right);
    typed(&mut rt, "p");
    assert_eq!(rt.state.open.document().revision(), 0);
    assert_eq!(rt.state.open.session().cursor().pos, Fraction::ZERO);
}

#[test]
fn a_press_on_the_score_or_beside_it_applies() {
    let mut rt = slide_note();
    typed(&mut rt, "s");
    typed(&mut rt, "1");
    let panel = element(&rt, "lens").expect("the lens").rect;
    click_at(&mut rt, panel[0] + 4.0, panel[1] + 4.0);
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide), "on the panel");

    let page = element(&rt, "score-page").expect("the page").rect;
    click_at(&mut rt, page[0] + 10.0, page[1] + page[3] - 20.0);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 4, 0).marks.slide_out, Some(SlideOut::Shift));
}

#[test]
fn a_tile_click_picks_and_the_close_button_cancels() {
    let mut rt = slide_note();
    typed(&mut rt, "s");
    click(&mut rt, "slide-4");
    let choice = element(&rt, "slide-4").expect("the tile");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide), "{choice:?}");
    click(&mut rt, "lens-close");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(rt.state.open.document().revision(), 0);
}

#[test]
fn another_lens_key_applies_a_changed_draft_and_moves_on() {
    let mut rt = slide_note();
    typed(&mut rt, "s");
    typed(&mut rt, "2");
    typed(&mut rt, "g");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Grace));
    assert_eq!(rt.state.open.document().revision(), 1);
}

#[test]
fn an_untouched_new_draft_makes_no_step_when_left() {
    for leave in ["press beside", "another lens key", "another track"] {
        let mut rt = slide_note();
        if leave == "another track" {
            agent(&mut rt, "add_track", serde_json::json!({"name": "Two"}));
        }
        let before = rt.state.open.document().revision();
        typed(&mut rt, "s");
        match leave {
            "press beside" => {
                let page = element(&rt, "score-page").expect("the page").rect;
                click_at(&mut rt, page[0] + 10.0, page[1] + page[3] - 20.0);
            }
            "another lens key" => typed(&mut rt, "g"),
            _ => send(&mut rt, Key::Down, Mods::CMD | Mods::SHIFT),
        }
        assert_ne!(rt.state.lens_kind(), Some(LensKind::Slide), "{leave}");
        assert_eq!(rt.state.open.document().revision(), before, "{leave}");
    }
}

#[test]
fn enter_applies_an_untouched_new_draft() {
    let mut rt = slide_note();
    typed(&mut rt, "s");
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.open.document().revision(), 1);
}

#[test]
fn an_agent_edit_keeps_the_lens_and_one_that_removes_the_note_closes_it() {
    let mut rt = slide_note();
    typed(&mut rt, "s");
    typed(&mut rt, "2");
    let seen = agent(
        &mut rt,
        "get_bars",
        serde_json::json!({"first_bar": 5, "last_bar": 5}),
    );
    let text = seen["text"].as_str().expect("bars as text");
    assert!(text.contains("pos 0 length 1/8 notes 5:7"), "{text}");

    let elsewhere = serde_json::json!({"bar": 2, "pos": "0", "string": 2, "fret": 3});
    agent(&mut rt, "set_note", elsewhere);
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide));

    agent(
        &mut rt,
        "delete_note",
        serde_json::json!({"bar": 5, "pos": "0", "string": 5}),
    );
    assert_eq!(rt.state.lens_kind(), None);
    assert!(element(&rt, "lens").is_none());
}

#[test]
fn a_press_on_the_desk_or_the_palette_applies_too() {
    for key in ["score-scroll", "palette"] {
        let mut rt = slide_note();
        typed(&mut rt, "s");
        typed(&mut rt, "1");
        let area = element(&rt, key).expect("the area").rect;
        click_at(&mut rt, area[0] + 3.0, area[1] + area[3] / 2.0);
        assert_eq!(rt.state.lens_kind(), None, "{key}");
        assert_eq!(rt.state.open.document().revision(), 1, "{key}");
    }
}

/// The bent half note of bar 6.
fn bent_note() -> Runtime<AppState> {
    runtime_at(5, Fraction::new(1, 4), 2)
}

fn bend_of(song: &Song) -> Vec<(u8, i8)> {
    let beat = &song.tracks[0].bars[5].voices[0].beats[1];
    let note = beat.content.notes().next().expect("a note");
    shape(note.marks.bend.expect("a bend").points())
}

fn shape(points: &[CurvePoint]) -> Vec<(u8, i8)> {
    points
        .iter()
        .map(|point| (point.time, point.quarter_tones))
        .collect()
}

/// The points the open lens's draft would put on the note.
fn drafted_bend(rt: &Runtime<AppState>) -> Vec<(u8, i8)> {
    let song = draft_song(rt.state.open.document().song(), &rt.state.draft_commands());
    bend_of(&song)
}

fn drag_from(rt: &mut Runtime<AppState>, (x, y): (f32, f32), (dx, dy): (f32, f32)) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    settle(rt);
    rt.pointer_move(x + dx / 2.0, y + dy / 2.0);
    settle(rt);
    rt.pointer_move(x + dx, y + dy);
    settle(rt);
    rt.pointer_up(x + dx, y + dy);
    settle(rt);
}

/// A time step is 24 points wide and a quarter tone 14 high.
const STEP: f32 = 24.0;
const QUARTER: f32 = 14.0;

#[test]
fn dragging_a_bend_point_snaps_it_to_the_grid() {
    let mut rt = bent_note();
    typed(&mut rt, "b");
    let point = rt.find("curve-point-2").expect("the end of the hold");
    drag_from(&mut rt, point, (-STEP - 4.0, -QUARTER - 3.0));
    assert_eq!(drafted_bend(&rt), [(0, 0), (4, 4), (7, 5), (12, 0)]);
    assert_eq!(rt.state.open.document().revision(), 0);
    assert!(element(&rt, "preset-edited").is_some());

    press(&mut rt, Key::Enter);
    assert_eq!(
        bend_of(rt.state.open.document().song()),
        [(0, 0), (4, 4), (7, 5), (12, 0)]
    );
    assert_eq!(rt.state.open.document().history().len(), 1);
    send(&mut rt, Key::Command('z'), Mods::CMD);
    assert_eq!(
        bend_of(rt.state.open.document().song()),
        [(0, 0), (4, 4), (8, 4), (12, 0)]
    );
}

#[test]
fn the_value_chip_shows_while_a_point_is_held() {
    let mut rt = bent_note();
    typed(&mut rt, "b");
    assert!(element(&rt, "curve-chip").is_none());
    let (x, y) = rt.find("curve-point-1").expect("a point");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    settle(&mut rt);
    assert!(element(&rt, "curve-chip").is_some());
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(element(&rt, "curve-chip").is_none());
    assert_eq!(drafted_bend(&rt), [(0, 0), (4, 4), (8, 4), (12, 0)]);
}

#[test]
fn a_press_on_the_line_adds_a_point_and_delete_takes_it_away() {
    let mut rt = bent_note();
    typed(&mut rt, "b");
    let (x, y) = rt.find("curve-point-1").expect("the start of the hold");
    click_at(&mut rt, x + 2.0 * STEP, y);
    assert_eq!(drafted_bend(&rt), [(0, 0), (4, 4), (6, 4), (8, 4), (12, 0)]);
    press(&mut rt, Key::Down);
    assert_eq!(drafted_bend(&rt)[2], (6, 3));
    press(&mut rt, Key::Delete);
    assert_eq!(drafted_bend(&rt), [(0, 0), (4, 4), (8, 4), (12, 0)]);
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Bend));
}

#[test]
fn a_bar_under_the_graph_moves_its_stretch() {
    let mut rt = bent_note();
    typed(&mut rt, "b");
    let [x, y, _, height] = element(&rt, "curve-strip").expect("the strip").rect;
    // The hold runs from step 4 to step 8, and the graph's time 0 is 36 points in.
    let hold = (x + 36.0 + 6.0 * STEP, y + height / 2.0);
    drag_from(&mut rt, hold, (2.0 * STEP, 0.0));
    assert_eq!(drafted_bend(&rt), [(0, 0), (6, 4), (10, 4), (12, 0)]);
    send(&mut rt, Key::Left, Mods::SHIFT);
    assert_eq!(drafted_bend(&rt), [(0, 0), (5, 4), (9, 4), (12, 0)]);
}

#[test]
fn tab_and_arrows_edit_points_without_the_pointer() {
    let mut rt = bent_note();
    typed(&mut rt, "b");
    press(&mut rt, Key::Tab);
    press(&mut rt, Key::Up);
    assert_eq!(drafted_bend(&rt), [(0, 0), (4, 4), (8, 4), (12, 1)]);
    send(&mut rt, Key::Tab, Mods::SHIFT);
    press(&mut rt, Key::Left);
    assert_eq!(drafted_bend(&rt), [(0, 0), (4, 4), (7, 4), (12, 1)]);
}

#[test]
fn presets_answer_to_keys_and_clicks_and_escape_drops_them() {
    let mut rt = bent_note();
    typed(&mut rt, "b");
    typed(&mut rt, "1");
    assert_eq!(drafted_bend(&rt), [(0, 0), (6, 4), (12, 4)]);
    click(&mut rt, "preset-4");
    assert_eq!(drafted_bend(&rt), [(0, 4), (12, 4)]);
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.open.document().revision(), 0);
    assert_eq!(rt.state.open.document().song(), &sample_song());
}

#[test]
fn a_new_bend_applies_with_its_own_key() {
    let mut rt = slide_note();
    typed(&mut rt, "b");
    typed(&mut rt, "b");
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(note(&rt, 4, 0).marks.bend, Some(BendCurve::full()));
}

#[test]
fn the_title_switches_to_the_whammy_bar() {
    let mut rt = slide_note();
    typed(&mut rt, "b");
    click(&mut rt, "curve-tab-Whammy");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Whammy));
    typed(&mut rt, "2");
    press(&mut rt, Key::Enter);
    let beat = &rt.state.open.document().song().tracks[0].bars[4].voices[0].beats[0];
    assert_eq!(beat.marks.whammy, Some(WhammyCurve::dive()));
    assert_eq!(note(&rt, 4, 0).marks.bend, None, "the unused bend");
}

#[test]
fn a_dead_note_gets_no_bend_lens_and_says_why() {
    let mut rt = runtime_at(4, Fraction::new(3, 8), 5);
    typed(&mut rt, "b");
    assert_eq!(rt.state.lens_kind(), None);
    let error = rt.state.status_error.as_ref().expect("a message");
    assert_eq!(error.message, "A dead note takes no bend");
}

#[test]
fn a_harmonic_is_picked_and_its_touch_fret_stepped() {
    let mut rt = bent_note();
    typed(&mut rt, "n");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Harmonic));
    click(&mut rt, "harmonic-4");
    click(&mut rt, "tapped-down");
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Enter);
    let beat = &rt.state.open.document().song().tracks[0].bars[5].voices[0].beats[1];
    let marks = beat.content.notes().next().expect("a note").marks;
    assert_eq!(
        marks.harmonic,
        Some(Harmonic::Tapped {
            fret: FretNumber::new(20).expect("a fret")
        })
    );
}

#[test]
fn a_selection_gets_the_technique_on_every_note_as_one_step() {
    let mut rt = runtime_at(1, Fraction::ZERO, 5);
    send(&mut rt, Key::Right, Mods::SHIFT);
    typed(&mut rt, "n");
    typed(&mut rt, "1");
    press(&mut rt, Key::Enter);
    let beats = &rt.state.open.document().song().tracks[0].bars[1].voices[0].beats;
    let harmonics = beats[..2]
        .iter()
        .flat_map(|beat| beat.content.notes())
        .filter(|note| note.marks.harmonic == Some(Harmonic::Natural))
        .count();
    assert_eq!(harmonics, 5);
    assert_eq!(rt.state.open.document().history().len(), 1);
}

#[test]
fn a_new_song_applies_the_draft_first_and_asks_about_it() {
    let spec = AppSpec {
        init: AppState::default,
        ..app_spec()
    };
    let app = App::new(spec);
    let handle = app.handle();
    let mut rt = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    // The cursor starts on string 1; the first note is on string 5.
    for _ in 0..4 {
        press(&mut rt, Key::Down);
    }
    typed(&mut rt, "s");
    typed(&mut rt, "3");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide));
    assert!(!rt.state.open.is_dirty());

    handle.update(|state, tx| state.request(Pending::NewSong, tx));
    settle(&mut rt);
    assert_eq!(rt.state.lens_kind(), None);
    assert_eq!(rt.state.open.document().history().len(), 1);
    assert!(rt.state.files.guard.is_asking());
}

#[test]
fn a_dialog_covers_the_lens_and_leaves_its_draft() {
    let mut rt = slide_note();
    typed(&mut rt, "s");
    rt.state.show_song_settings();
    rt.invalidate();
    settle(&mut rt);
    assert!(element(&rt, "lens").is_none());
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide));
}
