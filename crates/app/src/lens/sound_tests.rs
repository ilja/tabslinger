//! Sound marks by key, button and palette, and the listening switch, with real events.

use rune::{App, Env, Key, Mods, Runtime};
use tabslinger_core::{Fraction, LensKind, TrackSound};

use super::tests::{click, click_tile, press, runtime_at, send, typed};
use crate::app_settings::Listening;
use crate::app_spec;
use crate::app_state::AppState;

/// The half note of bar 6, on string 2.
fn half_note() -> Runtime<AppState> {
    runtime_at(5, Fraction::new(1, 4), 2)
}

fn runtime_sized(size: (f32, f32)) -> Runtime<AppState> {
    let mut rt = App::new(app_spec()).headless_runtime(size, Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn sound(rt: &Runtime<AppState>, beat: usize) -> Option<TrackSound> {
    rt.state.open.document().song().tracks[0].bars[5].voices[0].beats[beat]
        .marks
        .sound
}

fn revision(rt: &Runtime<AppState>) -> u64 {
    rt.state.open.document().revision()
}

#[test]
fn c_offers_the_other_sound_and_each_choice_is_one_undo_step() {
    let mut rt = half_note();
    typed(&mut rt, "c");
    assert_eq!(rt.state.lens_kind(), Some(LensKind::Sound));
    press(&mut rt, Key::Escape);
    assert_eq!(revision(&rt), 0);

    typed(&mut rt, "c");
    press(&mut rt, Key::Enter);
    assert_eq!(sound(&rt, 1), Some(TrackSound::Distorted));
    assert_eq!(revision(&rt), 1);

    typed(&mut rt, "c");
    typed(&mut rt, "1");
    press(&mut rt, Key::Enter);
    assert_eq!(sound(&rt, 1), Some(TrackSound::Clean));

    typed(&mut rt, "c");
    typed(&mut rt, "3");
    press(&mut rt, Key::Enter);
    assert_eq!(sound(&rt, 1), None);
    assert_eq!(revision(&rt), 3);

    send(&mut rt, Key::Command('z'), Mods::CMD);
    assert_eq!(sound(&rt, 1), Some(TrackSound::Clean));
}

#[test]
fn a_sound_on_a_selection_ends_with_the_selection() {
    let mut rt = half_note();
    send(&mut rt, Key::Right, Mods::SHIFT);
    typed(&mut rt, "c");
    click(&mut rt, "choice-2");
    press(&mut rt, Key::Enter);

    assert_eq!(sound(&rt, 1), Some(TrackSound::Distorted));
    assert_eq!(sound(&rt, 2), None);
    let track = &rt.state.open.document().song().tracks[0];
    assert_eq!(track.sound_at(6, Fraction::ZERO), TrackSound::Clean);
    assert_eq!(revision(&rt), 1);
}

#[test]
fn the_palette_button_opens_the_same_choice() {
    let mut rt = half_note();
    click_tile(&mut rt, "technique-Sound…");

    assert_eq!(rt.state.lens_kind(), Some(LensKind::Sound));
}

#[test]
fn the_switch_changes_what_is_heard_and_nothing_in_the_song() {
    let mut rt = half_note();
    let heard = |rt: &Runtime<AppState>| rt.state.settings.listening;

    click(&mut rt, "transport-sound-clean");
    assert_eq!(heard(&rt), Listening::Clean);
    click(&mut rt, "transport-sound-distorted");
    assert_eq!(heard(&rt), Listening::Distorted);
    click(&mut rt, "transport-sound-written");
    assert_eq!(heard(&rt), Listening::AsWritten);
    assert_eq!(revision(&rt), 0);
    assert!(!rt.state.open.is_dirty());
    assert!(rt.state.menu_state().listening == Listening::AsWritten);
}

#[test]
fn a_narrow_window_steps_through_the_sounds_with_one_button() {
    let mut rt = runtime_sized((960.0, 600.0));
    for expected in [Listening::Clean, Listening::Distorted, Listening::AsWritten] {
        click(&mut rt, "transport-sound-step");
        assert_eq!(rt.state.settings.listening, expected);
    }
}
