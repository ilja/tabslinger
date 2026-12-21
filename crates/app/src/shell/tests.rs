//! The frame driven headlessly: clicks, keys and timers.

use rune::{App, AppSpec, Env, Key, KeyEvent, Runtime};
use tabslinger_core::{Duration, Fraction};

use crate::app_spec;
use crate::app_state::AppState;
use crate::zoom::Zoom;

const FRAME: f64 = 1.0 / 60.0;

fn runtime(size: (f32, f32)) -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::blank,
        ..app_spec()
    };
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
fn zoom_clicks_step_the_zoom_and_the_score_follows() {
    let mut rt = runtime((1440.0, 900.0));
    let fitted = rt.find("score-page").expect("the page");
    click(&mut rt, "zoom-out");
    assert_eq!(rt.state.settings.zoom, Zoom::nearest(90));
    assert_ne!(rt.find("score-page").expect("the page").1, fitted.1);
    click(&mut rt, "zoom-reset");
    click(&mut rt, "zoom-in");
    assert_eq!(rt.state.settings.zoom, Zoom::nearest(110));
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
