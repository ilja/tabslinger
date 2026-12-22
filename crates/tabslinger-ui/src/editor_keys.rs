//! Mapping platform key events to the editor's keys.

use rune::{Key, KeyPlatform};
use tabslinger_core::{Attack, EditorKey, LensKind, Toggle};

/// The editor key for a Rune key event, or None to let Rune handle it.
pub fn editor_key(event: &rune::KeyEvent) -> Option<EditorKey> {
    editor_key_on(KeyPlatform::current(), event)
}

/// The editor key for an event that `platform` reports.
pub fn editor_key_on(platform: KeyPlatform, event: &rune::KeyEvent) -> Option<EditorKey> {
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
    if event.mods.ctrl && !event.mods.shift {
        let digit = match &event.key {
            Key::Text(text) => single_digit(text),
            Key::Command(digit) => Some(*digit),
            _ => None,
        };
        match (digit, event.mods.alt) {
            (Some(digit @ '1'..='8'), false) => {
                return Some(EditorKey::NoteLength(digit as u8 - b'0'));
            }
            (Some(digit @ '1'..='4'), true) => return Some(EditorKey::Voice(digit as u8 - b'0')),
            _ => {}
        }
    }
    if event.mods.cmd && event.mods.shift && !event.mods.alt {
        match event.key {
            Key::Up => return Some(EditorKey::PreviousTrack),
            Key::Down => return Some(EditorKey::NextTrack),
            _ => {}
        }
    }
    // Off the Mac the one Ctrl key sets both `cmd` and `ctrl`.
    let control_too = platform == KeyPlatform::Mac && event.mods.ctrl;
    if event.mods.cmd && !control_too && !event.mods.alt {
        let shift = event.mods.shift;
        match event.key {
            Key::Enter if shift => return Some(EditorKey::InsertBarBefore),
            Key::Enter => return Some(EditorKey::InsertBarAfter),
            Key::Delete | Key::Backspace if shift => return Some(EditorKey::DeleteBar),
            Key::Delete | Key::Backspace => return Some(EditorKey::ClearBar),
            _ => {}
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
        " " => shift.then_some(EditorKey::Pad),
        "/" => Some(EditorKey::Lens(LensKind::Tuplet)),
        ">" => Some(EditorKey::Toggle(Toggle::Accent)),
        "<" => Some(EditorKey::Toggle(Toggle::Hairpin)),
        "'" => Some(EditorKey::Toggle(Toggle::Staccato)),
        _ => letter_key(&text.to_ascii_lowercase(), shift).or_else(|| {
            let digit = single_digit(text).filter(|_| !shift)?;
            Some(EditorKey::Digit(digit as u8 - b'0'))
        }),
    }
}

/// The key of a letter. An upper case letter without Shift (Caps Lock) counts as unshifted.
fn letter_key(letter: &str, shift: bool) -> Option<EditorKey> {
    let key = match (letter, shift) {
        ("t", true) => EditorKey::Toggle(Toggle::Trill),
        ("r", true) => EditorKey::Toggle(Toggle::TremoloPicking),
        ("k", true) => EditorKey::Toggle(Toggle::Attack(Attack::Pop)),
        ("u", true) => EditorKey::Lens(LensKind::Rasgueado),
        ("p", true) => EditorKey::Lens(LensKind::Scrape),
        ("v", true) => EditorKey::Lens(LensKind::Swell),
        ("w", true) => EditorKey::Lens(LensKind::Wah),
        ("x", true) => EditorKey::Lens(LensKind::Rake),
        ("b", true) => EditorKey::Lens(LensKind::Barre),
        ("i", true) => EditorKey::Toggle(Toggle::AlternatePicking),
        ("o", true) => EditorKey::Lens(LensKind::Octave),
        ("f", true) => EditorKey::Lens(LensKind::RightFinger),
        ("a", true) => EditorKey::StringChord(1),
        ("s", true) => EditorKey::StringChord(2),
        ("d", true) => EditorKey::StringChord(3),
        ("g", true) => EditorKey::StringChord(5),
        ("h", true) => EditorKey::StringChord(6),
        (_, true) => return None,
        ("t", false) => EditorKey::Tie,
        ("r", false) => EditorKey::Rest,
        ("k", false) => EditorKey::Toggle(Toggle::Attack(Attack::Slap)),
        ("u", false) => EditorKey::Toggle(Toggle::Strum),
        ("f", false) => EditorKey::Lens(LensKind::LeftFinger),
        ("a", false) => EditorKey::Toggle(Toggle::Attack(Attack::Tap)),
        ("b", false) => EditorKey::Lens(LensKind::Bend),
        ("c", false) => EditorKey::Lens(LensKind::Sound),
        ("d", false) => EditorKey::Lens(LensKind::Dynamic),
        ("e", false) => EditorKey::Lens(LensKind::Arpeggio),
        ("g", false) => EditorKey::Lens(LensKind::Grace),
        ("h", false) => EditorKey::Toggle(Toggle::HammerPull),
        ("i", false) => EditorKey::Toggle(Toggle::PickStroke),
        ("l", false) => EditorKey::Toggle(Toggle::LetRing),
        ("m", false) => EditorKey::Toggle(Toggle::Fermata),
        ("n", false) => EditorKey::Lens(LensKind::Harmonic),
        ("o", false) => EditorKey::Toggle(Toggle::Ghost),
        ("p", false) => EditorKey::Toggle(Toggle::PalmMute),
        ("s", false) => EditorKey::Lens(LensKind::Slide),
        ("v", false) => EditorKey::Toggle(Toggle::Vibrato),
        ("w", false) => EditorKey::Lens(LensKind::Whammy),
        ("x", false) => EditorKey::Toggle(Toggle::Dead),
        _ => return None,
    };
    Some(key)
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
            editor_key(&event(Key::Text("5".into()), Mods::CTRL.union(Mods::ALT))),
            None
        );
        assert_eq!(
            editor_key(&event(Key::Text("1".into()), Mods::CTRL.union(Mods::SHIFT))),
            None
        );
    }

    #[test]
    fn voice_and_track_chords() {
        for voice in 1..=4_u8 {
            let key = event(Key::Text(voice.to_string()), Mods::CTRL.union(Mods::ALT));
            assert_eq!(editor_key(&key), Some(EditorKey::Voice(voice)));
        }
        let cmd_shift = Mods::CMD.union(Mods::SHIFT);
        assert_eq!(
            editor_key(&event(Key::Up, cmd_shift)),
            Some(EditorKey::PreviousTrack)
        );
        assert_eq!(
            editor_key(&event(Key::Down, cmd_shift)),
            Some(EditorKey::NextTrack)
        );
        assert_eq!(editor_key(&event(Key::Up, Mods::CMD)), None);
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
    fn technique_keys_toggle_or_open_a_lens() {
        use LensKind as Lens;
        let unshifted = [
            ("h", EditorKey::Toggle(Toggle::HammerPull)),
            ("s", EditorKey::Lens(Lens::Slide)),
            ("b", EditorKey::Lens(Lens::Bend)),
            ("c", EditorKey::Lens(Lens::Sound)),
            ("w", EditorKey::Lens(Lens::Whammy)),
            ("v", EditorKey::Toggle(Toggle::Vibrato)),
            ("g", EditorKey::Lens(Lens::Grace)),
            ("n", EditorKey::Lens(Lens::Harmonic)),
            ("a", EditorKey::Toggle(Toggle::Attack(Attack::Tap))),
            ("p", EditorKey::Toggle(Toggle::PalmMute)),
            ("l", EditorKey::Toggle(Toggle::LetRing)),
            ("x", EditorKey::Toggle(Toggle::Dead)),
            ("o", EditorKey::Toggle(Toggle::Ghost)),
            ("k", EditorKey::Toggle(Toggle::Attack(Attack::Slap))),
            ("u", EditorKey::Toggle(Toggle::Strum)),
            ("f", EditorKey::Lens(Lens::LeftFinger)),
            ("d", EditorKey::Lens(Lens::Dynamic)),
            ("e", EditorKey::Lens(Lens::Arpeggio)),
            ("m", EditorKey::Toggle(Toggle::Fermata)),
            ("i", EditorKey::Toggle(Toggle::PickStroke)),
        ];
        for (letter, expected) in unshifted {
            assert_eq!(editor_key(&text(letter)), Some(expected), "{letter}");
            let caps_lock = text(&letter.to_uppercase());
            assert_eq!(editor_key(&caps_lock), Some(expected), "{letter}");
        }
        for (letter, expected) in [
            ("T", EditorKey::Toggle(Toggle::Trill)),
            ("K", EditorKey::Toggle(Toggle::Attack(Attack::Pop))),
            ("U", EditorKey::Lens(Lens::Rasgueado)),
            ("P", EditorKey::Lens(Lens::Scrape)),
            ("V", EditorKey::Lens(Lens::Swell)),
            ("W", EditorKey::Lens(Lens::Wah)),
            ("X", EditorKey::Lens(Lens::Rake)),
            ("R", EditorKey::Toggle(Toggle::TremoloPicking)),
            ("F", EditorKey::Lens(Lens::RightFinger)),
            ("A", EditorKey::StringChord(1)),
            ("S", EditorKey::StringChord(2)),
            ("D", EditorKey::StringChord(3)),
            ("G", EditorKey::StringChord(5)),
            ("H", EditorKey::StringChord(6)),
            ("B", EditorKey::Lens(Lens::Barre)),
            ("I", EditorKey::Toggle(Toggle::AlternatePicking)),
            ("O", EditorKey::Lens(Lens::Octave)),
        ] {
            let shifted = event(Key::Text(letter.into()), Mods::SHIFT);
            assert_eq!(editor_key(&shifted), Some(expected), "Shift+{letter}");
        }
        // Shift changes which symbol a key types, so symbols count with or without it.
        for (symbol, expected) in [
            (">", EditorKey::Toggle(Toggle::Accent)),
            ("<", EditorKey::Toggle(Toggle::Hairpin)),
            ("'", EditorKey::Toggle(Toggle::Staccato)),
            ("/", EditorKey::Lens(Lens::Tuplet)),
        ] {
            assert_eq!(editor_key(&text(symbol)), Some(expected), "{symbol}");
            let shifted = event(Key::Text(symbol.into()), Mods::SHIFT);
            assert_eq!(editor_key(&shifted), Some(expected), "{symbol}");
        }
        assert_eq!(editor_key(&event(Key::Command('h'), Mods::CMD)), None);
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
            Some(EditorKey::Toggle(Toggle::Trill))
        );
        assert_eq!(editor_key(&text("r")), Some(EditorKey::Rest));
        assert_eq!(editor_key(&text("R")), Some(EditorKey::Rest));
        assert_eq!(editor_key(&text(" ")), None, "the window plays");
        let mut shifted = text(" ");
        shifted.mods = rune::Mods::SHIFT;
        assert_eq!(editor_key(&shifted), Some(EditorKey::Pad));
        assert_eq!(editor_key(&text("q")), None);
        assert_eq!(editor_key(&text("12")), None);
        assert_eq!(editor_key(&Key::Enter.into()), None);
    }
}
