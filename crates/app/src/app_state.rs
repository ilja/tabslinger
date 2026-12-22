//! The window state: the open document, the score currently shown, the appearance and the
//! agent-edit marks.

use std::cell::Cell;
use std::path::{Path, PathBuf};

use rune::prefs::{Prefs, PrefsError};
use rune::{TextEdit, Tx};
use rune_kit::MenubarState;
use tabslinger_core::{
    Command, Cursor, EditError, EditorKey, EditorSession, KeyEffect, OpenDocument, Revision, Song,
    Touched, draft_song, new_document_song, sample_song,
};
use tabslinger_mcp::{Effect, Request, Response, call_tool};
use tabslinger_ui::{ScoreGesture, ScoreView, SystemHit, ThemeRegistry};

use crate::app_appearance::{AppAppearance, window_color_scheme};
use crate::app_settings::AppSettings;
use crate::connect_dialog::{AgentAccess, ConnectDialog};
use crate::export::ExportState;
use crate::file_actions::FileState;
use crate::lens::OpenLens;
use crate::playback::Player;
use crate::recent_songs::RecentSongs;
use crate::settings_dialog::SettingsDialogState;
use crate::shell::{MenuState, Playability, Popup, ScorePlace, StatusError, StripData, menu_items};
use crate::song_settings_dialog::SongDialogs;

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
    /// What `score` was engraved from: the document, its revision, the track and the lens's
    /// draft.
    shown: (tabslinger_core::DocumentId, Revision, usize, Vec<Command>),
    pub lens: Option<OpenLens>,
    /// The text field of the open lens.
    pub lens_field: TextEdit,
    pub allow_agent_edits: bool,
    pub settings: AppSettings,
    pub themes: ThemeRegistry,
    pub appearance: AppAppearance,
    /// Where imported themes are kept; None without a home folder.
    pub themes_dir: Option<PathBuf>,
    pub settings_dialog: SettingsDialogState,
    pub connect_dialog: Option<ConnectDialog>,
    pub agent_access: AgentAccess,
    /// The last editing key's error, shown in the status bar.
    pub status_error: Option<StatusError>,
    pub song_dialogs: SongDialogs,
    /// The native chrome has not taken the theme choice yet.
    color_scheme_dirty: bool,
    pub(crate) prefs: Prefs,
    pub files: FileState,
    pub(crate) menu: Option<rune::AppHandle<AppState>>,
    /// What the menus last showed.
    menu_state: Option<MenuState>,
    pub popup: Option<Popup>,
    /// The open menu of the in-window menu bar.
    pub menubar: MenubarState,
    pub strip: StripData,
    pub player: Player,
    pub export: ExportState,
    /// The Export PDF dialog is up.
    pub pdf_dialog: bool,
    /// The track volume being dragged in the picker.
    pub volume_drag: Option<(usize, u8)>,
    pub playability: Playability,
    /// How far the score is scrolled down, and where its systems are in the viewport.
    pub score_scroll: f32,
    pub score_place: Cell<Option<ScorePlace>>,
    /// What is typed in the command palette.
    pub command_query: TextEdit,
    /// The name being typed in the track picker.
    pub track_name_edit: TextEdit,
    // Set from main after launch.
    /// Poll-clock deadlines.
    pub badge_until: Option<f64>,
    pub flash_until: Option<f64>,
    /// Bars currently highlighted by an agent edit, and the track they were edited in.
    flash_bars: Vec<usize>,
    flash_track: usize,
}

impl AppState {
    /// `song` in memory: Prefs::memory(), agent edits allowed.
    pub fn with_song(song: Song) -> Self {
        let open = OpenDocument::new(song);
        let mut score = ScoreView::new(open.document().song().clone());
        score.set_cursor(Some(open.session().cursor_address()));
        let settings = AppSettings::default();
        let themes = ThemeRegistry::builtin();
        let appearance = AppAppearance::new(&settings, &themes);
        let mut strip = StripData::default();
        strip.follow(&open);
        let mut playability = Playability::default();
        playability.follow(&open);
        Self {
            playability,
            strip,
            player: Player::default(),
            export: ExportState::default(),
            pdf_dialog: false,
            volume_drag: None,
            score_scroll: 0.0,
            score_place: Cell::new(None),
            shown: (open.id(), open.document().revision(), 0, Vec::new()),
            lens: None,
            lens_field: TextEdit::new(""),
            open,
            score,
            allow_agent_edits: true,
            settings,
            themes,
            appearance,
            themes_dir: None,
            settings_dialog: SettingsDialogState::default(),
            connect_dialog: None,
            agent_access: AgentAccess::default(),
            status_error: None,
            song_dialogs: SongDialogs::default(),
            color_scheme_dirty: true,
            prefs: Prefs::memory(),
            files: FileState::default(),
            menu: None,
            menu_state: None,
            popup: None,
            menubar: MenubarState::default(),
            command_query: TextEdit::default(),
            track_name_edit: TextEdit::default(),
            badge_until: None,
            flash_until: None,
            flash_bars: Vec::new(),
            flash_track: 0,
        }
    }

