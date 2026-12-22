//! Key names as this platform writes them. The app's texts hold the Mac signs.

use std::borrow::Cow;

use rune::KeyPlatform;

/// `keys` such as "⇧⌘S", in words off the Mac.
pub fn key_names(keys: &str) -> Cow<'_, str> {
    key_names_on(KeyPlatform::current(), keys)
}

/// `keys` as `platform` writes them.
pub fn key_names_on(platform: KeyPlatform, keys: &str) -> Cow<'_, str> {
    match platform {
        KeyPlatform::Mac => Cow::Borrowed(keys),
        KeyPlatform::Linux | KeyPlatform::Windows => Cow::Owned(in_words(keys)),
    }
}

/// "⇧⌘S" as "Ctrl+Shift+S". The signs lead the text; Ctrl, Alt, Shift is their order.
fn in_words(keys: &str) -> String {
    let rest = keys.trim_start_matches(['⌘', '⌃', '⌥', '⇧', ' ']);
    let signs = &keys[..keys.len() - rest.len()];
    let modifiers = [
        (['⌘', '⌃'].as_slice(), "Ctrl+"),
        (['⌥'].as_slice(), "Alt+"),
        (['⇧'].as_slice(), "Shift+"),
    ];
    let held: String = modifiers
        .into_iter()
        .filter(|(of, _)| signs.contains(*of))
        .map(|(_, word)| word)
        .collect();
    let key = rest.replace('⌫', "Backspace").replace('↩', "Enter");
    format!("{held}{key}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_signs_become_words_in_the_usual_order() {
        for (signs, words) in [
            ("⇧⌘S", "Ctrl+Shift+S"),
            ("⌃⌥1–4", "Ctrl+Alt+1–4"),
            ("⇧ ← →", "Shift+← →"),
            ("⇧A S D G H", "Shift+A S D G H"),
            ("⌫", "Backspace"),
            ("⇧⌘↩", "Ctrl+Shift+Enter"),
            ("⌘+", "Ctrl++"),
            ("B", "B"),
        ] {
            assert_eq!(in_words(signs), words, "{signs}");
        }
    }
}
