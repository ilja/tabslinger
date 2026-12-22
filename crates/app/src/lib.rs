//! TabSlinger: a guitar tablature editor with standard notation above the tab.
//!
//! Rune's headless flags work in debug builds: `tabslinger --snap out.png`.
//! `tabslinger mcp` runs the MCP bridge for the running app.
//!
//! The app is a library so that tests can run it headless behind the real agent socket.

mod agent_link;
mod app_appearance;
mod app_settings;
mod app_state;
mod connect_dialog;
mod export;
mod file_actions;
mod key_routing;
mod lens;
mod playback;
mod recent_songs;
mod score_scenes;
#[cfg(test)]
mod selection_tests;
mod settings_dialog;
mod shell;
mod song_settings_dialog;
#[cfg(test)]
mod test_dir;
mod theme_import;
mod unsaved_prompt;
mod window_shell_view;
mod zoom;

use std::path::PathBuf;
use std::process::ExitCode;

use rune::dirs::AppDirs;
use rune::prefs::Prefs;
use rune::{App, AppHandle, AppSpec, Titlebar, Tx};
use tabslinger_mcp::{AgentsChanged, SocketServer};

pub use crate::agent_link::{APP_REPLY_TIMEOUT, agent_handler};
use crate::app_settings::AppSettings;
pub use crate::app_state::AppState;
use crate::app_state::{ALLOW_AGENT_EDITS_KEY, APP_ID};
use crate::file_actions::{close_requested, files_opened, quit_requested};
use crate::recent_songs::RecentSongs;
use crate::score_scenes::SCENES;
use crate::shell::{MenuState, SongPlace, menu_items};
use crate::window_shell_view::app_view;

/// The version and the commit this was built from.
const VERSION: &str = concat!(
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("TABSLINGER_COMMIT"),
    ")"
);
const WINDOW_SIZE: (f32, f32) = (1440.0, 900.0);
const MIN_WINDOW_SIZE: (f32, f32) = (960.0, 600.0);

pub fn app_spec() -> AppSpec<AppState> {
    AppSpec {
        scenes: SCENES,
        min_size: Some(MIN_WINDOW_SIZE),
        families: tabslinger_ui::UI_FONT_FAMILIES,
        on_key: Some(key_routing::on_key),
        poll: Some(poll),
        ..AppSpec::new("TabSlinger", WINDOW_SIZE, AppState::default, app_view)
    }
}

/// `AppSpec::poll`: keep the native chrome in step with the theme and the song, then expire agent
/// marks.
fn poll(state: &mut AppState, t: f64, tx: &mut Tx) -> bool {
    state.sync_color_scheme(tx);
    state.sync_window_chrome(tx);
    let expired = state.expire_status(t, tx);
    agent_link::poll(state, t, tx) || expired
}

/// The `tabslinger` command: the app, or the MCP bridge with `mcp`.
pub fn run() -> ExitCode {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("tabslinger {VERSION}");
        return ExitCode::SUCCESS;
    }
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .init();
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        return tabslinger_mcp::run_bridge();
    }

    tabslinger_ui::register_bundled_fonts();
    // A headless render shows the same on every machine and leaves the user's choices alone.
    let prefs = if rune::is_headless() {
        Prefs::memory()
    } else {
        Prefs::open(APP_ID)
    };
    let allowed = prefs.get::<bool>(ALLOW_AGENT_EDITS_KEY).unwrap_or(true);
    let settings = AppSettings::load(&prefs);
    let theme = settings.theme;
    let data_dir = AppDirs::new(APP_ID).map(|dirs| dirs.data().to_path_buf());
    let recent = RecentSongs::load(&prefs).existing();
    let launch_file = launch_file(rune::extra_args());
    let app = App::new(app_spec())
        .init(move || {
            let themes_dir = data_dir.as_ref().map(|dir| dir.join("themes"));
            let mut state = AppState::launch(prefs, themes_dir);
            state.player.speakers = !rune::is_headless();
            state.files.recovery_dir = data_dir.map(|dir| dir.join("Recovered"));
            state.open_first(launch_file);
            state
        })
        .standard_menus()
        .titlebar(Titlebar::new(shell::TOP_BAR_HEIGHT))
        .on_close_request(close_requested)
        .on_quit_request_with_reason(quit_requested)
        .on_open_files(files_opened);
    let first_menus = MenuState {
        allow_agent_edits: allowed,
        theme,
        place: SongPlace {
            track: 0,
            tracks: 1,
            bars: 1,
            voices_enabled: false,
            can_undo: false,
            can_redo: false,
            can_select_all: false,
        },
        bar: Default::default(),
        looping: settings.looping,
        metronome: settings.metronome,
        count_in: settings.count_in,
        follow_playhead: settings.follow_playhead,
        listening: settings.listening,
    };
    let app = menu_items(first_menus, &recent)
        .into_iter()
        .fold(app, App::menu_item);
    let handle = app.handle();
    let menu = handle.clone();
    // `init` may have opened a song, which the menu above does not list yet.
    handle.update(move |state, _| {
        state.menu = Some(menu);
        state.refresh_menu();
    });
    let _server = (!rune::is_headless())
        .then(|| open_agent_access(handle))
        .flatten();
    app.run();
    ExitCode::SUCCESS
}

