use std::collections::BTreeSet;

use rune::{Key, KeyEvent, KeyPlatform, MenuItem, Mods, Shortcut};
use tabslinger_ui::{editor_key_on, key_names_on};

use super::*;
use crate::app_settings::Listening;
use crate::app_settings::ThemeChoice;

const PLATFORMS: [KeyPlatform; 3] = [KeyPlatform::Mac, KeyPlatform::Linux, KeyPlatform::Windows];

/// The modifiers of a cap such as "⌃⌥1" as `platform` reports them, and the rest of the cap.
/// Off the Mac, ⌘ and ⌃ are the one Ctrl key, which reports as both.
fn held(platform: KeyPlatform, cap: &str) -> (Mods, &str) {
    let ctrl = Mods::CMD.union(Mods::CTRL);
    let (command, control) = match platform {
        KeyPlatform::Mac => (Mods::CMD.union(Mods::LOGO), Mods::CTRL),
        KeyPlatform::Linux | KeyPlatform::Windows => (ctrl, ctrl),
    };
    let signs = [
        ('⌃', control),
        ('⌥', Mods::ALT),
        ('⇧', Mods::SHIFT),
        ('⌘', command),
    ];
    let mut mods = Mods::NONE;
    let mut name = cap;
    for (sign, held) in signs {
        if let Some(rest) = name.strip_prefix(sign) {
            (mods, name) = (mods.union(held), rest);
        }
    }
    (mods, name)
}

/// The key event of a cap such as "⌃⌥1", "⇧T", "[" or "Space" on `platform`.
fn pressed(platform: KeyPlatform, cap: &str) -> KeyEvent {
    let (mods, name) = held(platform, cap);
    let key = match name {
        "⌫" => Key::Backspace,
        "↩" => Key::Enter,
        "↑" => Key::Up,
        "↓" => Key::Down,
        "F4" => Key::Function(4),
        "Space" => Key::Text(" ".into()),
        letter if mods.cmd => Key::Command(
            letter
                .chars()
                .next()
                .expect("a letter")
                .to_ascii_lowercase(),
        ),
        letter if mods.shift => Key::Text(letter.into()),
        letter => Key::Text(letter.to_ascii_lowercase()),
    };
    KeyEvent { key, mods }
}

/// The accelerator a cap names on `platform`.
fn chord(platform: KeyPlatform, cap: &str) -> Shortcut {
    let (mods, name) = held(platform, cap);
    let key = match name {
        "⌫" => "backspace",
        "↩" => "enter",
        "↑" => "up",
        "↓" => "down",
        "+" => "=",
        "−" => "-",
        name => name,
    };
    let words = [
        (mods.logo, "super+"),
        (mods.ctrl, "ctrl+"),
        (mods.alt, "alt+"),
        (mods.shift, "shift+"),
    ];
    let held: String = words
        .into_iter()
        .filter_map(|(on, word)| on.then_some(word))
        .collect();
    Shortcut::parse_on(&format!("{held}{key}"), platform).expect(cap)
}

/// The listed actions of `platform` that have a key.
fn keyed(platform: KeyPlatform) -> impl Iterator<Item = &'static Action> {
    actions_on(platform).filter(|action| !action.keys.is_empty())
}

#[test]
fn every_editor_key_in_the_table_is_what_its_cap_presses() {
    for platform in PLATFORMS {
        for action in keyed(platform) {
            let expected = match action.run {
                Run::Key(key) => Some(key),
                // The window takes Shift+Space before the editor sees a space.
                Run::Call(_) if action.id == "play-stop" => continue,
                Run::Call(_) | Run::Course(_) => None,
            };
            assert_eq!(
                editor_key_on(platform, &pressed(platform, action.keys)),
                expected,
                "{} on {platform:?}",
                action.id
            );
        }
    }
}

#[test]
fn no_two_actions_share_a_key_on_any_platform() {
    for platform in PLATFORMS {
        let mut taken: Vec<(KeyEvent, &str)> = Vec::new();
        for action in keyed(platform) {
            let event = pressed(platform, action.keys);
            let other = taken.iter().find(|(key, _)| *key == event);
            assert_eq!(other, None, "{} on {platform:?}", action.id);
            taken.push((event, &action.id));
        }
    }
}

#[test]
fn every_accelerator_is_the_key_its_cap_shows() {
    for platform in PLATFORMS {
        for action in actions_on(platform) {
            let Some(accelerator) = action.accelerator else {
                continue;
            };
            assert_eq!(
                Shortcut::parse_on(accelerator, platform).expect(accelerator),
                chord(platform, action.keys),
                "{} on {platform:?}",
                action.id
            );
        }
    }
}

