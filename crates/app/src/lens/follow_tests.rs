//! A lens stays on its note through agent edits, and keys and clicks reach what they name.

use rune::{App, AppSpec, Env, Key, Runtime};
use serde_json::{Value, json};
use tabslinger_core::{
    Cursor, Dynamic, Fraction, Fret, Harmonic, LensKind, Song, long_sample_song,
};
use tabslinger_mcp::Request;

use super::tests::{click, element, press, runtime_at, settle, typed};
use crate::app_spec;
use crate::app_state::AppState;

fn agent(rt: &mut Runtime<AppState>, tool: &str, mut arguments: Value) {
    arguments["document"] = json!(rt.state.open.id().to_string());
    arguments["expected_revision"] = json!(rt.state.open.document().revision());
    let request = Request {
        v: tabslinger_mcp::WIRE_VERSION,
        tool: tool.into(),
        arguments: arguments.as_object().expect("an object").clone(),
    };
    let reply = rt.state.agent_call(request, 0.0);
    assert!(!reply.is_error, "{}", reply.result);
    rt.invalidate();
    settle(rt);
}

fn insert_first_bar(rt: &mut Runtime<AppState>) {
    agent(rt, "insert_bars", json!({"bar": 1, "count": 1}));
}

fn song(rt: &Runtime<AppState>) -> &Song {
    rt.state.open.document().song()
}

fn dynamic(rt: &Runtime<AppState>, bar: usize, beat: usize) -> Option<Dynamic> {
    song(rt).tracks[0].bars[bar].voices[0].beats[beat]
        .marks
        .dynamic
}

#[test]
fn a_text_lens_follows_its_beat_past_an_inserted_bar() {
    let mut rt = runtime_at(4, Fraction::ZERO, 1);
    rt.state.open_lens(LensKind::Text).expect("a text lens");
    rt.invalidate();
    settle(&mut rt);
    typed(&mut rt, "hello");
    insert_first_bar(&mut rt);
    press(&mut rt, Key::Enter);
    let text = |bar: usize| {
        song(&rt).tracks[0].bars[bar].voices[0].beats[0]
            .marks
            .text
            .clone()
    };
    assert_eq!(text(4), None);
    assert_eq!(
        text(5).map(|t| t.as_str().to_string()),
        Some("hello".into())
    );
}

#[test]
fn a_lens_whose_bar_an_agent_deletes_closes_and_says_so() {
    let mut rt = runtime_at(4, Fraction::ZERO, 1);
    typed(&mut rt, "d");
    agent(&mut rt, "delete_bars", json!({"bar": 5, "count": 1}));
    assert_eq!(rt.state.lens_kind(), None);
    let error = rt.state.status_error.as_ref().expect("a message");
    assert!(error.message.contains("lens closed"), "{}", error.message);
}

#[test]
fn a_pick_for_a_new_technique_survives_an_agent_edit() {
    let mut rt = runtime_at(5, Fraction::ZERO, 3);
    typed(&mut rt, "n");
    typed(&mut rt, "4");
    agent(&mut rt, "insert_bars", json!({"bar": 9, "count": 1}));
    press(&mut rt, Key::Enter);
    let beat = &song(&rt).tracks[0].bars[5].voices[0].beats[0];
    let harmonic = beat.content.notes().next().expect("a note").marks.harmonic;
    assert!(
        matches!(harmonic, Some(Harmonic::Tapped { .. })),
        "{harmonic:?}"
    );
}

#[test]
fn picking_what_the_cursor_note_has_gives_it_to_the_rest_of_the_selection() {
    let mut rt = runtime_at(1, Fraction::ZERO, 5);
    typed(&mut rt, "d");
    typed(&mut rt, "8");
    press(&mut rt, Key::Enter);
    let session = rt.state.open.session_mut();
    let (from, to) = (session.cursor_at(1, 1, None), session.cursor_at(1, 0, None));
    session.select_range(from, to);
    rt.state.refresh_score();
    settle(&mut rt);
    typed(&mut rt, "d");
    typed(&mut rt, "8");
    press(&mut rt, Key::Enter);
    assert_eq!(dynamic(&rt, 1, 0), Some(Dynamic::Fff));
    assert_eq!(dynamic(&rt, 1, 1), Some(Dynamic::Fff));
}

#[test]
fn a_lens_stays_on_screen_when_its_note_scrolls_away() {
    let spec = AppSpec {
        init: || AppState::with_song(long_sample_song(300)),
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    typed(&mut rt, "d");
    let view = element(&rt, "score-scroll").expect("the score").rect;
    let inside = |rt: &Runtime<AppState>| {
        let [_, y, width, height] = element(rt, "lens").expect("the lens").rect;
        assert!(width > 0.0 && height > 0.0, "the lens has no size");
        assert!(y >= view[1] && y + height <= view[1] + view[3], "at {y}");
        y
    };
    rt.update(|state, tx| state.scroll_to_bar(200, tx));
    for _ in 0..60 {
        settle(&mut rt);
    }
    assert!(inside(&rt) < view[1] + view[3] / 2.0, "the note is above");

    press(&mut rt, Key::Escape);
    typed(&mut rt, "d");
    let last = Cursor {
        bar: 299,
        ..rt.state.open.session().cursor()
    };
    rt.state.open.session_mut().set_cursor(last);
    rt.state.refresh_score();
    rt.update(|state, tx| state.scroll_to_bar(0, tx));
    for _ in 0..60 {
        settle(&mut rt);
    }
    assert!(inside(&rt) > view[1] + view[3] / 2.0, "the note is below");
}

#[test]
fn a_tile_after_a_fret_opens_its_lens_with_string_keys_on() {
    let mut rt = runtime_at(1, Fraction::ZERO, 5);
    rt.state
        .change_settings(|settings| settings.string_keys = true);
    typed(&mut rt, "7");
    click(&mut rt, "technique-Slide…");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Slide));
    let beat = &song(&rt).tracks[0].bars[1].voices[0].beats[0];
    assert!(
        beat.content
            .notes()
            .any(|note| note.string == 5 && note.fret == Fret::Number(7))
    );
}
