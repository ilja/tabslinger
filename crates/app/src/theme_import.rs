//! Importing a Rune theme file into the user's theme folder, and the settings an import selects.

use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use rune::{FileDialogOptions, FileDialogResult, Tx};
use tabslinger_ui::{NamedTheme, ThemeAppearance, parse_rune_theme_json};

use crate::app_settings::{AppSettings, ThemeChoice};
use crate::app_state::AppState;

const MAX_THEME_FILE_BYTES: u64 = 1024 * 1024;

/// Open the file dialog for a Rune theme. Without a data folder there is nowhere to keep the
/// theme, so the dialog does not open.
pub fn import_theme_dialog(state: &mut AppState, tx: &mut Tx) {
    let Some(themes_dir) = state.themes_dir.clone() else {
        state
            .settings_dialog
            .show_error("Themes cannot be imported without a data folder".to_owned());
        return;
    };
    let options = FileDialogOptions {
        title: "Import Rune Theme".into(),
        ..FileDialogOptions::default()
    }
    .filter("Rune Theme JSON", &["json"]);
    tx.open_file(
        options,
        move |state: &mut AppState, answer, _tx: &mut Tx| {
            import_theme_answer(state, answer, &themes_dir);
        },
    );
}

fn import_theme_answer(state: &mut AppState, answer: FileDialogResult, themes_dir: &Path) {
    let imported = match answer {
        Ok(Some(path)) => import_theme_file(&path, themes_dir),
        Ok(None) => return,
        Err(error) => Err(error.to_string()),
    };
    let imported = match imported {
        Ok(themes) => themes,
        Err(error) => {
            state.settings_dialog.show_error(error);
            return;
        }
    };
    let names = imported
        .iter()
        .map(|theme| theme.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let selection = imported_theme_selection(&imported, state.appearance.is_dark());
    state.themes.upsert_themes(imported);
    // Rebuilds the kits too: a re-import can keep the names with new colours.
    state.change_settings(|settings| selection.apply_to(settings));
    state
        .settings_dialog
        .show_notice(format!("Imported {names}"));
}

/// The settings an import sets: the names of the imported light and dark themes, and the
/// appearance to show when the file has only the other one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedThemeSelection {
    pub light_theme: Option<String>,
    pub dark_theme: Option<String>,
    pub theme: Option<ThemeChoice>,
}

/// Which settings an import of `imported` selects, given whether the dark theme shows now.
pub fn imported_theme_selection(
    imported: &[NamedTheme],
    dark_showing: bool,
) -> ImportedThemeSelection {
    let named = |appearance| {
        imported
            .iter()
            .find(|theme| theme.appearance == appearance)
            .map(|theme| theme.name.clone())
    };
    let light_theme = named(ThemeAppearance::Light);
    let dark_theme = named(ThemeAppearance::Dark);
    let theme = match (light_theme.is_some(), dark_theme.is_some(), dark_showing) {
        (true, false, true) => Some(ThemeChoice::Light),
        (false, true, false) => Some(ThemeChoice::Dark),
        _ => None,
    };
    ImportedThemeSelection {
        light_theme,
        dark_theme,
        theme,
    }
}

impl ImportedThemeSelection {
    fn apply_to(&self, settings: &mut AppSettings) {
        if let Some(name) = &self.light_theme {
            settings.light_theme.clone_from(name);
        }
        if let Some(name) = &self.dark_theme {
            settings.dark_theme.clone_from(name);
        }
        if let Some(theme) = self.theme {
            settings.theme = theme;
        }
    }
}

