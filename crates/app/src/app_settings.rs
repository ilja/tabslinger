//! The appearance settings kept in `prefs.json`: the theme choice and the theme names.

use rune::prefs::{Prefs, PrefsError};
use tabslinger_ui::{DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME};

const THEME_KEY: &str = "theme";
const LIGHT_THEME_KEY: &str = "light_theme";
const DARK_THEME_KEY: &str = "dark_theme";

/// Whether the window follows the system appearance or keeps one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeChoice {
    /// The choices in the order the settings and the menu list them.
    pub const ALL: [Self; 3] = [Self::Light, Self::Dark, Self::System];

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|choice| choice.label().eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettings {
    pub theme: ThemeChoice,
    pub light_theme: String,
    pub dark_theme: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            light_theme: DEFAULT_LIGHT_THEME.to_owned(),
            dark_theme: DEFAULT_DARK_THEME.to_owned(),
        }
    }
}

impl AppSettings {
    /// The stored settings; a missing or unknown value takes its default.
    pub fn load(prefs: &Prefs) -> Self {
        let defaults = Self::default();
        Self {
            theme: prefs
                .get::<String>(THEME_KEY)
                .and_then(|name| ThemeChoice::from_name(&name))
                .unwrap_or(defaults.theme),
            light_theme: prefs.get(LIGHT_THEME_KEY).unwrap_or(defaults.light_theme),
            dark_theme: prefs.get(DARK_THEME_KEY).unwrap_or(defaults.dark_theme),
        }
    }

    /// A failed write keeps the new values for this run.
    pub fn save(&self, prefs: &mut Prefs) {
        let _: Result<(), PrefsError> = prefs.set(THEME_KEY, &self.theme.label().to_lowercase());
        let _: Result<(), PrefsError> = prefs.set(LIGHT_THEME_KEY, &self.light_theme);
        let _: Result<(), PrefsError> = prefs.set(DARK_THEME_KEY, &self.dark_theme);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_load_again_and_an_unknown_choice_follows_the_system() {
        let mut prefs = Prefs::memory();
        assert_eq!(AppSettings::load(&prefs), AppSettings::default());

        let settings = AppSettings {
            theme: ThemeChoice::Dark,
            light_theme: "Framer Light".into(),
            dark_theme: "Nord Dark".into(),
        };
        settings.save(&mut prefs);
        assert_eq!(AppSettings::load(&prefs), settings);

        prefs.set(THEME_KEY, "sepia").expect("memory prefs");
        assert_eq!(AppSettings::load(&prefs).theme, ThemeChoice::System);
    }
}