#[test]
fn only_the_mac_leaves_quit_to_the_system() {
    let quit = |platform| {
        actions_on(platform)
            .find(|action| action.id == "quit")
            .map(|action| (&*action.label, key_names_on(platform, action.keys)))
    };
    assert_eq!(quit(KeyPlatform::Mac), None);
    assert_eq!(quit(KeyPlatform::Linux), Some(("Quit", "Ctrl+Q".into())));
    assert_eq!(quit(KeyPlatform::Windows), Some(("Exit", "Alt+F4".into())));
}

#[test]
fn ids_are_unique() {
    for platform in PLATFORMS {
        let mut ids = BTreeSet::new();
        for action in actions_on(platform) {
            assert!(ids.insert(&action.id), "{} is listed twice", action.id);
        }
    }
}

fn flat(items: &[MenuItem<AppState>]) -> Vec<&MenuItem<AppState>> {
    items
        .iter()
        .flat_map(|item| match item.children() {
            Some(children) => flat(children),
            None => vec![item],
        })
        .collect()
}

fn menu_state() -> MenuState {
    MenuState {
        allow_agent_edits: true,
        theme: ThemeChoice::System,
        looping: false,
        metronome: false,
        count_in: false,
        follow_playhead: true,
        listening: Listening::AsWritten,
        place: SongPlace {
            track: 0,
            tracks: 1,
            bars: 4,
            voices_enabled: false,
            can_undo: true,
            can_redo: true,
            can_select_all: true,
        },
        bar: Default::default(),
    }
}

#[test]
fn the_menus_list_every_action_of_their_groups_once() {
    for platform in PLATFORMS {
        listed_once(platform);
    }
}

fn listed_once(platform: KeyPlatform) {
    let items = menu_items_on(platform, menu_state(), &[]);
    let listed: Vec<&str> = flat(&items)
        .into_iter()
        .filter(|item| !item.is_separator())
        .map(MenuItem::item_id)
        .collect();
    for action in actions_on(platform).filter(|action| action.group.menu_on(platform).is_some()) {
        let count = listed.iter().filter(|&&id| id == action.id).count();
        assert_eq!(count, 1, "{} on {platform:?}", action.id);
    }
}

#[test]
fn the_edit_menu_has_undo_redo_and_select_all_only_where_the_system_menu_lacks_them() {
    let entries = |platform, state| {
        menu_items_on(platform, state, &[])
            .iter()
            .filter(|item| ["undo", "redo", "select-all"].contains(&item.item_id()))
            .map(|item| (item.item_id().to_string(), item.is_enabled()))
            .collect::<Vec<_>>()
    };
    let none_to_redo = MenuState {
        place: SongPlace {
            can_redo: false,
            ..menu_state().place
        },
        ..menu_state()
    };

    assert_eq!(entries(KeyPlatform::Mac, menu_state()), []);
    for platform in [KeyPlatform::Linux, KeyPlatform::Windows] {
        assert_eq!(
            entries(platform, none_to_redo),
            [
                ("undo".to_string(), true),
                ("redo".to_string(), false),
                ("select-all".to_string(), true),
            ]
        );
    }
}

#[test]
fn track_items_dim_at_the_ends_and_voices_until_enabled() {
    let dimmed = |state: MenuState| {
        let items = menu_items(state, &[]);
        flat(&items)
            .into_iter()
            .filter(|item| !item.is_separator() && !item.is_enabled())
            .map(|item| item.item_id().to_string())
            .filter(|id| id != "recent-clear")
            .collect::<Vec<_>>()
    };
    let one_track = dimmed(menu_state());
    for id in ["track-up", "track-down", "delete-track", "voice-2"] {
        assert!(one_track.contains(&id.to_string()), "{id}: {one_track:?}");
    }
    let middle = dimmed(MenuState {
        place: SongPlace {
            track: 1,
            tracks: 3,
            bars: 4,
            voices_enabled: true,
            ..menu_state().place
        },
        ..menu_state()
    });
    assert_eq!(middle, Vec::<String>::new());
}

#[test]
fn only_where_agents_can_connect_is_the_setup_offered() {
    let offered = |platform| actions_on(platform).any(|action| action.id == "connect-agent");
    assert!(offered(KeyPlatform::Mac));
    assert!(offered(KeyPlatform::Linux));
    assert!(!offered(KeyPlatform::Windows));
}
