use std::collections::BTreeSet;

use rune::{Key, KeyEvent, MenuItem, Mods, Shortcut};

use super::*;
use crate::app_settings::Listening;
use crate::app_settings::ThemeChoice;

/// The key event of a cap such as "⌃⌥1", "⇧T", "[" or "Space".
fn pressed(cap: &str) -> KeyEvent {
    let mut mods = Mods::NONE;
    let mut name = cap;
    for (sign, held) in [
        ('⌃', Mods::CTRL),
        ('⌥', Mods::ALT),
        ('⇧', Mods::SHIFT),
        ('⌘', Mods::CMD),
    ] {
        if let Some(rest) = name.strip_prefix(sign) {
            (mods, name) = (mods.union(held), rest);
        }
    }
    let key = match name {
        "⌫" => Key::Backspace,
        "↩" => Key::Enter,
        "↑" => Key::Up,
        "↓" => Key::Down,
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

#[test]
fn every_editor_key_in_the_table_is_what_its_cap_presses() {
    for action in ACTIONS {
        let Run::Key(key) = action.run else {
            continue;
        };
        if action.keys.is_empty() {
            continue;
        }
        assert_eq!(
            tabslinger_ui::editor_key(&pressed(action.keys)),
            Some(key),
            "{}",
            action.id
        );
    }
}

#[test]
fn ids_are_unique_and_every_accelerator_parses() {
    let mut ids = BTreeSet::new();
    for action in ACTIONS {
        assert!(ids.insert(&action.id), "{} is listed twice", action.id);
        if let Some(accelerator) = action.accelerator {
            accelerator.parse::<Shortcut>().expect(accelerator);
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
        },
    }
}

#[test]
fn the_menus_list_every_action_of_their_groups_once() {
    let items = menu_items(menu_state(), &[]);
    let listed: Vec<&str> = flat(&items)
        .into_iter()
        .filter(|item| !item.is_separator())
        .map(MenuItem::item_id)
        .collect();
    for action in ACTIONS
        .iter()
        .filter(|action| action.group.menu().is_some())
    {
        let count = listed.iter().filter(|&&id| id == action.id).count();
        assert_eq!(count, 1, "{}", action.id);
    }
    assert!(!listed.contains(&"undo"), "the system menu has undo");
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
        },
        ..menu_state()
    });
    assert_eq!(middle, Vec::<String>::new());
}
