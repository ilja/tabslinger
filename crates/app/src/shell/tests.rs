//! The frame driven headlessly: clicks, keys and timers.

use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Runtime};
use tabslinger_core::{Duration, Fraction, Note, long_sample_song};

use crate::app_spec;
use crate::app_state::AppState;
use crate::zoom::Zoom;

const FRAME: f64 = 1.0 / 60.0;

fn runtime(size: (f32, f32)) -> Runtime<AppState> {
    runtime_with(size, AppState::blank)
}

fn runtime_with(size: (f32, f32), init: fn() -> AppState) -> Runtime<AppState> {
    let spec = AppSpec { init, ..app_spec() };
    let mut rt = App::new(spec).headless_runtime(size, Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<AppState>, text: &str) {
    rt.key(KeyEvent::from(Key::Text(text.into())));
    rt.frame(FRAME);
}

fn click(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(FRAME);
}

fn first_duration(rt: &Runtime<AppState>) -> Duration {
    rt.state.open.document().song().tracks[0].bars[0].voices[0].beats[0].duration
}

#[test]
fn clicking_a_note_length_changes_the_cursor_beat_and_keeps_the_keys_with_the_score() {
    let mut rt = runtime((1440.0, 900.0));
    press(&mut rt, "3");
    click(&mut rt, "length-4");
    assert_eq!(first_duration(&rt), Duration::plain(8));
    assert!(!rt.has_focus());
    click(&mut rt, "dot");
    assert_eq!(
        first_duration(&rt).length(),
        Fraction::new(3, 16),
        "a dotted eighth"
    );
}

#[test]
fn clicking_a_palette_tile_presses_its_key() {
    let mut rt = runtime((1440.0, 900.0));
    press(&mut rt, "3");
    click(&mut rt, "technique-Palm mute");
    assert!(first_note(&rt).marks.palm_mute);
    assert!(!rt.has_focus());
    click(&mut rt, "technique-Palm mute");
    assert!(!first_note(&rt).marks.palm_mute);
}

#[test]
fn a_tile_that_cannot_apply_is_disabled_and_says_why() {
    let mut rt = runtime((1440.0, 900.0));
    press(&mut rt, "3");
    let tile = element(&rt, "technique-Hammer / pull");
    assert!(tile.disabled);
    assert_eq!(tile.help.as_deref(), Some("No next note on this string"));
    click(&mut rt, "technique-Hammer / pull");
    assert_eq!(rt.state.open.document().revision(), 1);
    assert!(!element(&rt, "technique-Palm mute").disabled);
}

fn first_note(rt: &Runtime<AppState>) -> Note {
    let bar = &rt.state.open.document().song().tracks[0].bars[0];
    bar.voices[0].beats[0]
        .content
        .notes()
        .next()
        .expect("a note")
}

fn element(rt: &Runtime<AppState>, key: &str) -> ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("no element {key}"))
}

#[test]
fn zoom_clicks_step_the_zoom_and_the_score_follows() {
    let mut rt = runtime((1440.0, 900.0));
    let fitted = rect_of(&rt, "score-content")[3];
    click(&mut rt, "zoom-out");
    assert_eq!(rt.state.settings.zoom, Zoom::nearest(90));
    assert!(rect_of(&rt, "score-content")[3] < fitted);
    click(&mut rt, "zoom-reset");
    click(&mut rt, "zoom-in");
    assert_eq!(rt.state.settings.zoom, Zoom::nearest(110));
}

#[test]
fn a_zoom_moves_the_paper_and_its_notes_in_one_step() {
    let mut rt = runtime((1440.0, 900.0));
    click(&mut rt, "zoom-out");
    let at_once = ["score-page", "score-systems"].map(|key| rect_of(&rt, key));
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
    let settled = ["score-page", "score-systems"].map(|key| rect_of(&rt, key));
    assert_eq!(at_once, settled);
}

