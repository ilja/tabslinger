//! Headless runs of the file actions with scripted file panels.

use std::path::{Path, PathBuf};

use rune::prefs::Prefs;
use rune::{App, AppHandle, Env, Key, KeyEvent, Mods, QuitReason, Runtime};
use rune::{CloseResponse, QuitResponse, Shell};
use tabslinger_core::{EditorKey, Pending, encode_song, new_document_song, sample_song};

use super::*;
use crate::test_dir::TestDir;

struct Window {
    rt: Runtime<AppState>,
    handle: AppHandle<AppState>,
}

impl Window {
    fn new() -> Self {
        let spec = rune::AppSpec {
            init: AppState::blank,
            ..crate::app_spec()
        };
        let app = App::new(spec)
            .on_close_request(close_requested)
            .on_quit_request_with_reason(quit_requested)
            .on_open_files(files_opened);
        let handle = app.handle();
        let mut rt = app.headless_runtime(crate::WINDOW_SIZE, Env::new(false, 1.0));
        rt.frame(0.0);
        Self { rt, handle }
    }

    fn frame(&mut self) {
        self.rt.frame(1.0 / 60.0);
        self.rt.frame(1.0 / 60.0);
    }

    fn run(&mut self, action: impl FnOnce(&mut AppState, &mut Tx) + Send + 'static) {
        self.handle.update(action);
        self.frame();
    }

    fn edit(&mut self) {
        self.run(|state, _| {
            let _ = state.press(EditorKey::Digit(3));
        });
        assert!(self.rt.state.open.is_dirty());
    }

    fn click(&mut self, key: &str) {
        self.rt.click(key);
        self.frame();
    }

    fn key(&mut self, event: KeyEvent) {
        self.rt.key(event);
        self.frame();
    }

    fn choose(&mut self, path: Option<&Path>) {
        self.rt
            .resolve_file_dialog(path.map(Path::to_path_buf))
            .expect("a file panel is up");
        self.frame();
    }

    fn asking(&self) -> bool {
        self.rt.find("unsaved-save").is_some()
    }

    fn file(&self) -> Option<&Path> {
        self.rt.state.open.path()
    }
}

fn write_song(dir: &TestDir, name: &str) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, encode_song(&sample_song())).expect("write song");
    path
}

#[test]
fn a_new_song_is_edited_saved_and_reopened_equal() {
    let dir = TestDir::new();
    let chosen = dir.path().join("riff");
    let saved = dir.path().join("riff.tabslinger");
    let mut window = Window::new();
    assert_eq!(window.rt.window_title(), Some("Untitled"));
    window.edit();
    let song = window.rt.state.open.document().song().clone();

    window.run(AppState::save);
    window.choose(Some(&chosen));

    assert_eq!(window.file(), Some(saved.as_path()));
    assert!(!window.rt.state.open.is_dirty());
    assert_eq!(window.rt.window_title(), Some("riff"));
    assert_eq!(
        window.rt.state.files.recent.existing(),
        std::slice::from_ref(&saved)
    );

    window.run(|state, tx| state.request(Pending::NewSong, tx));
    assert!(!window.asking());
    window.run(|state, tx| state.request(Pending::Browse, tx));
    window.choose(Some(&saved));

    assert_eq!(window.rt.state.open.document().song(), &song);
    assert!(!window.rt.state.open.is_dirty());
}

#[test]
fn cancel_keeps_the_song_and_return_saves_before_the_waiting_action() {
    let dir = TestDir::new();
    let path = dir.path().join("kept.tabslinger");
    let mut window = Window::new();
    window.edit();

    window.run(|state, tx| state.request(Pending::NewSong, tx));
    assert!(window.asking());
    window.key(Key::Escape.into());
    assert!(!window.asking());
    assert!(window.rt.state.open.is_dirty());

    // A cancelled save panel drops the waiting action too.
    window.run(|state, tx| state.request(Pending::NewSong, tx));
    window.key(Key::Enter.into());
    window.choose(None);
    assert!(window.rt.state.open.is_dirty());

    window.run(|state, tx| state.request(Pending::NewSong, tx));
    window.key(Key::Enter.into());
    window.choose(Some(&path));

    assert!(!window.asking());
    assert_eq!(window.file(), None);
    assert!(!window.rt.state.open.is_dirty());
    assert!(path.is_file());
}

