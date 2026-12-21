//! The track picker: a popover under the track block with every track and what can be done
//! with it.

use rune::{El, Key, KeyEvent, ScrollSpec, Tx};
use rune_kit::{Kit, Placement, Popover, Slider, TextInput};
use tabslinger_core::{MAX_TRACKS, MixChange, Track, tuning_name};
use tabslinger_ui::{ChromeColors, SPACE_4, SPACE_8, bar_button, disabled_unless, frame_text};

use crate::app_state::AppState;
use crate::shell::Popup;
use crate::shell::strip::TRACK_BLOCK_KEY;
use crate::shell::tracks::RENAME_KEY;

const WIDTH: f32 = 520.0;
const VOLUME_WIDTH: f32 = 70.0;
const CHECK_WIDTH: f32 = 20.0;
const BUTTON_HEIGHT: f32 = 26.0;
const ICON_WIDTH: f32 = 26.0;
const ROW_HEIGHT: f32 = 44.0;
/// The rows scroll past this, so that the picker fits the smallest window.
const LIST_HEIGHT: f32 = 400.0;

/// Mount the picker, when open, into `layer`.
pub fn track_picker(state: &AppState, layer: &mut Vec<El>) {
    let Some(Popup::Tracks { renaming }) = &state.popup else {
        return;
    };
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let tracks = &state.open.document().song().tracks;
    let rows = tracks.iter().enumerate().map(|(index, track)| {
        let id = state.open.document().track_id(index);
        let renamed = renaming
            .is_some_and(|(document, track)| document == state.open.id() && Some(track) == id);
        track_row(state, index, track, renamed)
    });
    let footer = rune::row()
        .w_full()
        .pt(SPACE_4)
        .gap(SPACE_4)
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], kit.c.border_base)
        .child(
            text_button("picker-add", "Add Track", "+ Add track", kit, chrome)
                .on_press(|s: &mut AppState, tx: &mut Tx| s.add_track(tx)),
        )
        .child(
            text_button(
                "picker-settings",
                "Track Settings",
                "Track settings…",
                kit,
                chrome,
            )
            .on_press(|s: &mut AppState| {
                s.close_popup();
                s.show_track_settings();
            }),
        );
    Popover::new("tracks")
        .anchor_key(TRACK_BLOCK_KEY)
        .open(true)
        .placement(Placement::BottomStart)
        .label("Tracks")
        .width(WIDTH)
        .padding(SPACE_8)
        .child(
            rune::col()
                .key("track-list")
                .w_full()
                .gap(SPACE_4)
                .child(
                    rune::col()
                        .key("track-rows")
                        .w_full()
                        .max_h(LIST_HEIGHT)
                        .scroll(ScrollSpec::default())
                        .gap(SPACE_4)
                        .children(rows),
                )
                .child(footer),
        )
        .on_close(AppState::close_popup)
        .build_overlay(kit, layer);
}

fn track_row(state: &AppState, index: usize, track: &Track, renaming: bool) -> El {
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let current = state.open.session().cursor().track == index;
    let count = state.open.document().song().tracks.len();
    let check = if current { "✓" } else { "" };
    let check = frame_text(check, 13.0, 700.0, chrome.link)
        .w(CHECK_WIDTH)
        .shrink_by(0.0);
    let tuning = match track.capo {
        0 => tuning_name(track.tuning),
        capo => format!("{} · Capo {capo}", tuning_name(track.tuning)),
    };
    let name = if renaming {
        rename_field(state, kit)
    } else {
        frame_text(track.name.clone(), 13.0, 650.0, kit.c.text_base).truncate()
    };
    let words = rune::col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(SPACE_4)
        .child(name)
        .child(frame_text(tuning, 11.0, 400.0, kit.c.text_muted).truncate());
    let choose = if renaming {
        rune::row().key(format!("track-{index}"))
    } else {
        bar_button(&format!("track-{index}"), &track.name, kit)
            .checked(current)
            .on_press(move |s: &mut AppState, tx: &mut Tx| {
                s.close_popup();
                s.go_to_track(index, tx);
            })
    };
    let choose = choose
        .w(0.0)
        .grow(1.0)
        .h(ROW_HEIGHT)
        .px(SPACE_4)
        .items_center()
        .child(check)
        .child(words);
    let mut row = rune::row()
        .w_full()
        .items_center()
        .gap(SPACE_4)
        .child(choose)
        .children(mix_controls(state, index, track))
        .child(
            text_button(
                &format!("track-rename-{index}"),
                "Rename",
                "Rename",
                kit,
                chrome,
            )
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.rename_track(index, tx)),
        )
        .child(disabled_unless(
            icon_button(
                &format!("track-duplicate-{index}"),
                "Duplicate track",
                "⧉",
                kit,
                chrome,
            )
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.duplicate_track(index, tx)),
            count < MAX_TRACKS,
        ))
        .child(disabled_unless(
            icon_button(&format!("track-up-{index}"), "Move up", "↑", kit, chrome)
                .on_press(move |s: &mut AppState, tx: &mut Tx| s.move_track(index, false, tx)),
            index > 0,
        ))
        .child(disabled_unless(
            icon_button(
                &format!("track-down-{index}"),
                "Move down",
                "↓",
                kit,
                chrome,
            )
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.move_track(index, true, tx)),
            index + 1 < count,
        ))
        .child(disabled_unless(
            icon_button(
                &format!("track-delete-{index}"),
                "Delete track",
                "✕",
                kit,
                chrome,
            )
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.delete_track(index, tx)),
            count > 1,
        ));
    if current {
        row = row.fill(chrome.selected_fill).radius(SPACE_8);
    }
    row
}