#[test]
fn metronome_and_count_in_stand_side_by_side() {
    let rt = runtime((1440.0, 900.0));
    let [x, _, width, _] = rect_of(&rt, "transport-metronome");
    let gap = rect_of(&rt, "transport-count-in")[0] - (x + width);
    assert!((0.0..=tabslinger_ui::SPACE_4).contains(&gap), "{gap}");
}

#[test]
fn a_failed_key_shows_its_error_until_the_next_key_or_four_seconds() {
    let mut rt = runtime((1440.0, 900.0));
    press(&mut rt, "3");
    assert!(rt.find("status-error").is_none());
    press(&mut rt, "t");
    let message = &rt.state.status_error.as_ref().expect("an error").message;
    assert!(message.starts_with("Nothing to tie from"), "{message}");
    assert!(rt.find("status-error").is_some());

    rt.frame(3.0);
    assert!(rt.find("status-error").is_some());
    rt.frame(1.5);
    rt.frame(FRAME);
    assert!(rt.find("status-error").is_none());

    press(&mut rt, "t");
    assert!(rt.find("status-error").is_some());
    press(&mut rt, "x");
    assert!(rt.find("status-error").is_none());
}

#[test]
fn the_frame_fits_the_smallest_window() {
    let rt = runtime((960.0, 600.0));
    let right_edge = |key: &str| {
        let element = rt
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("no element {key}"));
        element.rect[0] + element.rect[2]
    };
    assert!(right_edge("double") <= 960.0);
    assert!(right_edge("zoom-in") <= 960.0);
}

fn rect_of(rt: &Runtime<AppState>, key: &str) -> [f32; 4] {
    element(rt, key).rect
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..90 {
        rt.frame(FRAME);
    }
}

#[test]
fn a_zoomed_score_follows_the_cursor_sideways() {
    let mut rt = runtime_with((1440.0, 900.0), AppState::default);
    rt.update(|state, tx| state.set_zoom(Zoom::nearest(200), tx));
    settle(&mut rt);

    for key in [Key::Right, Key::Left] {
        for step in 0..30 {
            rt.key(KeyEvent::from(key.clone()));
            settle(&mut rt);
            let [left, _, width, _] = rect_of(&rt, "score-scroll");
            let (x, _) = rt.find("score-cursor").expect("the cursor");
            assert!(
                x >= left && x <= left + width,
                "{key:?} {step}: cursor at {x}, viewport {left}..{}",
                left + width
            );
        }
    }
}

#[test]
fn the_top_bar_names_a_song_without_a_title() {
    let rt = runtime((1440.0, 900.0));
    let [_, top, _, height] = rect_of(&rt, "top-bar");
    let named = rt.elements().into_iter().any(|element| {
        element.text.as_deref() == Some("Untitled") && element.rect[1] < top + height
    });
    assert!(named);
}

#[test]
fn a_short_song_fills_the_viewport_with_paper_and_a_longer_one_keeps_desk_below() {
    let mut rt = runtime((1440.0, 900.0));
    settle(&mut rt);
    let viewport = rect_of(&rt, "score-scroll");
    let page = rect_of(&rt, "score-page");
    let desk = rect_of(&rt, "score-desk");
    assert!(
        (page[1] + page[3] - viewport[1] - viewport[3]).abs() < 1.0,
        "page {page:?}, viewport {viewport:?}"
    );
    assert!((desk[3] - viewport[3]).abs() < 1.0, "no scroll: {desk:?}");

    let mut rt = runtime_with((1440.0, 900.0), || {
        AppState::with_song(long_sample_song(40))
    });
    settle(&mut rt);
    let page = rect_of(&rt, "score-page");
    let desk = rect_of(&rt, "score-desk");
    assert!(page[3] > viewport[3], "{page:?}");
    let below = desk[1] + desk[3] - page[1] - page[3];
    assert!((below - tabslinger_ui::SPACE_12).abs() < 1.0, "{below}");
}
