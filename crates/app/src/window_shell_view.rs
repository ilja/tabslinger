//! The window's root view: the frame around the score page, the agent-editing badge and the
//! settings dialog.

use rune::{Cx, El, Tx};
use tabslinger_core::{LensTargets, song_summary};
use tabslinger_ui::ScoreFrame;

use crate::app_state::AppState;
use crate::lens::lens_overlay;
use crate::settings_dialog::settings_dialog_view;
use crate::shell::{
    LensStatus, PALETTE_WIDTH, Palette, StatusBar, ToolBar, TopBar, is_compact, status_bar,
    technique_palette, tool_bar, top_bar,
};
use crate::song_settings_dialog::song_dialog_view;
use crate::unsaved_prompt::file_dialogs_view;

pub fn app_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    // Controls never take focus from the editor keys on a pointer press.
    cx.keyboard_focus_only();
    state.appearance.observe_system_dark(cx.system_dark());
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let readout = state.readout();
    let targets = LensTargets::of(state.open.session());
    let palette = Palette {
        readout: &readout,
        targets: &targets,
        open: state.lens_kind(),
    };
    let song = state.open.document().song();
    let width = cx.window_size().0;
    let compact = is_compact(width);
    let name = state.open.name();
    let top = TopBar {
        title: &name,
        tempo_bpm: song.bars[state.open.session().cursor().bar].tempo_bpm,
        readout: &readout,
        zoom: state.settings.zoom,
        insets: cx.chrome_insets(),
        compact,
    };
    let tools = ToolBar {
        readout: &readout,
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
        summary: song_summary(song, state.open.session().cursor()),
        error: state.status_error.as_ref().map(|error| &*error.message),
        compact,
    };
    let body = rune::col()
        .w_full()
        .h_full()
        .fill(kit.c.page)
        // A press beside the lens, on nothing else that takes it, applies the draft.
        .on_background_press(|s: &mut AppState, _: &mut Tx| s.apply_lens_or_report())
        .child(top_bar(&top, kit, chrome))
        .child(tool_bar(&tools, kit, chrome))
        .child(
            rune::row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(score_area(state, cx, width - PALETTE_WIDTH))
                .child(technique_palette(&palette, kit, chrome)),
        )
        .child(status_bar(status, kit, chrome));
    let mut layer = Vec::new();
    if !state.has_dialog() {
        layer.extend(lens_overlay(state, cx));
    }
    settings_dialog_view(state, &mut layer);
    song_dialog_view(state, &mut layer);
    file_dialogs_view(state, &mut layer);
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
    let mut area =
        rune::el()
            .w(0.0)
            .grow(1.0)
            .h_full()
            .min_h(0.0)
            .child(tabslinger_ui::score_view(
                state,
                cx,
                frame,
                |s| &s.score,
                AppState::point,
            ));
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
