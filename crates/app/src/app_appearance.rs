//! The kit and frame colours for light and dark, and which of the two shows.

use std::cell::Cell;

use rune::ColorScheme;
use rune_kit::Kit;
use tabslinger_ui::{ChromeColors, ThemeRegistry};

use crate::app_settings::{AppSettings, ThemeChoice};

#[derive(Debug, Clone)]
struct ShownTheme {
    kit: Kit,
    chrome: ChromeColors,
    paper: Kit,
}

/// Light and dark themes for the current settings, and the OS appearance last seen.
#[derive(Debug, Clone)]
pub struct AppAppearance {
    choice: ThemeChoice,
    light: ShownTheme,
    dark: ShownTheme,
    /// Updated by the view from `Cx::system_dark` on every commit.
    system_dark: Cell<bool>,
}

impl AppAppearance {
    pub fn new(settings: &AppSettings, themes: &ThemeRegistry) -> Self {
        let shown = |dark: bool| {
            let named = themes.resolve(dark, &settings.light_theme, &settings.dark_theme);
            ShownTheme {
                kit: named.kit(),
                chrome: named.chrome(),
                paper: named.paper(),
            }
        };
        Self {
            choice: settings.theme,
            light: shown(false),
            dark: shown(true),
            system_dark: Cell::new(false),
        }
    }

    /// The same settings applied anew, keeping the OS appearance last seen.
    pub fn rebuilt(&self, settings: &AppSettings, themes: &ThemeRegistry) -> Self {
        let rebuilt = Self::new(settings, themes);
        rebuilt.observe_system_dark(self.system_dark.get());
        rebuilt
    }

    /// Record the OS appearance. The view calls this first, from `Cx::system_dark`.
    pub fn observe_system_dark(&self, system_dark: bool) {
        self.system_dark.set(system_dark);
    }

    /// True when the dark theme shows.
    pub fn is_dark(&self) -> bool {
        resolve_dark_mode(self.choice, self.system_dark.get())
    }

    pub fn kit(&self) -> &Kit {
        &self.shown().kit
    }

    pub fn chrome(&self) -> &ChromeColors {
        &self.shown().chrome
    }

    /// The kit of the score page.
    pub fn paper(&self) -> &Kit {
        &self.shown().paper
    }

    fn shown(&self) -> &ShownTheme {
        if self.is_dark() {
            &self.dark
        } else {
            &self.light
        }
    }
}

/// Whether the dark theme shows for a theme choice and the OS appearance.
pub fn resolve_dark_mode(choice: ThemeChoice, system_dark: bool) -> bool {
    match choice {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => system_dark,
    }
}

/// The window's native colour scheme (title bar, traffic lights) for a theme choice.
pub fn window_color_scheme(choice: ThemeChoice) -> ColorScheme {
    match choice {
        ThemeChoice::Light => ColorScheme::Light,
        ThemeChoice::Dark => ColorScheme::Dark,
        ThemeChoice::System => ColorScheme::System,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn appearance(settings: &AppSettings) -> AppAppearance {
        AppAppearance::new(settings, &ThemeRegistry::builtin())
    }

    #[test]
    fn system_follows_the_os_and_explicit_choices_do_not() {
        assert!(resolve_dark_mode(ThemeChoice::System, true));
        assert!(!resolve_dark_mode(ThemeChoice::System, false));
        assert!(resolve_dark_mode(ThemeChoice::Dark, false));
        assert!(!resolve_dark_mode(ThemeChoice::Light, true));
    }

    #[test]
    fn appearance_switches_theme_with_the_os_under_system() {
        let appearance = appearance(&AppSettings::default());
        appearance.observe_system_dark(true);
        assert!(appearance.kit().dark);
        appearance.observe_system_dark(false);
        assert!(!appearance.kit().dark);
    }

    #[test]
    fn a_chosen_theme_gives_its_own_accent_and_an_unknown_name_the_default() {
        let nord = appearance(&AppSettings {
            theme: ThemeChoice::Dark,
            dark_theme: "Nord Dark".into(),
            ..AppSettings::default()
        });
        let default = appearance(&AppSettings {
            theme: ThemeChoice::Dark,
            dark_theme: "Missing".into(),
            ..AppSettings::default()
        });
        assert_eq!(default.chrome().accent, rune::Color::srgb(0xf28519));
        assert_ne!(nord.chrome().accent, default.chrome().accent);
    }
}
