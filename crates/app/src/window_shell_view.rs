//! The window's root view: the frame around the score page, the agent-editing badge and the
//! settings dialog.

use rune::{Cx, El, ScrollPos, ScrollSource, Tx};
use tabslinger_core::song_summary;
use tabslinger_ui::ScoreFrame;

use crate::app_state::AppState;
use crate::connect_dialog::connect_dialog_view;
use crate::export::export_dialog_view;
use crate::lens::lens_overlay;
use crate::settings_dialog::settings_dialog_view;
use crate::shell::{
    LensStatus, Palette, ScorePlace, StatusBar, Strip, ToolBar, TopBar, Transport, VoiceSwitch,
    about_box, command_palette, is_compact, is_top_bar_compact, key_sheet, menu_bar, palette_width,
    playability_list, status_bar, steps_sounds, strip, technique_palette, tool_bar, top_bar,
    track_picker,
};
use crate::song_settings_dialog::song_dialog_view;
use crate::unsaved_prompt::file_dialogs_view;

pub fn app_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    // Controls never take focus from the editor keys on a pointer press.
    cx.keyboard_focus_only();
    state.appearance.observe_system_dark(cx.system_dark());
    // Read before the strip, which frames the bars that show.
    state.score_place.set(score_place(state, cx));
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let facts = state.facts();
    let readout = &facts.readout;
    let palette = Palette {
        facts: &facts,
        open: state.lens_kind(),
    };
    let song = state.open.document().song();
    let width = cx.window_size().0;
    let compact = is_compact(width);
    let name = state.open.name();
    let top = TopBar {
        title: &name,
        transport: Transport::of(
            state,
            readout.counter_text(),
            song.bars[state.open.session().cursor().bar].tempo_bpm,
        ),
        zoom: state.settings.zoom,
        insets: cx.chrome_insets(),
        compact: is_top_bar_compact(width),
        steps_sounds: steps_sounds(width),
    };
    let tools = ToolBar {
        facts: &facts,
        voices: VoiceSwitch::of(state),
        scale: cx.env().scale,
        compact,
    };
    let lens = state.lens.as_ref().map(|open| LensStatus {
        name: open.lens.title(),
        hints: open.lens.hints(),
    });
    let status = StatusBar {
        lens,
        position: readout.position_text(),
        voices: facts.place.voices_enabled,
        summary: song_summary(song, state.open.session().cursor()),
        error: state.status_error.as_ref().map(|error| &*error.message),
        playability: state.playability.warnings.len(),
        compact,
    };
    let mut layer = Vec::new();
    let menu = menu_bar(state, cx, &mut layer);
    let body = rune::col()
        .w_full()
        .h_full()
        .fill(kit.c.page)
        // A press beside the lens, on nothing else that takes it, applies the draft.
        .on_background_press(|s: &mut AppState, _: &mut Tx| s.apply_lens_or_report())
        .children(menu)
        .child(top_bar(&top, kit, chrome))
        .child(strip(
            &Strip {
                state,
                width,
                compact,
            },
            kit,
            chrome,
        ))
        .child(tool_bar(&tools, kit, chrome))
        .child(
            rune::row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(score_area(state, cx, width - palette_width()))
                .child(technique_palette(&palette, kit, chrome)),
        )
        .child(status_bar(status, kit, chrome));
    if !state.has_dialog() {
        layer.extend(lens_overlay(state, cx));
    }
    settings_dialog_view(state, &mut layer);
    connect_dialog_view(state, &mut layer);
    song_dialog_view(state, &mut layer);
    export_dialog_view(state, &mut layer);
    file_dialogs_view(state, &mut layer);
    track_picker(state, &mut layer);
    command_palette(state, &mut layer);
    key_sheet(state, cx, &mut layer);
    playability_list(state, &mut layer);
    about_box(state, &mut layer);
    rune_kit::root(body, layer)
}

/// The score, with the agent badge over its corner.
fn score_area(state: &AppState, cx: &mut Cx<AppState>, width: f32) -> El {
    let kit = state.appearance.kit();
    let frame = ScoreFrame {
        desk: kit.c.page,
        width,
        zoom: state.settings.zoom.factor(),
    };
    let score = tabslinger_ui::score_view(state, cx, frame, |s| &s.score, AppState::point)
        // The strip frames the bars that show.
        .on_scroll_offset_state(|s: &mut AppState, at: ScrollPos, tx: &mut Tx| {
            if matches!(at.source, ScrollSource::Direct | ScrollSource::Momentum) {
                s.scrolled_by_hand();
            }
            if s.score_scroll == at.offset[1] {
                tx.live_only();
            }
            s.score_scroll = at.offset[1];
        });
    let mut area = rune::el().w(0.0).grow(1.0).h_full().min_h(0.0).child(score);
    if state.badge_until.is_some() {
        area = area.child(
            tabslinger_ui::agent_badge(kit)
                .pin(
                    None,
                    Some(tabslinger_ui::SPACE_12),
                    Some(tabslinger_ui::SPACE_24),
                    None,
                )
                .paint_order(10),
        );
    }
    area
}

/// Where the last layout put the score's systems.
fn score_place(state: &AppState, cx: &mut Cx<AppState>) -> Option<ScorePlace> {
    let rows = cx.layout("score-systems")?;
    let viewport = cx.layout("score-scroll")?;
    let spaces: f64 = state.score.layout.systems.iter().map(|s| s.height).sum();
    Some(ScorePlace {
        rows_top: rows[1] - viewport[1],
        points_per_space: rows[3] / spaces as f32,
        viewport_height: viewport[3],
    })
}
