//! The window's root view: the score page, the agent-editing badge and the settings dialog.

use rune::{Cx, El};

use crate::app_state::AppState;
use crate::settings_dialog::settings_dialog_view;
use crate::unsaved_prompt::file_dialogs_view;

pub fn app_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    // Controls never take focus from the editor keys on a pointer press.
    cx.keyboard_focus_only();
    state.appearance.observe_system_dark(cx.system_dark());
    let kit = state.appearance.kit();
    let mut body = rune::el()
        .w_full()
        .h_full()
        .child(tabslinger_ui::score_view(
            state,
            cx,
            kit.c.page,
            |s| &s.score,
            AppState::point,
        ));
    if state.badge_until.is_some() {
        body = body.child(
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
    let mut layer = Vec::new();
    settings_dialog_view(state, &mut layer);
    file_dialogs_view(state, &mut layer);
    rune_kit::root(body, layer)
}
