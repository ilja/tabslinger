//! The window state: the open document, the score currently shown and the agent-edit marks.

use rune::prefs::{Prefs, PrefsError};
use tabslinger_core::{
    EditError, EditorKey, KeyEffect, OpenDocument, Revision, Song, Touched, new_document_song,
    sample_song,
};
use tabslinger_mcp::{Effect, Request, Response, call_tool};
use tabslinger_ui::ScoreView;

use crate::agent_link::agent_menu_item;

pub const APP_ID: &str = "dev.ilja.tabslinger";
pub const ALLOW_AGENT_EDITS_KEY: &str = "allow_agent_edits";
/// The badge stays this long after the last agent edit.
pub const BADGE_SECONDS: f64 = 3.0;
/// Changed bars stay highlighted this long.
pub const FLASH_SECONDS: f64 = 1.0;

/// The window's state.
pub struct AppState {
    pub open: OpenDocument,
    pub score: ScoreView,
    shown: (tabslinger_core::DocumentId, Revision),
    pub allow_agent_edits: bool,
    prefs: Prefs,
    pub(crate) menu: Option<rune::AppHandle<AppState>>,
    // Set from main after launch.
    /// Poll-clock deadlines.
    pub badge_until: Option<f64>,
    pub flash_until: Option<f64>,
    /// Bars currently highlighted by an agent edit.
    flash_bars: Vec<usize>,
}

impl AppState {
    /// `song` in memory: Prefs::memory(), agent edits allowed.
    pub fn with_song(song: Song) -> Self {
        let open = OpenDocument::new(song);
        let mut score = ScoreView::new(open.document().song().clone());
        score.set_cursor(Some(open.session().cursor_address()));
        Self {
            shown: (open.id(), open.document().revision()),
            open,
            score,
            allow_agent_edits: true,
            prefs: Prefs::memory(),
            menu: None,
            badge_until: None,
            flash_until: None,
            flash_bars: Vec::new(),
        }
    }

    /// `new_document_song()`.
    pub fn blank() -> Self {
        Self::with_song(new_document_song())
    }

    /// The launched app: sample song, `prefs` opened at APP_ID, the flag read from it (default true).
    pub fn launch(prefs: Prefs) -> Self {
        let allow_agent_edits = prefs.get::<bool>(ALLOW_AGENT_EDITS_KEY).unwrap_or(true);
        let mut state = Self::with_song(sample_song());
        state.prefs = prefs;
        state.allow_agent_edits = allow_agent_edits;
        state
    }

    /// Press one key; re-engrave when the revision changed; always update the cursor.
    pub fn press(&mut self, key: EditorKey) -> Result<KeyEffect, EditError> {
        let effect = self.open.session_mut().press(key)?;
        self.refresh_score();
        Ok(effect)
    }

    /// Run one agent request at poll clock `now`: call_tool, re-engrave when (id, revision)
    /// changed, start the badge (Edited or Replaced) and the flash (Edited, track-0 bars;
    /// AllBars flashes every bar). Returns the wire reply.
    pub fn agent_call(&mut self, request: Request, now: f64) -> Response {
        let reply = call_tool(
            &mut self.open,
            self.allow_agent_edits,
            &request.tool,
            request.arguments,
        );
        match &reply.effect {
            Effect::None => {}
            Effect::Edited(touched) => {
                self.badge_until = Some(now + BADGE_SECONDS);
                self.flash_bars = track_zero_bars(touched, self.open.document().song());
                if self.flash_bars.is_empty() {
                    self.flash_until = None;
                } else {
                    self.flash_until = Some(now + FLASH_SECONDS);
                }
            }
            Effect::Replaced => {
                self.badge_until = Some(now + BADGE_SECONDS);
                self.flash_bars.clear();
                self.flash_until = None;
            }
        }
        self.refresh_score();
        Response::from(reply)
    }

    /// Clear the badge and flash whose deadline passed; true when something cleared.
    pub fn expire_agent_marks(&mut self, now: f64) -> bool {
        let mut changed = false;
        if self.flash_until.is_some_and(|due| now >= due) {
            self.flash_until = None;
            self.flash_bars.clear();
            self.score.set_flash(Vec::new());
            changed = true;
        }
        if self.badge_until.is_some_and(|due| now >= due) {
            self.badge_until = None;
            changed = true;
        }
        changed
    }

