//! The Connect an Agent dialog, opened and used with real keys and clicks.

use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Mods, Runtime};
use tabslinger_mcp::SetupChoice;

use crate::app_spec;
use crate::app_state::AppState;
use crate::connect_dialog::shown_path;
use crate::shell::menu_items;

const FRAME: f64 = 1.0 / 60.0;

fn app() -> App<AppState> {
    App::new(AppSpec {
        init: AppState::blank,
        ..app_spec()
    })
}

fn runtime() -> Runtime<AppState> {
    let mut rt = app().headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..60 {
        rt.frame(FRAME);
    }
}

fn key(rt: &mut Runtime<AppState>, key: Key) {
    rt.key(KeyEvent::from(key));
    settle(rt);
}

fn command(rt: &mut Runtime<AppState>, letter: char) {
    rt.key(KeyEvent {
        key: Key::Command(letter),
        mods: Mods::CMD,
    });
    settle(rt);
}

fn status(rt: &Runtime<AppState>) -> String {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("connect-status"))
        .and_then(|element| element.text)
        .expect("the status line")
}

fn labelled(rt: &Runtime<AppState>, label: &str) -> Option<ElementInfo> {
    rt.elements()
        .into_iter()
        .find(|element| element.label.as_deref() == Some(label))
}

fn click(rt: &mut Runtime<AppState>, label: &str) {
    let element = labelled(rt, label).unwrap_or_else(|| panic!("no element labelled {label}"));
    let [x, y, width, height] = element.rect;
    rt.pointer_down(x + width / 2.0, y + height / 2.0);
    rt.pointer_up(x + width / 2.0, y + height / 2.0);
    settle(rt);
}

/// Open the palette, type a part of the entry and press Return.
fn open_from_palette(rt: &mut Runtime<AppState>) {
    command(rt, 'k');
    for character in "connect an".chars() {
        rt.key(KeyEvent::from(Key::Text(character.to_string())));
        rt.frame(FRAME);
    }
    key(rt, Key::Enter);
}

fn choice(rt: &Runtime<AppState>) -> Option<SetupChoice> {
    rt.state.connect_dialog.as_ref().map(|dialog| dialog.choice)
}

#[cfg(unix)]
#[test]
fn the_palette_opens_it_and_escape_closes_it() {
    let mut rt = runtime();
    open_from_palette(&mut rt);
    assert_eq!(choice(&rt), Some(SetupChoice::Prompt));
    assert!(rt.state.popup.is_none());
    key(&mut rt, Key::Escape);
    assert_eq!(choice(&rt), None);
}

#[cfg(unix)]
#[test]
fn picking_the_help_menu_item_opens_it() {
    let mut rt = runtime();
    let items = menu_items(rt.state.menu_state(), &[]);
    let item = items
        .iter()
        .find(|item| item.item_id() == "connect-agent")
        .expect("the menu item");
    let pick = item.action().expect("an action");
    rt.update(move |state, tx| pick.call(state, tx));
    settle(&mut rt);
    assert_eq!(choice(&rt), Some(SetupChoice::Prompt));
}

#[cfg(unix)]
#[test]
fn the_settings_button_opens_it_in_place_of_the_settings() {
    let mut rt = runtime();
    rt.update(|state, _| state.settings_dialog.show());
    settle(&mut rt);
    click(&mut rt, "Connect an Agent…");
    assert_eq!(choice(&rt), Some(SetupChoice::Prompt));
    assert!(!rt.state.settings_dialog.open);
}

#[cfg(unix)]
#[test]
fn the_settings_menu_item_opens_the_settings_in_its_place() {
    let mut rt = runtime();
    rt.update(|state, _| state.show_connect_agent());
    settle(&mut rt);
    let items = menu_items(rt.state.menu_state(), &[]);
    let item = items
        .iter()
        .find(|item| item.item_id() == "settings")
        .expect("the menu item");
    let pick = item.action().expect("an action");
    rt.update(move |state, tx| pick.call(state, tx));
    settle(&mut rt);
    assert_eq!(choice(&rt), None);
    assert!(rt.state.settings_dialog.open);
}

#[test]
fn a_replaced_executable_keeps_its_path() {
    assert_eq!(
        shown_path("/usr/bin/tabslinger (deleted)".into()),
        "/usr/bin/tabslinger"
    );
    assert_eq!(
        shown_path("/opt/a (deleted)/tabslinger".into()),
        "/opt/a (deleted)/tabslinger"
    );
}

#[test]
fn arrows_choose_and_copy_puts_that_text_on_the_clipboard() {
    let board = rune::clipboard::memory();
    let mut rt = runtime();
    rt.use_clipboard(&board);
    rt.update(|state, _| state.show_connect_agent());
    settle(&mut rt);
    let path = rt.state.connect_dialog.as_ref().expect("open").path.clone();

    key(&mut rt, Key::Right);
    assert_eq!(choice(&rt), Some(SetupChoice::ClaudeCode));
    click(&mut rt, "Copy");
    assert_eq!(
        board.text().expect("copied").as_str(),
        SetupChoice::ClaudeCode.text(&path)
    );
    assert!(labelled(&rt, "Copied").is_some());

    click(&mut rt, "Codex");
    assert_eq!(choice(&rt), Some(SetupChoice::Codex));
    assert!(
        labelled(&rt, "Copied").is_none(),
        "the new text is not copied"
    );
}

#[test]
fn the_switch_is_the_setting_and_keys_stay_out_of_the_song() {
    let mut rt = runtime();
    rt.update(|state, _| state.show_connect_agent());
    settle(&mut rt);
    key(&mut rt, Key::Text("3".into()));
    assert_eq!(rt.state.open.document().revision(), 0);
    click(&mut rt, "Allow agent edits");
    assert!(!rt.state.allow_agent_edits);
}

#[cfg(unix)]
#[test]
fn the_status_follows_a_client_that_connects_and_leaves() {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    // A socket path must be short.
    let folder = std::path::PathBuf::from(format!("/tmp/tsc-{}", std::process::id()));
    let socket = folder.join("s");
    let app = app();
    let watcher = crate::agents_watcher(app.handle());
    let server = tabslinger_mcp::serve_watching(
        &socket,
        Arc::new(|_| tabslinger_mcp::Response::failure("unused", "unused")),
        watcher,
    )
    .expect("serve");
    let mut rt = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.update(|state, _| state.show_connect_agent());
    settle(&mut rt);
    let until = |rt: &mut Runtime<AppState>, shown: &str| {
        let start = Instant::now();
        while status(rt) != shown {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "never showed {shown}"
            );
            std::thread::sleep(Duration::from_millis(5));
            rt.frame(FRAME);
        }
    };
    until(&mut rt, "No agent is connected yet.");

    let mut client = UnixStream::connect(&socket).expect("connect");
    client
        .write_all(b"{\"v\":1,\"tool\":\"agent_presence\",\"arguments\":{\"client\":\"Codex\"}}\n")
        .expect("announce");
    until(&mut rt, "Connected: Codex.");

    drop(client);
    until(&mut rt, "No agent is connected yet.");
    drop(server);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_socket_that_did_not_start_shows_why() {
    let mut rt = runtime();
    rt.update(|state, _| {
        state.agent_access.failure = Some("another TabSlinger is listening".into());
        state.show_connect_agent();
    });
    settle(&mut rt);
    assert_eq!(
        status(&rt),
        "Agents cannot connect: another TabSlinger is listening"
    );
}