#[test]
fn a_dirty_window_closes_only_after_an_answer_that_keeps_or_discards() {
    let dir = TestDir::new();
    let path = write_song(&dir, "a.tabslinger");

    let mut cancelled = Window::new();
    cancelled.edit();
    assert_eq!(cancelled.rt.request_close(), CloseResponse::Defer);
    cancelled.frame();
    cancelled.click("unsaved-cancel");
    assert_eq!(cancelled.rt.take_shell_request(), None);
    assert!(cancelled.rt.state.open.is_dirty());

    let mut discarded = Window::new();
    discarded.edit();
    assert_eq!(discarded.rt.request_close(), CloseResponse::Defer);
    discarded.frame();
    discarded.click("unsaved-discard");
    assert_eq!(discarded.rt.take_shell_request(), Some(Shell::Close));

    let mut saved = Window::new();
    let opened = path.clone();
    saved.run(|state, _| state.open_path(opened));
    saved.edit();
    assert_eq!(saved.rt.request_close(), CloseResponse::Defer);
    saved.frame();
    saved.click("unsaved-save");
    assert_eq!(saved.rt.take_shell_request(), Some(Shell::Close));
    let written = std::fs::read_to_string(&path).expect("saved song");
    assert_eq!(written, encode_song(saved.rt.state.open.document().song()));
}

#[test]
fn quit_asks_once_and_a_session_end_keeps_a_recovery_copy_instead() {
    let mut window = Window::new();
    window.edit();
    assert_eq!(
        window.rt.request_quit(QuitReason::User),
        QuitResponse::Defer
    );
    window.frame();
    window.click("unsaved-discard");
    assert_eq!(window.rt.take_shell_request(), Some(Shell::Quit));

    let dir = TestDir::new();
    let mut ending = Window::new();
    ending.rt.state.files.recovery_dir = Some(dir.path().to_path_buf());
    ending.edit();
    assert_eq!(
        ending.rt.request_quit(QuitReason::SessionEnd),
        QuitResponse::Quit
    );
    let copy = dir.path().join("Untitled (recovered).tabslinger");
    assert_eq!(
        std::fs::read_to_string(copy).expect("recovery copy"),
        encode_song(ending.rt.state.open.document().song())
    );
}

#[test]
fn the_quit_command_goes_through_the_quit_hook() {
    use crate::shell::actions_on;
    use rune::KeyPlatform;

    for platform in [KeyPlatform::Linux, KeyPlatform::Windows] {
        let quit = actions_on(platform)
            .find(|action| action.id == "quit")
            .expect("a quit command");
        let mut window = Window::new();
        window.edit();
        window.run(|state, tx| state.run_action(&quit.run, tx));
        // A plain quit would end the app here without the question.
        assert_eq!(window.rt.take_shell_request(), None);
        assert!(window.rt.core_mut().take_quit_consent().is_some());
    }
}

#[test]
fn a_finder_open_asks_first_and_a_bad_file_keeps_the_song() {
    let dir = TestDir::new();
    let broken = dir.path().join("broken.tabslinger");
    std::fs::write(&broken, "{}").expect("write file");
    let mut window = Window::new();
    window.edit();
    let song = window.rt.state.open.document().song().clone();

    let opened = broken.clone();
    window.run(move |state, tx| files_opened(state, &[opened], tx));
    assert!(window.asking());
    window.click("unsaved-discard");

    let error = window.rt.state.files.error.clone().expect("an error");
    assert_eq!(error.title, "Couldn’t open “broken.tabslinger”");
    assert_eq!(window.rt.state.open.document().song(), &song);
    assert!(window.rt.state.open.is_dirty());
    window.click("file-error-ok");
    assert_eq!(window.rt.state.files.error, None);
}

#[test]
fn a_failed_save_keeps_the_song_dirty_and_the_window_open() {
    let dir = TestDir::new();
    let mut window = Window::new();
    window.edit();
    assert_eq!(window.rt.request_close(), CloseResponse::Defer);
    window.frame();

    window.click("unsaved-save");
    window.choose(Some(&dir.path().join("missing/a.tabslinger")));

    assert!(window.rt.state.files.error.is_some());
    assert!(window.rt.state.open.is_dirty());
    assert_eq!(window.rt.take_shell_request(), None);
}

#[test]
fn an_edit_behind_the_open_panel_is_asked_about() {
    let dir = TestDir::new();
    let path = write_song(&dir, "a.tabslinger");
    let mut window = Window::new();
    window.run(|state, tx| state.request(Pending::Browse, tx));
    window.edit();

    window.choose(Some(&path));

    assert!(window.asking());
    assert_eq!(window.file(), None);
}

