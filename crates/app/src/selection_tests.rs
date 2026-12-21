//! Pointer and Shift-key selection through a headless window.

use rune::{App, AppSpec, Env, Key, KeyEvent, Mods, PhysicalInput, Runtime};
use tabslinger_core::{BeatRef, Fraction};

use crate::app_state::AppState;
use crate::{WINDOW_SIZE, app_spec};

/// String line y in staff spaces from the row top; string 1 is at 17.25.
fn string_y(string: u8) -> f64 {
    17.25 + f64::from(string - 1) * 1.375
}

fn runtime() -> Runtime<AppState> {
    let spec = AppSpec {
        init: AppState::default,
        ..app_spec()
    };
    let mut rt = App::new(spec).headless_runtime(WINDOW_SIZE, Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
}

/// The window point of string `string` at beat `beat` of bar `bar`.
fn point(rt: &Runtime<AppState>, bar: usize, beat: usize, string: u8) -> (f32, f32) {
    let layout = &rt.state.score.layout;
    let system = &layout.systems[layout.system_of_bar(bar).expect("bar is drawn")];
    let x = system
        .columns
        .iter()
        .find(|column| column.bar == bar && column.beat == beat)
        .expect("column")
        .x;
    let key = format!("system-{}", system.bars.start);
    let row = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(&key))
        .expect("row is mounted")
        .rect;
    let p = f64::from(row[3]) / system.height;
    (
        row[0] + (x * p) as f32,
        row[1] + (string_y(string) * p) as f32,
    )
}

fn click(rt: &mut Runtime<AppState>, (x, y): (f32, f32)) {
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn drag(rt: &mut Runtime<AppState>, from: (f32, f32), to: (f32, f32)) {
    rt.pointer_down(from.0, from.1);
    rt.pointer_move(f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
    rt.frame(1.0 / 60.0);
    rt.pointer_move(to.0, to.1);
    rt.pointer_up(to.0, to.1);
    settle(rt);
}

fn press(rt: &mut Runtime<AppState>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn selected(rt: &Runtime<AppState>) -> Vec<(usize, usize)> {
    rt.state
        .open
        .session()
        .selected_beats()
        .map(|address| (address.bar, address.beat))
        .collect()
}

#[test]
fn click_places_the_cursor_and_shift_click_extends() {
    let mut rt = runtime();
    let target = point(&rt, 0, 2, 3);
    click(&mut rt, target);
    let cursor = rt.state.open.session().cursor();
    assert_eq!(
        (cursor.bar, cursor.pos, cursor.string),
        (0, Fraction::new(1, 4), 3)
    );
    assert_eq!(rt.state.open.session().selection(), None);

    rt.physical_input(PhysicalInput::Modifiers(Mods::SHIFT));
    let target = point(&rt, 0, 4, 3);
    click(&mut rt, target);
    assert_eq!(selected(&rt), vec![(0, 2), (0, 3), (0, 4)]);
}

#[test]
fn drag_selects_within_a_row_and_across_rows() {
    let mut rt = runtime();
    let from = point(&rt, 0, 6, 1);
    let to = point(&rt, 1, 1, 1);
    drag(&mut rt, from, to);
    assert_eq!(selected(&rt), vec![(0, 6), (0, 7), (1, 0), (1, 1)]);
    assert_eq!(
        rt.state.score.cursor_reveal_key().as_deref(),
        Some("system-0/score-cursor")
    );

    let from = point(&rt, 3, 3, 1);
    let to = point(&rt, 4, 1, 2);
    drag(&mut rt, from, to);
    assert_eq!(selected(&rt), vec![(3, 3), (4, 0), (4, 1)]);
    assert_eq!(rt.state.open.session().cursor().string, 2);

    // Upwards, and past the paper's left edge: the first beat of the row.
    let from = point(&rt, 4, 1, 2);
    let to = (0.0, point(&rt, 0, 0, 1).1);
    drag(&mut rt, from, to);
    let beats = selected(&rt);
    assert_eq!(beats.first(), Some(&(0, 0)));
    assert_eq!(beats.last(), Some(&(4, 1)));
}

#[test]
fn shift_arrows_edit_the_selection_and_undo_restores_it() {
    let mut rt = runtime();
    let target = point(&rt, 0, 0, 1);
    click(&mut rt, target);
    press(&mut rt, Key::Right, Mods::SHIFT);
    press(&mut rt, Key::Right, Mods::SHIFT);
    assert_eq!(selected(&rt), vec![(0, 0), (0, 1), (0, 2)]);
    assert_eq!(rt.state.open.document().revision(), 0);

    press(&mut rt, Key::Delete, Mods::NONE);
    let first_bar =
        |rt: &Runtime<AppState>| rt.state.open.document().song().tracks[0].bars[0].clone();
    assert!(
        first_bar(&rt).voices[0].beats[..3].iter().all(|beat| beat
            .content
            .notes()
            .next()
            .is_none())
    );
    assert_eq!(rt.state.open.document().history().len(), 1);

    #[cfg(target_os = "macos")]
    {
        press(&mut rt, Key::Command('z'), Mods::CMD);
        let typed = tabslinger_core::sample_song().tracks[0].bars[0].clone();
        assert_eq!(first_bar(&rt), typed);
        assert_eq!(selected(&rt), vec![(0, 0), (0, 1), (0, 2)]);
    }

    press(&mut rt, Key::Escape, Mods::NONE);
    assert_eq!(rt.state.open.session().selection(), None);
    assert_eq!(
        BeatRef::from(rt.state.open.session().cursor()),
        BeatRef {
            bar: 0,
            pos: Fraction::new(1, 4)
        }
    );
}