/// Mute, solo and the volume of one track.
fn mix_controls(state: &AppState, index: usize, track: &Track) -> [El; 3] {
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let mix = track.mix;
    let toggle = |key: &str, name: &str, sign: &str, on: bool, change: MixChange| {
        let button = icon_button(key, name, sign, kit, chrome)
            .checked(on)
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.set_track_mix(index, change, tx));
        if on {
            button.fill(chrome.selected_fill).border(1.0, chrome.link)
        } else {
            button
        }
    };
    let mute = toggle(
        &format!("track-mute-{index}"),
        "Mute",
        "M",
        mix.muted,
        MixChange {
            muted: Some(!mix.muted),
            ..MixChange::default()
        },
    );
    let solo = toggle(
        &format!("track-solo-{index}"),
        "Solo",
        "S",
        mix.solo,
        MixChange {
            solo: Some(!mix.solo),
            ..MixChange::default()
        },
    );
    let volume = match state.volume_drag {
        Some((dragged, volume)) if dragged == index => volume,
        _ => mix.volume.get(),
    };
    let slider = Slider::new(format!("track-volume-{index}"), f32::from(volume))
        .range(0.0..=100.0)
        .step(1.0)
        .keyboard_step(5.0)
        .label(format!("Volume of {}", track.name))
        .hide_label()
        .width(VOLUME_WIDTH)
        .value_text(format!("{volume}%"))
        .on_change_tx(move |s: &mut AppState, value, done, tx: &mut Tx| {
            s.drag_track_volume(index, value, done, tx);
        })
        .build(kit)
        .shrink_by(0.0);
    [mute, solo, slider]
}

fn rename_field(state: &AppState, kit: &Kit) -> El {
    TextInput::new(&state.track_name_edit)
        .label("Track name")
        .width(None)
        .select_all_on_focus(true)
        .on_edit(|s: &mut AppState| &mut s.track_name_edit)
        .on_submit(|s: &mut AppState, tx: &mut Tx| s.commit_rename(tx))
        .on_blur(|s: &mut AppState, tx: &mut Tx| s.commit_rename(tx))
        .on_key_preview(|s: &mut AppState, event: &KeyEvent, _: &mut Tx| {
            let escape = event.key == Key::Escape;
            if escape {
                s.cancel_rename();
            }
            escape
        })
        .build(kit)
        .key(RENAME_KEY)
}

fn text_button(key: &str, name: &str, label: &str, kit: &Kit, chrome: &ChromeColors) -> El {
    bar_button(key, name, kit)
        .h(BUTTON_HEIGHT)
        .px(SPACE_8)
        .center()
        .border(1.0, chrome.control_border)
        .child(frame_text(label.to_string(), 12.0, 500.0, kit.c.text_base))
}

fn icon_button(key: &str, name: &str, sign: &str, kit: &Kit, chrome: &ChromeColors) -> El {
    bar_button(key, name, kit)
        .size(ICON_WIDTH, BUTTON_HEIGHT)
        .center()
        .border(1.0, chrome.control_border)
        .help(name.to_string())
        .child(frame_text(sign.to_string(), 12.0, 500.0, kit.c.text_base))
}
