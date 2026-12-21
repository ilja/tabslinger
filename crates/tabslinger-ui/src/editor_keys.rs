//! Mapping platform key events to the editor's keys.

use rune::Key;
use tabslinger_core::EditorKey;

/// The editor key for a Rune key event, or None to let Rune handle it.
pub fn editor_key(event: &rune::KeyEvent) -> Option<EditorKey> {
    if event.is_command('z') {
        return Some(if event.mods.shift {
            EditorKey::Redo
        } else {
            EditorKey::Undo
        });
    }
    if event.is_command('a') {
        return Some(EditorKey::SelectAll);
    }
    if event.mods.ctrl && !event.mods.alt && !event.mods.shift {
        let digit = match &event.key {
            Key::Text(text) => single_digit(text).filter(|digit| ('1'..='8').contains(digit)),
            Key::Command(digit) => ('1'..='8').contains(digit).then_some(*digit),
            _ => None,
        };
        if let Some(digit) = digit {
            return Some(EditorKey::NoteLength(digit as u8 - b'0'));
        }
    }
    if event.mods.cmd || event.mods.ctrl || event.mods.alt || event.mods.logo {
        return None;
    }
    match &event.key {
        Key::Left if event.mods.shift => Some(EditorKey::ExtendLeft),
        Key::Right if event.mods.shift => Some(EditorKey::ExtendRight),
        Key::Up | Key::Down if event.mods.shift => Some(EditorKey::ExtendString),
        Key::Escape => Some(EditorKey::ClearSelection),
        Key::Left => Some(EditorKey::Left),
        Key::Right => Some(EditorKey::Right),
        Key::Up => Some(EditorKey::Up),
        Key::Down => Some(EditorKey::Down),
        Key::Delete | Key::Backspace => Some(EditorKey::Delete),
        Key::Text(text) => text_key(text, event.mods.shift),
        _ => None,
    }
}

/// The character of a single-digit text key.
fn single_digit(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let digit = chars.next()?;
    if chars.next().is_some() || !digit.is_ascii_digit() {
        return None;
    }
    Some(digit)
}