#[test]
fn undo_and_redo_keys_drive_the_song_history() {
    let mut window = Window::new();
    window.edit();
    let command_z = |shift| KeyEvent {
        key: Key::Command('z'),
        mods: Mods { shift, ..Mods::CMD },
    };

    window.key(command_z(false));
    assert_eq!(window.rt.state.open.document().song(), &new_document_song());
    window.key(command_z(true));
    assert_ne!(window.rt.state.open.document().song(), &new_document_song());
}

#[test]
fn agent_file_tools_name_the_window_and_fill_open_recent() {
    let dir = TestDir::new();
    let path = dir.path().join("agent.tabslinger");
    let mut window = Window::new();
    window.edit();
    let arguments = serde_json::json!({
        "document": "d1",
        "expected_revision": 1,
        "path": path.to_str().expect("utf-8 path"),
    });

    window.run(move |state, _| {
        let reply = state.agent_call(
            tabslinger_mcp::Request {
                v: tabslinger_mcp::WIRE_VERSION,
                tool: "save_as".into(),
                arguments: arguments.as_object().expect("an object").clone(),
            },
            0.0,
        );
        assert!(!reply.is_error, "{}", reply.result);
    });

    assert_eq!(window.rt.window_title(), Some("agent"));
    assert!(!window.rt.state.open.is_dirty());
    assert_eq!(window.rt.state.files.recent.existing(), [path]);
}

#[test]
fn a_launch_starts_with_a_new_song_and_the_stored_recent_songs() {
    let dir = TestDir::new();
    let path = write_song(&dir, "a.tabslinger");
    let mut first = AppState::launch(Prefs::memory(), None);
    first.open_path(path.clone());

    let relaunched = AppState::launch(first.prefs, None);

    assert_eq!(relaunched.open.document().song(), &new_document_song());
    assert_eq!(relaunched.files.recent.existing(), [path]);
}

#[test]
fn a_very_long_title_still_gets_a_recovery_copy_and_a_usable_file_name() {
    let dir = TestDir::new();
    let mut window = Window::new();
    window.rt.state.files.recovery_dir = Some(dir.path().to_path_buf());
    let mut song = new_document_song();
    song.title = "🎸".repeat(150);
    window.run(move |state, _| state.replace_song(song, None));
    window.edit();

    assert_eq!(
        window.rt.request_quit(QuitReason::SessionEnd),
        QuitResponse::Quit
    );
    let chosen = dir.path().join(window.rt.state.suggested_file_name());
    window.run(AppState::save_as);
    window.choose(Some(&chosen));

    assert_eq!(window.rt.state.files.error, None);
    assert!(chosen.is_file());
}

#[test]
fn save_as_answers_the_question_and_the_waiting_action_continues() {
    let dir = TestDir::new();
    let opened = write_song(&dir, "a.tabslinger");
    let copy = dir.path().join("b.tabslinger");
    let mut window = Window::new();
    window.run(move |state, _| state.open_path(opened));
    window.edit();
    window.run(|state, tx| state.request(Pending::NewSong, tx));

    window.run(AppState::save_as);
    window.choose(Some(&copy));

    assert!(!window.asking());
    assert!(copy.is_file());
    assert_eq!(window.rt.state.open.document().song(), &new_document_song());
}

#[test]
fn a_finder_open_during_a_panel_opens_when_the_panel_closes() {
    let dir = TestDir::new();
    let path = write_song(&dir, "a.tabslinger");
    let mut window = Window::new();
    window.run(|state, tx| state.request(Pending::Browse, tx));
    let double_clicked = path.clone();
    window.run(move |state, tx| files_opened(state, &[double_clicked], tx));

    window.choose(None);

    assert_eq!(window.file(), Some(path.as_path()));
}

#[test]
fn a_launch_opens_the_named_song_or_else_the_last_one() {
    let dir = TestDir::new();
    let (older, last) = (
        write_song(&dir, "older.tabslinger"),
        write_song(&dir, "last.tabslinger"),
    );
    let launch = |file: Option<&Path>| {
        let mut prefs = Prefs::memory();
        let mut recent = RecentSongs::default();
        recent.remember(&older, &mut prefs);
        recent.remember(&last, &mut prefs);
        let mut state = AppState::launch(prefs, None);
        state.open_first(file.map(Path::to_path_buf));
        state
    };
    assert_eq!(launch(None).open.path(), Some(&*last));
    assert_eq!(launch(Some(&older)).open.path(), Some(&*older));

    std::fs::remove_file(&last).expect("remove song");
    let without = launch(None);
    assert_eq!(without.open.path(), None);
    assert!(without.files.error.is_none());
}
