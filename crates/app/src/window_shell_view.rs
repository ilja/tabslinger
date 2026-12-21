//! The window's root view: the score page and the agent-editing badge.

use rune::{Cx, El};

use crate::app_state::AppState;

pub fn app_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    let mut root = rune::el()
        .w_full()
        .h_full()
        .child(tabslinger_ui::score_view(state, cx, |s| &s.score));
    if state.badge_until.is_some() {
        let kit = tabslinger_ui::tabslinger_kit(cx.system_dark());
        root = root.child(
            tabslinger_ui::agent_badge(&kit)
                .pin(
                    None,
                    Some(tabslinger_ui::SPACE_12),
                    Some(tabslinger_ui::SPACE_24),
                    None,
                )
                .paint_order(10),
        );
    }
    root
}
