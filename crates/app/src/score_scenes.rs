//! Named score states for `--scene`.

use tabslinger_core::{
    Author, BeatPosition, Command, Cursor, EditorKey, Fraction, Fret, LensKey, LensKind, NoteInput,
    NotePosition, NoteValue, Pending, SetNote, SetVoicesEnabled, WriteBeat, long_sample_song,
    sample_song, tuning_preset, technique_song,
};
use tabslinger_ui::{ScoreGesture, SystemHit};

use crate::AppState;
use crate::app_settings::ThemeChoice;
use crate::lens::{CurveLens, Lens};
use crate::shell::Popup;

/// A named scene: a changed score installed on the app state.
pub type Scene = (&'static str, fn(&mut AppState));

/// Scores and window states to render without a window.
pub const SCENES: &[Scene] = &[
    ("sample", |s| *s = AppState::with_song(sample_song())),
    ("long", |s| {
        *s = AppState::with_song(long_sample_song(300));
    }),
    ("techniques", |s| {
        *s = AppState::with_song(technique_song());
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
    ("selection", |s| {
        *s = AppState::with_song(sample_song());
        let hit = |bar, beat| SystemHit {
            bar,
            beat,
            string: None,
        };
        s.point(ScoreGesture::Drag {
            anchor: hit(0, 2),
            focus: hit(1, 1),
        });
    }),
    ("unsaved", unsaved_sample),
    ("voices-frame", voices_sample),
    ("strip", |s| *s = sectioned_song(32)),
    ("strip-long", |s| *s = sectioned_song(300)),
    ("commands", |s| {
        dark_sample(s);
        s.toggle_commands();
    }),
    ("keys", |s| {
        dark_sample(s);
        s.popup = Some(Popup::Keys);
    }),
    ("playability", playability_sample),
    ("tracks", |s| {
        *s = tracks_sample();
        s.popup = Some(Popup::Tracks { renaming: None });
    }),
    ("lens-bend", |s| {
        // The bent half note of bar 6, with the end of its hold being dragged earlier.
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Bend);
        s.change_lens(|lens: &mut CurveLens| lens.grab_point(2));
        s.change_lens(|lens: &mut CurveLens| {
            lens.draft_mut().press(LensKey::Left);
        });
    }),
    ("lens-whammy", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Whammy);
    }),
    ("lens-harmonic", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Harmonic);
        type_in_lens(s, "2");
    }),
    ("lens-slide", |s| {
        // The eighth of bar 2 slides into the next note.
        lens_sample(s, 1, Fraction::new(1, 2), 3, LensKind::Slide);
    }),
    ("lens-grace", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Grace);
        type_in_lens(s, "8h");
        s.press_in_open_lens(LensKey::Right);
        type_in_lens(s, "9s");
    }),
    ("lens-tuplet", |s| {
        // Three eighths of the first bar become a triplet.
        lens_sample(s, 0, Fraction::ZERO, 5, LensKind::Tuplet);
    }),
    ("lens-leftfinger", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::LeftFinger);
        type_in_lens(s, "3");
    }),
    ("lens-rightfinger", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::RightFinger);
        type_in_lens(s, "m");
    }),
    ("lens-rasgueado", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Rasgueado);
        type_in_lens(s, "b");
    }),
    ("lens-dynamic", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Dynamic);
    }),
    ("lens-chordname", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::ChordName);
    }),
    ("lens-text", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Text);
    }),
    ("song-settings", |s| {
        dark_sample(s);
        s.show_song_settings();
    }),
    ("bar-settings", |s| {
        dark_sample(s);
        s.show_bar_settings();
    }),
];

/// A long dark song in four sections with the cursor in the second.
fn sectioned_song(bars: usize) -> AppState {
    let mut song = long_sample_song(bars);
    for master in &mut song.bars {
        master.section = None;
    }
    for (part, name) in ["Intro", "Verse", "Chorus", "Outro"]
        .into_iter()
        .enumerate()
    {
        let at = [0, 8, 24, 28][part] * bars / 32;
        song.bars[at].section = Some(name.into());
    }
    let mut state = AppState::with_song(song);
    state.change_settings(|settings| settings.theme = ThemeChoice::Dark);
    state.open.session_mut().set_cursor(Cursor {
        track: 0,
        bar: 5,
        voice: 0,
        pos: Fraction::new(1, 4),
        string: 2,
    });
    state.refresh_score();
    state
}