    /// The earliest pending deadline.
    pub fn next_agent_deadline(&self) -> Option<f64> {
        match (self.badge_until, self.flash_until) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    /// Flip and persist the setting (prefs.set; a failed write keeps the new value in memory).
    pub fn toggle_agent_edits(&mut self) {
        self.allow_agent_edits = !self.allow_agent_edits;
        let _: Result<(), PrefsError> = self
            .prefs
            .set(ALLOW_AGENT_EDITS_KEY, &self.allow_agent_edits);
    }

    /// Refresh the menu checkmark after the setting changed.
    pub(crate) fn refresh_menu(&self) {
        if let Some(handle) = &self.menu {
            let _ = handle.set_menu([agent_menu_item(self.allow_agent_edits)]);
        }
    }

    /// Re-engrave when the document or revision changed, then sync cursor and flash.
    fn refresh_score(&mut self) {
        let shown = (self.open.id(), self.open.document().revision());
        if shown != self.shown {
            self.shown = shown;
            self.score = ScoreView::new(self.open.document().song().clone());
        }
        self.score
            .set_cursor(Some(self.open.session().cursor_address()));
        self.score.set_flash(self.flash_bars.clone());
    }
}

/// Track-0 bar indices to flash for a edit's touched bars.
fn track_zero_bars(touched: &Touched, song: &Song) -> Vec<usize> {
    match touched {
        Touched::Bars(bars) => bars
            .iter()
            .filter(|bar| bar.track == 0)
            .map(|bar| bar.bar)
            .collect(),
        Touched::AllBars => song
            .tracks
            .first()
            .map(|track| (0..track.bars.len()).collect())
            .unwrap_or_default(),
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::with_song(sample_song())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value, json};
    use tabslinger_ui::DrawItem;

    fn agent_request(tool: &str, args: Value) -> Request {
        Request {
            v: tabslinger_mcp::WIRE_VERSION,
            tool: tool.into(),
            arguments: match args {
                Value::Object(map) => map,
                _ => Map::new(),
            },
        }
    }

    fn write_beat(bar: u32, revision: u64, fret: u8) -> Value {
        json!({
            "document": "d1",
            "expected_revision": revision,
            "bar": bar,
            "pos": "0",
            "length": "1/4",
            "notes": [{"string": 1, "fret": fret}]
        })
    }

    fn first_fret_text(state: &AppState) -> Option<String> {
        state.score.layout.systems[0]
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Text {
                    value,
                    address: Some(_),
                    ..
                } if value == "3" => Some(value.clone()),
                _ => None,
            })
    }

    #[test]
    fn agent_write_updates_score_badge_flash_and_expires() {
        let mut state = AppState::with_song(sample_song());
        let reply = state.agent_call(agent_request("write_beat", write_beat(1, 0, 3)), 10.0);
        assert!(!reply.is_error, "{}", reply.result);
        assert_eq!(reply.result["revision"], 1);
        assert_eq!(first_fret_text(&state).as_deref(), Some("3"));
        assert_eq!(state.badge_until, Some(13.0));
        assert_eq!(state.flash_until, Some(11.0));
        assert_eq!(state.score.flash, vec![0]);
        assert_eq!(state.next_agent_deadline(), Some(11.0));
        assert!(state.expire_agent_marks(11.0));
        assert!(state.score.flash.is_empty());
        assert_eq!(state.badge_until, Some(13.0));
        assert!(state.expire_agent_marks(13.0));
        assert_eq!(state.badge_until, None);
        assert_eq!(state.next_agent_deadline(), None);
    }

    #[test]
    fn read_call_sets_no_marks() {
        let mut state = AppState::with_song(sample_song());
        let reply = state.agent_call(agent_request("get_outline", json!({})), 10.0);
        assert!(!reply.is_error);
        assert_eq!(state.badge_until, None);
        assert_eq!(state.flash_until, None);
        assert!(state.score.flash.is_empty());
    }

    #[test]
    fn toggling_agent_edits_blocks_writes_and_persists() {
        let mut state = AppState::with_song(sample_song());
        state.toggle_agent_edits();
        assert!(!state.allow_agent_edits);
        assert_eq!(state.prefs.get::<bool>(ALLOW_AGENT_EDITS_KEY), Some(false));
        let reply = state.agent_call(agent_request("write_beat", write_beat(1, 0, 3)), 10.0);
        assert!(reply.is_error);
        assert_eq!(reply.result["code"], "agent_edits_disabled");
        assert_eq!(state.open.document().revision(), 0);
    }

    #[test]
    fn new_document_replaces_the_shown_document_id() {
        let mut state = AppState::with_song(sample_song());
        let reply = state.agent_call(
            agent_request(
                "new_document",
                json!({"document": "d1", "expected_revision": 0}),
            ),
            10.0,
        );
        assert!(!reply.is_error, "{}", reply.result);
        assert_eq!(state.open.id().to_string(), "d2");
        assert_eq!(state.shown.0.to_string(), "d2");
        assert_eq!(state.shown.1, 0);
        assert_eq!(state.badge_until, Some(13.0));
        assert_eq!(state.flash_until, None);
    }

    #[test]
    fn press_still_edits_through_the_open_document() {
        let mut state = AppState::blank();
        let _ = state.press(EditorKey::Digit(3));
        assert_eq!(state.open.document().revision(), 1);
        assert_eq!(state.shown.1, 1);
    }
}
