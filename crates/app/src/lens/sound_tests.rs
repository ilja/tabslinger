//! Sound marks by key, button and palette, and the listening choice of the Play menu, with real events.

use rune::{Key, Mods, Runtime};
use tabslinger_core::{Fraction, LensKind, TrackSound};

use super::tests::{click, click_tile, press, runtime_at, send, typed};
use crate::app_settings::Listening;
use crate::app_state::AppState;

/// The half note of bar 6, on string 2.
fn half_note() -> Runtime<AppState> {
    runtime_at(5, Fraction::new(1, 4), 2)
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
fn the_play_menu_changes_what_is_heard_and_nothing_in_the_song() {
    let mut rt = half_note();
    for (id, expected) in [
        ("hear-clean", Listening::Clean),
        ("hear-distorted", Listening::Distorted),
        ("hear-as-written", Listening::AsWritten),
    ] {
        let run = crate::shell::action(id).run.clone();
        rt.update(|state, tx| state.run_action(&run, tx));
        assert_eq!(rt.state.settings.listening, expected);
        assert!(rt.state.menu_state().listening == expected);
    }
    assert_eq!(revision(&rt), 0);
    assert!(!rt.state.open.is_dirty());
}