    /// `new_document_song()`.
    pub fn blank() -> Self {
        Self::with_song(new_document_song())
    }

    /// The launched app: a new song, settings read from `prefs`, user themes from `themes_dir`.
    pub fn launch(prefs: Prefs, themes_dir: Option<PathBuf>) -> Self {
        let allow_agent_edits = prefs.get::<bool>(ALLOW_AGENT_EDITS_KEY).unwrap_or(true);
        let mut state = Self::blank();
        state.allow_agent_edits = allow_agent_edits;
        state.settings = AppSettings::load(&prefs);
        let string_keys = state.settings.string_keys;
        state.open.session_mut().set_string_keys(string_keys);
        state.files.recent = RecentSongs::load(&prefs);
        state.prefs = prefs;
        if let Some(dir) = &themes_dir {
            let (themes, errors) = ThemeRegistry::load_with_user_dir(dir);
            for error in errors {
                eprintln!("tabslinger: {error}");
            }
            state.themes = themes;
        }
        state.themes_dir = themes_dir;
        state.appearance = AppAppearance::new(&state.settings, &state.themes);
        state
    }

    /// Press one key; re-engrave when the revision changed; always update the cursor.
    pub fn press(&mut self, key: EditorKey) -> Result<KeyEffect, EditError> {
        let effect = self.open.session_mut().press(key)?;
        self.refresh_score();
        Ok(effect)
    }

    /// A dialog, a popup or a file question is up: it takes the keys, and the lens waits
    /// under it.
    pub fn has_dialog(&self) -> bool {
        self.popup.is_some() || self.has_modal()
    }

    /// A dialog or a file question that holds the window until it is answered.
    pub fn has_modal(&self) -> bool {
        self.settings_dialog.open
            || self.connect_dialog.is_some()
            || self.song_dialogs.is_open()
            || self.files.blocks_keys()
            || self.export.open
            || self.pdf_dialog
    }

    /// Place the cursor or select beats as the pointer asked.
    pub fn point(&mut self, gesture: ScoreGesture) {
        self.apply_lens_or_report();
        if gesture == ScoreGesture::TitleDoubleClick {
            self.show_song_settings();
            return;
        }
        let session = self.open.session_mut();
        match gesture {
            ScoreGesture::Click(hit) => session.set_cursor(cursor_on(session, hit)),
            ScoreGesture::Extend(hit) => session.extend_to(cursor_on(session, hit)),
            ScoreGesture::Drag { anchor, focus } => {
                session.select_range(cursor_on(session, anchor), cursor_on(session, focus));
            }
            ScoreGesture::TitleDoubleClick => {}
        }
        self.refresh_score();
    }