/// Validates a Rune theme file and copies it into `themes_dir` under a free name. An existing
/// theme file is never overwritten.
pub fn import_theme_file(source: &Path, themes_dir: &Path) -> Result<Vec<NamedTheme>, String> {
    let file = fs::File::open(source)
        .map_err(|error| format!("Failed to read theme {}: {error}", source.display()))?;
    let mut bytes = Vec::new();
    file.take(MAX_THEME_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Failed to read theme {}: {error}", source.display()))?;
    if bytes.len() as u64 > MAX_THEME_FILE_BYTES {
        return Err(format!(
            "Theme file {} exceeds the 1 MiB size limit",
            source.display()
        ));
    }
    let raw = String::from_utf8(bytes).map_err(|error| {
        format!(
            "Theme file {} is not valid UTF-8: {error}",
            source.display()
        )
    })?;
    let themes = parse_rune_theme_json(&raw, true)?;
    if let Some(theme) = themes.iter().find(|theme| theme.takes_default_name()) {
        return Err(format!(
            "“{}” is the name of a built-in theme. Rename the theme in the file and import it again.",
            theme.name
        ));
    }
    let slug: String = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .chars()
        .filter(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_'))
        .collect();
    let slug = if slug.is_empty() {
        "custom-theme"
    } else {
        &slug
    };
    let dest = unique_theme_destination(themes_dir, slug);
    write_theme_file(&dest, raw.as_bytes())?;
    Ok(themes)
}

fn unique_theme_destination(themes_dir: &Path, slug: &str) -> PathBuf {
    let candidate = themes_dir.join(format!("{slug}.json"));
    if !candidate.exists() {
        return candidate;
    }
    for index in 2u32.. {
        let next = themes_dir.join(format!("{slug}-{index}.json"));
        if !next.exists() {
            return next;
        }
    }
    themes_dir.join(format!("{slug}-copy.json"))
}

/// Writes through a temporary file beside `dest`, so a reader never sees a half-written theme.
fn write_theme_file(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = dest
        .parent()
        .ok_or_else(|| format!("Invalid theme path: {}", dest.display()))?;
    fs::create_dir_all(dir)
        .map_err(|error| format!("Failed to create directory {}: {error}", dir.display()))?;
    let name = dest
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("theme.json");
    let temporary = dir.join(format!(".{name}.tmp"));
    fs::write(&temporary, bytes)
        .map_err(|error| format!("Failed to write {}: {error}", temporary.display()))?;
    fs::rename(&temporary, dest).map_err(|error| {
        let _ = fs::remove_file(&temporary);
        format!("Failed to save theme {}: {error}", dest.display())
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::test_dir::TestDir;

    fn named(src: &str) -> Vec<NamedTheme> {
        parse_rune_theme_json(src, true).expect("parse theme")
    }

    #[test]
    fn valid_import_copies_the_file_into_the_themes_folder() {
        let dir = TestDir::new();
        let themes_dir = dir.path().join("themes");
        let source = dir.path().join("Paper Light!.json");
        let raw = r##"{"name":"Paper","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#2045ff"}}"##;
        fs::write(&source, raw).expect("write theme");

        let imported = import_theme_file(&source, &themes_dir).expect("import theme");

        assert_eq!(imported.len(), 1);
        assert!(imported[0].is_user);
        assert_eq!(imported[0].appearance, ThemeAppearance::Light);
        assert_eq!(
            fs::read_to_string(themes_dir.join("PaperLight.json")).expect("read copy"),
            raw
        );
    }

    #[test]
    fn a_theme_named_like_a_default_is_refused() {
        let dir = TestDir::new();
        let themes_dir = dir.path().join("themes");
        let source = dir.path().join("mine.json");
        let raw = r##"{"name":"Default Dark","dark":{"editor-bg":"#000000","editor-fg":"#eeeeee","accent":"#2045ff"}}"##;
        fs::write(&source, raw).expect("write theme");

        let error = import_theme_file(&source, &themes_dir).expect_err("refused");

        assert!(error.contains("Default Dark"), "{error}");
        assert!(!themes_dir.exists());
    }

    #[test]
    fn invalid_theme_writes_nothing() {
        let dir = TestDir::new();
        let themes_dir = dir.path().join("themes");
        let source = dir.path().join("broken.json");
        fs::write(&source, "{invalid").expect("write invalid JSON");

        assert!(import_theme_file(&source, &themes_dir).is_err());
        assert!(!themes_dir.exists());
    }

    #[test]
    fn same_name_twice_keeps_both_files() {
        let dir = TestDir::new();
        let themes_dir = dir.path().join("themes");
        let first = dir.path().join("My Theme.json");
        let second = dir.path().join("MyTheme.json");
        let raw_a = r##"{"name":"Theme A","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#2045ff"}}"##;
        let raw_b = r##"{"name":"Theme B","light":{"editor-bg":"#fafafa","editor-fg":"#222222","accent":"#2045ff"}}"##;
        fs::write(&first, raw_a).expect("write first");
        fs::write(&second, raw_b).expect("write second");

        import_theme_file(&first, &themes_dir).expect("import first");
        import_theme_file(&second, &themes_dir).expect("import second");

        assert_eq!(
            fs::read_to_string(themes_dir.join("MyTheme.json")).expect("read first"),
            raw_a
        );
        assert_eq!(
            fs::read_to_string(themes_dir.join("MyTheme-2.json")).expect("read second"),
            raw_b
        );
    }

    #[test]
    fn a_light_only_import_while_dark_shows_switches_to_light() {
        let imported = named(
            r##"{"name":"Paper","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#2045ff"}}"##,
        );

        let selection = imported_theme_selection(&imported, true);

        assert_eq!(
            selection,
            ImportedThemeSelection {
                light_theme: Some("Paper".to_owned()),
                dark_theme: None,
                theme: Some(ThemeChoice::Light),
            }
        );
    }

    #[test]
    fn a_dark_only_import_while_light_shows_switches_to_dark() {
        let imported = named(
            r##"{"name":"Night","dark":{"editor-bg":"#000000","editor-fg":"#eeeeee","accent":"#2045ff"}}"##,
        );

        let selection = imported_theme_selection(&imported, false);

        assert_eq!(selection.dark_theme.as_deref(), Some("Night"));
        assert_eq!(selection.theme, Some(ThemeChoice::Dark));
    }

    #[test]
    fn a_theme_of_the_showing_appearance_keeps_the_mode() {
        let imported = named(
            r##"{"name":"Paper","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#2045ff"}}"##,
        );

        assert_eq!(imported_theme_selection(&imported, false).theme, None);
    }

    #[test]
    fn a_file_with_both_appearances_selects_both_and_keeps_the_mode() {
        let imported = named(
            r##"{"name":"Sample","light":{"editor-bg":"#ffffff","editor-fg":"#111111","accent":"#2045ff"},"dark":{"editor-bg":"#000000","editor-fg":"#eeeeee","accent":"#2045ff"}}"##,
        );

        let selection = imported_theme_selection(&imported, true);

        assert_eq!(selection.light_theme.as_deref(), Some("Sample Light"));
        assert_eq!(selection.dark_theme.as_deref(), Some("Sample Dark"));
        assert_eq!(selection.theme, None);
    }
}
