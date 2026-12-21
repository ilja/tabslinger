//! Named score states for `--scene`.

use tabslinger_core::{Cursor, Fraction, long_sample_song, sample_song};

use crate::AppState;
use crate::app_settings::ThemeChoice;

/// A named scene: a changed score installed on the app state.
pub type Scene = (&'static str, fn(&mut AppState));

/// The sample, a 300-bar score for scrolling and the frame probe, the sample with the
/// editing cursor on bar 6, the sample in the dark theme and the open settings dialog.
pub const SCENES: &[Scene] = &[
    ("sample", |s| *s = AppState::with_song(sample_song())),
    ("long", |s| {
        *s = AppState::with_song(long_sample_song(300));
    }),
    ("editing", |s| {
        *s = AppState::with_song(sample_song());
        s.open.session_mut().set_cursor(Cursor {
            track: 0,
            bar: 5,
            voice: 0,
            pos: Fraction::new(1, 4),
            string: 2,
        });
        s.score.set_cursor(Some(s.open.session().cursor_address()));
    }),
    ("dark", dark_sample),
    ("settings", |s| {
        dark_sample(s);
        s.settings_dialog.open = true;
    }),
];

/// Headless renders report a light system, so the scene chooses dark.
fn dark_sample(state: &mut AppState) {
    *state = AppState::with_song(sample_song());
    state.change_settings(|settings| settings.theme = ThemeChoice::Dark);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::Address;

    #[test]
    fn scenes_are_named_as_documented() {
        let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["sample", "long", "editing", "dark", "settings"]);
    }

    #[test]
    fn editing_places_the_cursor_on_the_bar_six_half_note() {
        let mut state = AppState::with_song(sample_song());
        let editing = SCENES
            .iter()
            .find(|(name, _)| *name == "editing")
            .expect("editing scene")
            .1;
        editing(&mut state);
        assert_eq!(
            state.open.session().cursor_address(),
            Address {
                track: 0,
                bar: 5,
                voice: 0,
                beat: 1,
                string: Some(2),
            }
        );
        assert_eq!(state.score.cursor_row_key().as_deref(), Some("system-4"));
    }
}