    /// Run one agent request at poll clock `now`: call_tool, re-engrave when (id, revision)
    /// changed, start the badge (Edited or Replaced) and the flash (Edited, track-0 bars;
    /// AllBars flashes every bar). Returns the wire reply.
    pub fn agent_call(&mut self, request: Request, now: f64) -> Response {
        let mut reply = call_tool(
            &mut self.open,
            self.allow_agent_edits,
            &request.tool,
            request.arguments,
        );
        if let Effect::Host(host) = reply.effect.clone() {
            reply = self.host_call(host);
        }
        match &reply.effect {
            Effect::None | Effect::Host(_) => {}
            Effect::Edited(touched) => {
                self.badge_until = Some(now + BADGE_SECONDS);
                let track = self.open.session().cursor().track;
                self.flash_track = track;
                self.flash_bars = bars_of_track(touched, self.open.document().song(), track);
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
        if !reply.is_error
            && matches!(request.tool.as_str(), "open" | "save" | "save_as")
            && let Some(path) = self.open.path().map(Path::to_path_buf)
        {
            self.remember_file(&path);
        }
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

    /// Drop the badge and flash of a song that is no longer shown.
    pub(crate) fn clear_agent_marks(&mut self) {
        self.badge_until = None;
        self.flash_until = None;
        self.flash_bars.clear();
    }

    /// Flip and persist the setting (prefs.set; a failed write keeps the new value in memory).
    pub fn toggle_agent_edits(&mut self) {
        self.allow_agent_edits = !self.allow_agent_edits;
        let _: Result<(), PrefsError> = self
            .prefs
            .set(ALLOW_AGENT_EDITS_KEY, &self.allow_agent_edits);
        self.refresh_menu();
    }

    /// Change the appearance settings, persist them and re-theme the window and the menu.
    pub fn change_settings(&mut self, change: impl FnOnce(&mut AppSettings)) {
        change(&mut self.settings);
        self.settings.save(&mut self.prefs);
        let string_keys = self.settings.string_keys;
        self.open.session_mut().set_string_keys(string_keys);
        self.apply_playback_settings();
        self.appearance = self.appearance.rebuilt(&self.settings, &self.themes);
        self.color_scheme_dirty = true;
        self.refresh_menu();
    }

    /// Hand a changed theme choice to the native title bar.
    pub fn sync_color_scheme(&mut self, tx: &mut Tx) {
        if std::mem::take(&mut self.color_scheme_dirty) {
            tx.set_color_scheme(window_color_scheme(self.settings.theme));
        }
    }

    /// Rebuild the menu after a checkmark, a dimmed item or the recent songs changed.
    pub(crate) fn refresh_menu(&mut self) {
        let shown = self.menu_state();
        self.menu_state = Some(shown);
        if let Some(handle) = &self.menu {
            let _ = handle.set_menu(menu_items(shown, &self.files.recent.existing()));
        }
    }

    pub(crate) fn menu_state(&self) -> MenuState {
        MenuState {
            allow_agent_edits: self.allow_agent_edits,
            theme: self.settings.theme,
            place: self.song_place(),
            bar: self.bar_course(),
            looping: self.looping(),
            metronome: self.settings.metronome,
            count_in: self.settings.count_in,
            follow_playhead: self.settings.follow_playhead,
            listening: self.settings.listening,
        }
    }

    /// Re-engrave when the document, revision, track or draft changed, then sync cursor and
    /// flash.
    pub(crate) fn refresh_score(&mut self) {
        self.follow_lens();
        self.follow_song_dialog();
        let track = self.open.session().cursor().track;
        let shown = (
            self.open.id(),
            self.open.document().revision(),
            track,
            self.draft_commands(),
        );
        if shown != self.shown {
            let song = draft_song(self.open.document().song(), &shown.3);
            self.score.engrave(song, track);
            self.shown = shown;
        }
        self.score
            .set_cursor(Some(self.open.session().cursor_address()));
        self.score
            .set_selection(self.open.session().selected_beats().collect());
        let flash = if self.flash_track == track {
            self.flash_bars.clone()
        } else {
            Vec::new()
        };
        self.score.set_flash(flash);
        self.strip.follow(&self.open);
        self.sync_playback();
        self.playability.follow(&self.open);
        if self.menu_state != Some(self.menu_state()) {
            self.refresh_menu();
        }
    }
}

fn cursor_on(session: &EditorSession, hit: SystemHit) -> Cursor {
    session.cursor_in(hit.voice, hit.bar, hit.beat, hit.string)
}

/// The bars of `track` to flash for an edit's touched bars.
fn bars_of_track(touched: &Touched, song: &Song, track: usize) -> Vec<usize> {
    match touched {
        Touched::Bars(bars) => bars
            .iter()
            .filter(|bar| bar.track == track)
            .map(|bar| bar.bar)
            .collect(),
        Touched::AllBars => song
            .tracks
            .get(track)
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
    use crate::app_settings::ThemeChoice;
    use crate::test_dir::TestDir;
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
    fn changed_settings_survive_a_relaunch_with_the_user_themes() {
        let dir = TestDir::new();
        let themes_dir = dir.path().join("themes");
        std::fs::create_dir_all(&themes_dir).expect("themes folder");
        std::fs::write(
            themes_dir.join("ink.json"),
            r##"{"name":"Ink","dark":{"bg":"#000000","fg":"#ffffff"}}"##,
        )
        .expect("write theme");

        let mut state = AppState::launch(Prefs::memory(), Some(themes_dir.clone()));
        state.change_settings(|settings| {
            settings.theme = ThemeChoice::Dark;
            settings.dark_theme = "Ink".into();
        });
        assert_eq!(state.appearance.kit().c.bg_base, rune::Color::BLACK);

        let relaunched = AppState::launch(state.prefs, Some(themes_dir));
        assert_eq!(relaunched.settings.theme, ThemeChoice::Dark);
        assert_eq!(relaunched.appearance.kit().c.bg_base, rune::Color::BLACK);
    }

    #[test]
    fn press_still_edits_through_the_open_document() {
        let mut state = AppState::blank();
        let _ = state.press(EditorKey::Digit(3));
        assert_eq!(state.open.document().revision(), 1);
        assert_eq!(state.shown.1, 1);
    }
}
