//! The window's root view: the score page.

use rune::{Cx, El};

use crate::app_state::AppState;

pub fn app_view(state: &AppState, cx: &mut Cx<AppState>) -> El {
    tabslinger_ui::score_view(state, cx, |s| &s.score)
}
