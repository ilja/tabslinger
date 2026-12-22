//! The appearance settings kept in `prefs.json`: the theme choice and the theme names.

use rune::prefs::{Prefs, PrefsError};
use tabslinger_pdf::Paper;
use tabslinger_sound::AmpSound;
use tabslinger_ui::{DEFAULT_DARK_THEME, DEFAULT_LIGHT_THEME};

use crate::zoom::Zoom;

const THEME_KEY: &str = "theme";
const LIGHT_THEME_KEY: &str = "light_theme";
const DARK_THEME_KEY: &str = "dark_theme";
const ZOOM_KEY: &str = "zoom";
const STRING_KEYS_KEY: &str = "string_keys";
const SOUND_TYPING_KEY: &str = "sound_typing";
const LOOP_KEY: &str = "loop_playback";
const METRONOME_KEY: &str = "metronome";
const COUNT_IN_KEY: &str = "count_in";
const VOLUME_KEY: &str = "playback_volume";
const FOLLOW_KEY: &str = "follow_playhead";
const PAPER_KEY: &str = "paper";

/// Which sound is heard, over what the song says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Listening {
    #[default]
    AsWritten,
    Clean,
    Distorted,
}

impl Listening {
    /// The choices in the order the transport and the menu list them.
    pub const ALL: [Self; 3] = [Self::AsWritten, Self::Clean, Self::Distorted];

    /// The word an agent reads.
    pub fn name(self) -> &'static str {
        match self {
            Self::AsWritten => "as_written",
            Self::Clean => "clean",
            Self::Distorted => "distorted",
        }
    }

    /// The amp every track plays through; None for the written ones.
    pub fn amp(self) -> Option<AmpSound> {
        match self {
            Self::AsWritten => None,
            Self::Clean => Some(AmpSound::Clean),
            Self::Distorted => Some(AmpSound::Distorted),
        }
    }
}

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
    pub zoom: Zoom,
    /// A to H after a fret number move it to a string.
    pub string_keys: bool,
    /// A typed note is heard.
    pub sound_typing: bool,
    pub looping: bool,
    pub metronome: bool,
    /// A bar of clicks before play.
    pub count_in: bool,
    /// How loud playback is, 0 to 100.
    pub volume: u8,
    /// The score scrolls with the playhead.
    pub follow_playhead: bool,
    /// What a PDF and a print are made for.
    pub paper: Paper,
    /// Never stored: a forgotten switch would make songs sound wrong for no visible reason.
    pub listening: Listening,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::default(),
            light_theme: DEFAULT_LIGHT_THEME.to_owned(),
            dark_theme: DEFAULT_DARK_THEME.to_owned(),
            zoom: Zoom::default(),
            string_keys: false,
            sound_typing: true,
            looping: false,
            metronome: false,
            count_in: false,
            volume: 80,
            follow_playhead: true,
            paper: Paper::default(),
            listening: Listening::AsWritten,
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
            zoom: prefs.get(ZOOM_KEY).map_or(defaults.zoom, Zoom::nearest),
            string_keys: prefs.get(STRING_KEYS_KEY).unwrap_or(defaults.string_keys),
            sound_typing: prefs.get(SOUND_TYPING_KEY).unwrap_or(defaults.sound_typing),
            looping: prefs.get(LOOP_KEY).unwrap_or(defaults.looping),
            metronome: prefs.get(METRONOME_KEY).unwrap_or(defaults.metronome),
            count_in: prefs.get(COUNT_IN_KEY).unwrap_or(defaults.count_in),
            volume: prefs.get(VOLUME_KEY).unwrap_or(defaults.volume).min(100),
            follow_playhead: prefs.get(FOLLOW_KEY).unwrap_or(defaults.follow_playhead),
            paper: prefs
                .get::<String>(PAPER_KEY)
                .and_then(|name| Paper::ALL.into_iter().find(|paper| paper.label() == name))
                .unwrap_or(defaults.paper),
            listening: defaults.listening,
        }
    }

    /// A failed write keeps the new values for this run.
    pub fn save(&self, prefs: &mut Prefs) {
        let _: Result<(), PrefsError> = prefs.set(THEME_KEY, &self.theme.label().to_lowercase());
        let _: Result<(), PrefsError> = prefs.set(LIGHT_THEME_KEY, &self.light_theme);
        let _: Result<(), PrefsError> = prefs.set(DARK_THEME_KEY, &self.dark_theme);
        let _: Result<(), PrefsError> = prefs.set(ZOOM_KEY, &self.zoom.percent());
        let _: Result<(), PrefsError> = prefs.set(STRING_KEYS_KEY, &self.string_keys);
        let _: Result<(), PrefsError> = prefs.set(SOUND_TYPING_KEY, &self.sound_typing);
        let _: Result<(), PrefsError> = prefs.set(LOOP_KEY, &self.looping);
        let _: Result<(), PrefsError> = prefs.set(METRONOME_KEY, &self.metronome);
        let _: Result<(), PrefsError> = prefs.set(COUNT_IN_KEY, &self.count_in);
        let _: Result<(), PrefsError> = prefs.set(VOLUME_KEY, &self.volume);
        let _: Result<(), PrefsError> = prefs.set(FOLLOW_KEY, &self.follow_playhead);
        let _: Result<(), PrefsError> = prefs.set(PAPER_KEY, self.paper.label());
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
            zoom: Zoom::nearest(150),
            string_keys: true,
            sound_typing: false,
            looping: true,
            metronome: true,
            count_in: true,
            volume: 35,
            follow_playhead: false,
            paper: Paper::Letter,
            listening: Listening::AsWritten,
        };
        settings.save(&mut prefs);
        assert_eq!(AppSettings::load(&prefs), settings);

        let heard_clean = AppSettings {
            listening: Listening::Clean,
            ..settings.clone()
        };
        heard_clean.save(&mut prefs);
        assert_eq!(AppSettings::load(&prefs), settings, "not remembered");

        prefs.set(THEME_KEY, "sepia").expect("memory prefs");
        assert_eq!(AppSettings::load(&prefs).theme, ThemeChoice::System);
    }
}