/// The dark sample with a rhythm guitar and a bass beside its lead.
fn tracks_sample() -> AppState {
    let mut song = sample_song();
    for (name, instrument, preset) in [
        ("Rhythm guitar", "Overdrive", "drop_d"),
        ("Baritone", "", "standard"),
    ] {
        let mut track = song.tracks[0].clone();
        track.name = name.into();
        track.instrument = instrument.into();
        track.tuning = tuning_preset(preset).expect("a preset");
        song.tracks.push(track);
    }
    let mut state = AppState::with_song(song);
    state.change_settings(|settings| settings.theme = ThemeChoice::Dark);
    state
}

/// The dark sample with voices on, a second voice in bar 5 and the cursor in bar 5.
fn voices_sample(state: &mut AppState) {
    dark_sample(state);
    let voices = Command::SetVoicesEnabled(SetVoicesEnabled { enabled: true });
    let second = Command::WriteBeat(WriteBeat {
        at: BeatPosition {
            track: 1,
            bar: 5,
            voice: 2,
            pos: Fraction::ZERO,
        },
        value: NoteValue::plain(2),
        notes: vec![NoteInput {
            string: 6,
            fret: Fret::Number(7),
        }],
    });
    state
        .open
        .session_mut()
        .edit_document(|document| document.apply_all(Author::User, "Voices", &[voices, second]))
        .expect("the sample takes a second voice");
    state.open.session_mut().set_cursor(Cursor {
        track: 0,
        bar: 4,
        voice: 0,
        pos: Fraction::new(1, 4),
        string: 4,
    });
    state.refresh_score();
}

/// The dark sample with a chord no hand covers, and the list of playability notes open.
fn playability_sample(state: &mut AppState) {
    dark_sample(state);
    let note = |string, fret| {
        Command::SetNote(SetNote {
            at: NotePosition {
                beat: BeatPosition {
                    track: 1,
                    bar: 1,
                    voice: 1,
                    pos: Fraction::ZERO,
                },
                string,
            },
            fret: Fret::Number(fret),
        })
    };
    state
        .open
        .session_mut()
        .edit_document(|document| {
            document.apply_all(Author::User, "Stretch", &[note(1, 1), note(2, 12)])
        })
        .expect("the sample takes the chord");
    state.refresh_score();
    state.popup = Some(Popup::Warnings);
}

/// The sample with one edit and a request for a new song.
fn unsaved_sample(state: &mut AppState) {
    *state = AppState::with_song(sample_song());
    let _ = state.press(EditorKey::Digit(3));
    state
        .files
        .guard
        .request(Pending::NewSong, state.open.is_dirty());
}

/// The dark sample with the cursor on a note and a lens open there.
fn lens_sample(state: &mut AppState, bar: usize, pos: Fraction, string: u8, lens: LensKind) {
    dark_sample(state);
    state.open.session_mut().set_cursor(Cursor {
        track: 0,
        bar,
        voice: 0,
        pos,
        string,
    });
    state.refresh_score();
    state
        .open_lens(lens)
        .expect("the scene's note takes the lens");
}

fn type_in_lens(state: &mut AppState, keys: &str) {
    for key in keys.chars() {
        state.press_in_open_lens(LensKey::Char(key));
    }
}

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
    fn every_lens_scene_opens_its_lens() {
        let lens_scenes = SCENES.iter().filter(|(name, _)| name.starts_with("lens-"));
        for (name, scene) in lens_scenes {
            let mut state = AppState::default();
            scene(&mut state);
            let kind = state.lens_kind().expect(name);
            let named = format!("lens-{kind:?}").to_lowercase();
            assert_eq!(*name, named);
        }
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
        assert_eq!(
            state.score.cursor_reveal_key().as_deref(),
            Some("system-4/score-cursor")
        );
    }
}