/// The song named on the command line, as an absolute path.
fn launch_file(args: &[String]) -> Option<PathBuf> {
    let named = args.iter().find(|arg| !arg.starts_with('-'))?;
    std::path::absolute(named).ok()
}

/// Listen on the agent socket; errors leave the app running without agent access, and the
/// Connect an Agent dialog shows them.
fn open_agent_access(handle: AppHandle<AppState>) -> Option<SocketServer> {
    match start_agent_server(handle.clone()) {
        Ok(server) => Some(server),
        Err(reason) => {
            eprintln!("tabslinger: agent server not started: {reason}");
            handle.update(move |state, _| state.agent_access.failure = Some(reason));
            None
        }
    }
}

fn start_agent_server(handle: AppHandle<AppState>) -> Result<SocketServer, String> {
    let path = tabslinger_mcp::socket_path().map_err(|error| error.to_string())?;
    let agents = agents_watcher(handle.clone());
    let handler = agent_handler(handle, APP_REPLY_TIMEOUT);
    tabslinger_mcp::serve_watching(&path, handler, agents)
        .map_err(|error| format!("{error} ({})", path.display()))
}

/// Keep the state's list of connected agents.
fn agents_watcher(handle: AppHandle<AppState>) -> AgentsChanged {
    let handle = std::sync::Mutex::new(handle);
    std::sync::Arc::new(move |clients| {
        let handle = handle.lock().expect("agent handle lock").clone();
        handle.update(move |state, _| state.agent_access.clients = clients);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, Env, Key, KeyEvent, Mods, Runtime};
    use std::time::Duration;
    use tabslinger_core::{Fret, sample_song};
    use tabslinger_ui::DrawItem;

    fn press(rt: &mut Runtime<AppState>, event: KeyEvent) {
        rt.key(event);
        rt.frame(1.0 / 60.0);
    }

    fn text(s: &str) -> KeyEvent {
        KeyEvent::from(Key::Text(s.into()))
    }

    fn ctrl(s: &str) -> KeyEvent {
        KeyEvent {
            key: Key::Text(s.into()),
            mods: Mods::CTRL,
        }
    }

    #[test]
    fn typing_bar_one_through_key_events_matches_the_sample() {
        let spec = AppSpec {
            init: AppState::blank,
            ..app_spec()
        };
        let mut rt = App::new(spec).headless_runtime(WINDOW_SIZE, Env::new(false, 1.0));
        rt.frame(0.0);
        press(&mut rt, ctrl("4"));
        for _ in 0..4 {
            press(&mut rt, Key::Down.into());
        }
        press(&mut rt, text("9"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("7"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, text("1"));
        press(&mut rt, text("0"));
        // Hammer on from the 7 to the 10.
        press(&mut rt, Key::Left.into());
        press(&mut rt, text("h"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("1"));
        press(&mut rt, text("0"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Down.into());
        press(&mut rt, Key::Down.into());
        press(&mut rt, text("1"));
        press(&mut rt, text("0"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("9"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("8"));
        press(&mut rt, Key::Right.into());
        press(&mut rt, Key::Up.into());
        press(&mut rt, text("7"));
        assert_eq!(
            rt.state.open.document().song().tracks[0].bars[0],
            sample_song().tracks[0].bars[0]
        );
        let pill = |rt: &Runtime<AppState>| {
            let items = &rt.state.score.layout.systems[0].items;
            items
                .iter()
                .any(|item| matches!(item, DrawItem::BarPill { bar: 0, .. }))
        };
        assert!(!pill(&rt), "a full bar needs no word about its length");

        #[cfg(target_os = "macos")]
        {
            press(
                &mut rt,
                KeyEvent {
                    key: Key::Command('z'),
                    mods: Mods::CMD,
                },
            );
            assert!(pill(&rt));
            let bar = &rt.state.open.document().song().tracks[0].bars[0];
            assert_eq!(bar.voices[0].beats.len(), 7);
            assert_eq!(
                bar.fill(0, tabslinger_core::TimeSignature::COMMON),
                tabslinger_core::BarFill::Short(tabslinger_core::Fraction::new(1, 8))
            );
        }
    }

    #[test]
    fn agent_write_shows_then_poll_expires_flash_and_badge() {
        let spec = AppSpec {
            init: AppState::blank,
            ..app_spec()
        };
        let app = App::new(spec);
        let handle = app.handle();
        let mut rt = app.headless_runtime(WINDOW_SIZE, Env::new(false, 1.0));
        rt.frame(0.0);
        let request = tabslinger_mcp::Request {
            v: tabslinger_mcp::WIRE_VERSION,
            tool: "write_beat".into(),
            arguments: serde_json::json!({
                "document": "d1",
                "expected_revision": 0,
                "bar": 1,
                "pos": "0",
                "length": "1/4",
                "notes": [{"string": 1, "fret": 3}]
            })
            .as_object()
            .unwrap()
            .clone(),
        };
        let handler = agent_link::agent_handler(handle, agent_link::APP_REPLY_TIMEOUT);
        let call = std::thread::spawn(move || handler(request));
        while !call.is_finished() {
            rt.frame(1.0 / 60.0);
            std::thread::yield_now();
        }
        let reply = call.join().expect("agent handler thread");
        assert!(!reply.is_error, "{}", reply.result);
        let bar = &rt.state.open.document().song().tracks[0].bars[0];
        assert_eq!(
            bar.voices[0].beats[0].content.notes().next().unwrap().fret,
            Fret::Number(3)
        );
        assert_eq!(rt.state.score.flash, vec![0]);
        assert!(rt.state.badge_until.is_some());

        rt.frame(1.1);
        assert!(rt.state.score.flash.is_empty());
        assert!(rt.state.badge_until.is_some());

        rt.frame(2.0);
        assert_eq!(rt.state.badge_until, None);
    }

    #[test]
    fn keys_do_not_edit_the_song_while_settings_are_open() {
        let spec = AppSpec {
            init: AppState::blank,
            ..app_spec()
        };
        let mut rt = App::new(spec).headless_runtime(WINDOW_SIZE, Env::new(false, 1.0));
        rt.state.settings_dialog.show();
        rt.frame(0.0);
        press(&mut rt, text("3"));
        assert_eq!(rt.state.open.document().revision(), 0);
    }

    #[test]
    fn the_launch_file_is_the_first_argument_that_is_not_a_flag() {
        let args = ["-psn_0_1".to_owned(), "song.tabslinger".to_owned()];
        let folder = std::env::current_dir().expect("a current folder");
        assert_eq!(launch_file(&args), Some(folder.join("song.tabslinger")));
        assert_eq!(launch_file(&args[..1]), None);
    }

    #[test]
    fn agent_handler_reports_app_timeout_when_no_frame_runs() {
        let app = App::new(app_spec());
        let handler = agent_link::agent_handler(app.handle(), Duration::from_millis(20));
        let reply = handler(tabslinger_mcp::Request {
            v: tabslinger_mcp::WIRE_VERSION,
            tool: "get_outline".into(),
            arguments: Default::default(),
        });
        assert_eq!(reply.result["code"], "app_timeout");
    }
}