/// Text keys that edit the tab, after modifiers have been filtered.
fn text_key(text: &str, shift: bool) -> Option<EditorKey> {
    match text {
        "[" => Some(EditorKey::Halve),
        "]" => Some(EditorKey::Double),
        "." => Some(EditorKey::Dot),
        "t" | "T" => Some(EditorKey::Tie),
        "r" | "R" => Some(EditorKey::Rest),
        " " => Some(EditorKey::Pad),
        _ if !shift => single_digit(text).map(|digit| EditorKey::Digit(digit as u8 - b'0')),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{KeyEvent, Mods};

    fn event(key: Key, mods: Mods) -> KeyEvent {
        KeyEvent { key, mods }
    }

    fn text(s: &str) -> KeyEvent {
        KeyEvent::from(Key::Text(s.into()))
    }

    #[test]
    fn undo_and_redo_follow_the_command_key() {
        assert_eq!(
            editor_key(&event(Key::Command('z'), Mods::CMD)),
            Some(EditorKey::Undo)
        );
        assert_eq!(
            editor_key(&event(Key::Command('z'), Mods::CMD.union(Mods::SHIFT))),
            Some(EditorKey::Redo)
        );
    }

    #[test]
    fn control_digits_set_note_lengths() {
        assert_eq!(
            editor_key(&event(Key::Text("1".into()), Mods::CTRL)),
            Some(EditorKey::NoteLength(1))
        );
        assert_eq!(
            editor_key(&event(Key::Command('4'), Mods::CMD.union(Mods::CTRL))),
            Some(EditorKey::NoteLength(4))
        );
        assert_eq!(
            editor_key(&event(Key::Command('8'), Mods::CTRL)),
            Some(EditorKey::NoteLength(8))
        );
        for digit in ["0", "9"] {
            assert_eq!(
                editor_key(&event(Key::Text(digit.into()), Mods::CTRL)),
                None,
                "ctrl+{digit}"
            );
            assert_eq!(
                editor_key(&event(
                    Key::Command(digit.chars().next().unwrap()),
                    Mods::CTRL
                )),
                None,
                "ctrl+command+{digit}"
            );
        }
        assert_eq!(editor_key(&event(Key::Command('1'), Mods::CMD)), None);
        assert_eq!(
            editor_key(&event(Key::Text("1".into()), Mods::CTRL.union(Mods::ALT))),
            None
        );
        assert_eq!(
            editor_key(&event(Key::Text("1".into()), Mods::CTRL.union(Mods::SHIFT))),
            None
        );
    }

    #[test]
    fn other_command_chords_are_left_to_rune() {
        assert_eq!(editor_key(&event(Key::Command('c'), Mods::CMD)), None);
        assert_eq!(editor_key(&event(Key::Text("a".into()), Mods::ALT)), None);
        assert_eq!(editor_key(&event(Key::Text("a".into()), Mods::LOGO)), None);
    }

    #[test]
    fn arrows_and_delete_map_to_moves() {
        assert_eq!(editor_key(&Key::Left.into()), Some(EditorKey::Left));
        assert_eq!(editor_key(&Key::Right.into()), Some(EditorKey::Right));
        assert_eq!(editor_key(&Key::Up.into()), Some(EditorKey::Up));
        assert_eq!(editor_key(&Key::Down.into()), Some(EditorKey::Down));
        assert_eq!(editor_key(&Key::Delete.into()), Some(EditorKey::Delete));
        assert_eq!(editor_key(&Key::Backspace.into()), Some(EditorKey::Delete));
    }

    #[test]
    fn selection_keys_extend_clear_and_select_all() {
        for (key, expected) in [
            (Key::Left, EditorKey::ExtendLeft),
            (Key::Right, EditorKey::ExtendRight),
            (Key::Up, EditorKey::ExtendString),
            (Key::Down, EditorKey::ExtendString),
        ] {
            assert_eq!(editor_key(&event(key, Mods::SHIFT)), Some(expected));
        }
        assert_eq!(
            editor_key(&Key::Escape.into()),
            Some(EditorKey::ClearSelection)
        );
        assert_eq!(
            editor_key(&event(Key::Command('a'), Mods::CMD)),
            Some(EditorKey::SelectAll)
        );
    }

    #[test]
    fn text_keys_drive_the_editor() {
        for digit in 0..=9 {
            let key = event(Key::Text(digit.to_string()), Mods::NONE);
            assert_eq!(
                editor_key(&key),
                Some(EditorKey::Digit(digit as u8)),
                "digit {digit}"
            );
        }
        assert_eq!(editor_key(&event(Key::Text("9".into()), Mods::SHIFT)), None);
        assert_eq!(
            editor_key(&event(Key::Text("1".into()), Mods::NONE)),
            Some(EditorKey::Digit(1))
        );
        assert_eq!(editor_key(&text("[")), Some(EditorKey::Halve));
        assert_eq!(editor_key(&text("]")), Some(EditorKey::Double));
        assert_eq!(editor_key(&text(".")), Some(EditorKey::Dot));
        assert_eq!(editor_key(&text("t")), Some(EditorKey::Tie));
        assert_eq!(editor_key(&text("T")), Some(EditorKey::Tie));
        assert_eq!(
            editor_key(&event(Key::Text("T".into()), Mods::SHIFT)),
            Some(EditorKey::Tie)
        );
        assert_eq!(editor_key(&text("r")), Some(EditorKey::Rest));
        assert_eq!(editor_key(&text("R")), Some(EditorKey::Rest));
        assert_eq!(editor_key(&text(" ")), Some(EditorKey::Pad));
        assert_eq!(editor_key(&text("x")), None);
        assert_eq!(editor_key(&text("12")), None);
        assert_eq!(editor_key(&Key::Enter.into()), None);
    }
}
