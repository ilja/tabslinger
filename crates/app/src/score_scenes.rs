//! Named score states for `--scene`.

use tabslinger_core::{
    Author, BarreFret, Beat, BeatContent, BeatPosition, Command, Cursor, Duration, Dynamic,
    EditorKey, Endings, Fraction, Fret, InsertBars, LensKey, LensKind, Mark, MarkText, Note,
    NoteInput, NotePosition, NoteValue, Ottava, Pending, PlayCount, RangeEnd, SetEnding, SetMark,
    SetNote, SetRepeat, SetSign, SetSwing, SetTechnique, SetVoicesEnabled, Sign, Strum, Swing,
    Technique, TrackSound, Voice, WriteBeat, long_sample_song, sample_song, technique_song,
    tuning_preset,
};
use tabslinger_ui::{ScoreGesture, SystemHit};

use crate::AppState;
use crate::app_settings::{Listening, ThemeChoice};
use crate::lens::{CurveLens, Lens};
use crate::shell::Popup;

mod gestures;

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
    ("playing", |s| {
        *s = AppState::with_song(sample_song());
        s.change_settings(|settings| settings.theme = ThemeChoice::Light);
        playing(s);
    }),
    ("playing-dark", |s| {
        dark_sample(s);
        playing(s);
    }),
    ("export", |s| {
        dark_sample(s);
        s.show_export();
    }),
    ("export-pdf", |s| {
        dark_sample(s);
        s.show_pdf_export();
    }),
    ("settings", |s| {
        dark_sample(s);
        s.settings_dialog.open = true;
    }),
    ("connect-agent", |s| {
        dark_sample(s);
        s.show_connect_agent();
    }),
    ("selection", |s| {
        *s = AppState::with_song(sample_song());
        let hit = |bar, beat| SystemHit {
            bar,
            voice: 0,
            beat,
            string: None,
        };
        s.point(ScoreGesture::Drag {
            anchor: hit(0, 2),
            focus: hit(1, 1),
        });
    }),
    ("unsaved", unsaved_sample),
    ("voices", voices_sample),
    ("track-two", track_two_sample),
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
    ("blank", |s| *s = AppState::blank()),
    ("light", |s| {
        *s = AppState::with_song(sample_song());
        s.change_settings(|settings| settings.theme = ThemeChoice::Light);
    }),
    ("long-title", long_title_sample),
    ("tracks-many", |s| {
        *s = many_tracks_sample();
        s.popup = Some(Popup::Tracks { renaming: None });
    }),
    ("playability-many", many_warnings_sample),
    ("about", |s| {
        dark_sample(s);
        s.popup = Some(Popup::About);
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
    ("lens-rake", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Rake);
    }),
    ("rake-lens-light", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Rake);
        s.change_settings(|settings| settings.theme = ThemeChoice::Light);
    }),
    ("rakes", |s| rakes_sample(s, ThemeChoice::Dark)),
    ("rakes-light", |s| rakes_sample(s, ThemeChoice::Light)),
    ("beat-signs", |s| beat_signs_sample(s, ThemeChoice::Dark)),
    ("beat-signs-light", |s| {
        beat_signs_sample(s, ThemeChoice::Light)
    }),
    ("gestures", |s| gestures::sample(s, ThemeChoice::Dark)),
    ("gestures-light", |s| {
        gestures::sample(s, ThemeChoice::Light)
    }),
    ("lens-arpeggio", |s| {
        gestures::lens(s, ThemeChoice::Dark, 0, 6, LensKind::Arpeggio)
    }),
    ("arpeggio-lens-light", |s| {
        gestures::lens(s, ThemeChoice::Light, 0, 6, LensKind::Arpeggio)
    }),
    ("lens-scrape", |s| {
        gestures::lens(s, ThemeChoice::Dark, 1, 6, LensKind::Scrape)
    }),
    ("scrape-lens-light", |s| {
        gestures::lens(s, ThemeChoice::Light, 1, 6, LensKind::Scrape)
    }),
    ("lens-swell", |s| {
        gestures::lens(s, ThemeChoice::Dark, 2, 3, LensKind::Swell)
    }),
    ("swell-lens-light", |s| {
        gestures::lens(s, ThemeChoice::Light, 2, 3, LensKind::Swell)
    }),
    ("lens-wah", |s| {
        gestures::lens(s, ThemeChoice::Dark, 3, 3, LensKind::Wah)
    }),
    ("wah-lens-light", |s| {
        gestures::lens(s, ThemeChoice::Light, 3, 3, LensKind::Wah)
    }),
    ("lens-barre", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Barre);
    }),
    ("barre-lens-light", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Barre);
        s.change_settings(|settings| settings.theme = ThemeChoice::Light);
    }),
    ("lens-octave", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Octave);
    }),
    ("octave-lens-light", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Octave);
        s.change_settings(|settings| settings.theme = ThemeChoice::Light);
    }),
    ("lens-dynamic", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Dynamic);
    }),
    ("lens-sound", |s| {
        lens_sample(s, 5, Fraction::new(1, 4), 2, LensKind::Sound);
    }),
    ("sounds", |s| sounds_sample(s, ThemeChoice::Dark)),
    ("sounds-light", |s| sounds_sample(s, ThemeChoice::Light)),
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
        repeated_first_bar(s);
        s.show_bar_settings();
    }),
    ("signs", |s| signs_sample(s, ThemeChoice::Dark)),
    ("signs-light", |s| signs_sample(s, ThemeChoice::Light)),
    ("bar-settings-signs", |s| {
        signs_sample(s, ThemeChoice::Dark);
        s.show_bar_settings();
    }),
    ("bar-settings-signs-light", |s| {
        signs_sample(s, ThemeChoice::Light);
        s.show_bar_settings();
    }),
];

/// Every sign, both swings and their end, over the sample song made longer.
fn signs_sample(state: &mut AppState, theme: ThemeChoice) {
    *state = AppState::with_song(long_sample_song(16));
    state.change_settings(|settings| settings.theme = theme);
    let sign = |bar, sign| Command::SetSign(SetSign { bar, sign });
    let swing = |bar, swing| Command::SetSwing(SetSwing { bar, swing });
    let commands = [
        swing(1, Swing::Eighths),
        swing(6, Swing::Sixteenths),
        swing(9, Swing::Straight),
        sign(1, Sign::Segno),
        sign(1, Sign::ToCoda),
        sign(3, Sign::Fine),
        sign(4, Sign::Dc),
        sign(5, Sign::DsAlCoda),
        sign(6, Sign::Coda),
        sign(8, Sign::DcAlFine),
        sign(10, Sign::Ds),
        sign(11, Sign::DsAlFine),
        sign(12, Sign::DcAlCoda),
    ];
    state
        .open
        .session_mut()
        .edit_document(|document| document.apply_all(Author::User, "Course", &commands))
        .expect("the sample takes signs");
    state.refresh_score();
}

/// Repeat signs and a first ending on the cursor's bar.
fn repeated_first_bar(state: &mut AppState) {
    let repeat = Command::SetRepeat(SetRepeat {
        bar: 1,
        start: Some(true),
        end: Some(Some(true)),
        count: PlayCount::new(3),
    });
    let ending = Command::SetEnding(SetEnding {
        bar: 1,
        last_bar: None,
        numbers: Endings::new([1, 2]).expect("ending numbers"),
    });
    state
        .open
        .session_mut()
        .edit_document(|document| document.apply_all(Author::User, "Repeat", &[repeat, ending]))
        .expect("the sample takes a repeat");
    state.refresh_score();
}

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

/// The dark sample with voices on: a half and a quarter note in voice 2 of bar 5, and the
/// cursor in voice 1 on its third beat.
fn voices_sample(state: &mut AppState) {
    dark_sample(state);
    let voices = Command::SetVoicesEnabled(SetVoicesEnabled { enabled: true });
    let second = |pos, value, fret| {
        Command::WriteBeat(WriteBeat {
            at: BeatPosition {
                track: 1,
                bar: 5,
                voice: 2,
                pos,
            },
            value: NoteValue::plain(value),
            notes: vec![NoteInput {
                string: 6,
                fret: Fret::Number(fret),
            }],
        })
    };
    let commands = [
        voices,
        second(Fraction::ZERO, 2, 7),
        second(Fraction::new(1, 2), 4, 10),
    ];
    state
        .open
        .session_mut()
        .edit_document(|document| document.apply_all(Author::User, "Voices", &commands))
        .expect("the sample takes a second voice");
    state.open.session_mut().set_cursor(Cursor {
        track: 0,
        bar: 4,
        voice: 0,
        pos: Fraction::new(1, 2),
        string: 4,
    });
    state.refresh_score();
}

/// The sample with names far longer than their places.
fn long_title_sample(state: &mut AppState) {
    let mut song = sample_song();
    song.title = "Night Signal and the Very Long Road Home Through the Mountains, Part Two".into();
    song.subtitle = "A study for lead guitar with an equally long explanation of itself, \
        written to see where the words go"
        .into();
    song.tracks[0].name = "Lead guitar with a name that does not stop anywhere soon".into();
    *state = AppState::with_song(song);
}

/// Twelve tracks, the cursor on the last.
fn many_tracks_sample() -> AppState {
    let mut song = sample_song();
    for number in 2..=12 {
        let mut track = song.tracks[0].clone();
        track.name = format!("Guitar {number}");
        song.tracks.push(track);
    }
    let mut state = AppState::with_song(song);
    let last = Cursor {
        track: 11,
        ..state.open.session().cursor()
    };
    state.open.session_mut().set_cursor(last);
    state.refresh_score();
    state
}

/// A chord no hand covers in every one of 200 bars, and the list of the notes open.
fn many_warnings_sample(state: &mut AppState) {
    *state = AppState::with_song(long_sample_song(200));
    let chords: Vec<Command> = (1..=200)
        .flat_map(|bar| {
            [(1, 1), (2, 12)].map(|(string, fret)| {
                Command::SetNote(SetNote {
                    at: NotePosition {
                        beat: BeatPosition {
                            track: 1,
                            bar,
                            voice: 1,
                            pos: Fraction::ZERO,
                        },
                        string,
                    },
                    fret: Fret::Number(fret),
                })
            })
        })
        .collect();
    state
        .open
        .session_mut()
        .edit_document(|document| document.apply_all(Author::User, "Stretch", &chords))
        .expect("every bar of the sample takes the chord");
    state.refresh_score();
    state.popup = Some(Popup::Warnings);
}

/// The dark sample's rhythm guitar in drop D, the second of two tracks, with its power
/// chords in two voices from bar 5.
fn track_two_sample(state: &mut AppState) {
    let mut song = sample_song();
    let mut rhythm = song.tracks[0].clone();
    rhythm.name = "Rhythm guitar".into();
    rhythm.instrument = "Overdrive".into();
    rhythm.tuning = tuning_preset("drop_d").expect("a preset");
    for (index, bar) in rhythm.bars.iter_mut().enumerate() {
        let fret = [0, 0, 3, 5][index % 4];
        let chord = |value, mute| {
            let note = |string| {
                let mut note = Note::new(string, Fret::Number(fret));
                note.marks.palm_mute = mute;
                note
            };
            Beat {
                duration: Duration::plain(value),
                content: BeatContent::Notes {
                    first: note(5),
                    others: vec![note(6)],
                },
                marks: Default::default(),
            }
        };
        let beats = (0..4)
            .flat_map(|_| [chord(8, true), chord(8, true)])
            .collect();
        bar.voices = vec![Voice { beats }];
    }
    song.tracks.push(rhythm);
    *state = AppState::with_song(song);
    state.change_settings(|settings| settings.theme = ThemeChoice::Dark);
    state.open.session_mut().set_cursor(Cursor {
        track: 1,
        bar: 2,
        voice: 0,
        pos: Fraction::new(1, 4),
        string: 5,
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

/// Changes of sound among chord names, dynamics and palm mutes, with the switch on distorted.
fn sounds_sample(state: &mut AppState, theme: ThemeChoice) {
    *state = AppState::with_song(sample_song());
    state.change_settings(|settings| {
        settings.theme = theme;
        settings.listening = Listening::Distorted;
    });
    let at = |bar, pos| BeatPosition {
        track: 1,
        bar,
        voice: 1,
        pos,
    };
    let mark = |bar, pos, mark| {
        Command::SetMark(SetMark {
            at: at(bar, pos),
            to: None,
            mark,
        })
    };
    let sound = |bar, pos, sound| mark(bar, pos, Mark::Sound { sound });
    let chord = |bar, pos| {
        let name = MarkText::new("Am7").expect("a name");
        mark(bar, pos, Mark::ChordName { name })
    };
    let loud = |bar, pos| mark(bar, pos, Mark::Dynamic { level: Dynamic::Ff });
    let muted = |bar, pos| {
        Command::SetTechnique(SetTechnique {
            at: at(bar, pos),
            string: None,
            to: Some(RangeEnd {
                bar,
                pos: Fraction::new(1, 2),
            }),
            technique: Technique::PalmMute,
        })
    };
    let start = Fraction::ZERO;
    let commands = [
        sound(1, start, TrackSound::Distorted),
        chord(1, start),
        loud(1, start),
        muted(1, start),
        sound(1, Fraction::new(1, 4), TrackSound::Clean),
        sound(2, start, TrackSound::Clean),
        sound(6, Fraction::new(1, 4), TrackSound::Distorted),
    ];
    for command in commands {
        // A beat the sample does not have is left out.
        let _ = state
            .open
            .session_mut()
            .edit_document(|document| document.apply(Author::User, "Marks", &command));
    }
    state.refresh_score();
}

/// The sample with a rake on every beat that has room for one, among its other marks.
fn rakes_sample(state: &mut AppState, theme: ThemeChoice) {
    *state = AppState::with_song(sample_song());
    state.change_settings(|settings| settings.theme = theme);
    let bars = u32::try_from(state.open.document().song().bars.len()).expect("few bars");
    let rake = |bar, direction| {
        Command::SetTechnique(SetTechnique {
            at: BeatPosition {
                track: 1,
                bar,
                voice: 1,
                pos: Fraction::ZERO,
            },
            string: None,
            to: None,
            technique: Technique::Rake {
                direction,
                strings: Default::default(),
            },
        })
    };
    for bar in 1..=bars {
        let direction = if bar % 2 == 0 { Strum::Up } else { Strum::Down };
        let beats =
            state.open.document().song().tracks[0].bars[bar as usize - 1].voices[0].starts();
        for pos in beats.into_iter().skip(1).step_by(2) {
            let mut command = rake(bar, direction);
            if let Command::SetTechnique(command) = &mut command {
                command.at.pos = pos;
            }
            // A beat with no string beside it is left as it is.
            let _ = state
                .open
                .session_mut()
                .edit_document(|document| document.apply(Author::User, "Rake", &command));
        }
    }
    state.refresh_score();
}

/// Six bars of eighth notes with pick strokes, barres, octave signs and rakes.
fn beat_signs_sample(state: &mut AppState, theme: ThemeChoice) {
    *state = AppState::with_song(tabslinger_core::new_document_song());
    state.change_settings(|settings| settings.theme = theme);
    for command in beat_sign_commands() {
        state
            .open
            .session_mut()
            .edit_document(|document| document.apply(Author::User, "Scene", &command))
            .expect("the scene's command");
    }
    state.refresh_score();
}

fn beat_sign_commands() -> Vec<Command> {
    let at = |bar, step| BeatPosition {
        track: 1,
        bar,
        voice: 1,
        pos: Fraction::new(step, 8),
    };
    let technique = |bar, step, technique| {
        Command::SetTechnique(SetTechnique {
            at: at(bar, step),
            string: None,
            to: None,
            technique,
        })
    };
    let mut commands = vec![Command::InsertBars(InsertBars { bar: 2, count: 2 })];
    for bar in 1..=6 {
        for step in 0..8 {
            let fret = [7, 9, 10, 9][step % 4] + if bar == 5 { 8 } else { 0 };
            commands.push(Command::WriteBeat(WriteBeat {
                at: at(bar, i64::try_from(step).expect("eight steps")),
                value: NoteValue::plain(8),
                notes: vec![NoteInput {
                    string: if step < 4 { 2 } else { 3 },
                    fret: Fret::Number(fret),
                }],
            }));
        }
    }
    for step in 0..8 {
        let direction = if step % 2 == 0 {
            Strum::Down
        } else {
            Strum::Up
        };
        commands.push(technique(1, step, Technique::PickStroke { direction }));
    }
    let barre = |half| Mark::Barre {
        fret: BarreFret::new(7).expect("a fret"),
        half,
    };
    let octave = |shift| Mark::Octave { shift };
    let signs = [
        ((2, 0), (2, 7), barre(false)),
        ((3, 0), (3, 3), barre(true)),
        ((3, 4), (3, 7), octave(Ottava::Up8)),
        ((4, 0), (4, 7), octave(Ottava::Down8)),
        ((5, 0), (5, 3), octave(Ottava::Up15)),
        ((5, 4), (5, 7), octave(Ottava::Down15)),
    ];
    commands.extend(signs.map(|((bar, from), (last, to), mark)| {
        Command::SetMark(SetMark {
            at: at(bar, from),
            to: Some(RangeEnd {
                bar: last,
                pos: Fraction::new(to, 8),
            }),
            mark,
        })
    }));
    commands.extend([1, 4, 6].map(|step| {
        let rake = Technique::Rake {
            direction: Strum::Down,
            strings: Default::default(),
        };
        technique(6, step, rake)
    }));
    commands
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

/// The song with loop and metronome on, in the middle of its second bar.
fn playing(state: &mut AppState) {
    state.settings.looping = true;
    state.settings.metronome = true;
    state.play_from_cursor();
    // A bar and a half at 96 BPM.
    state.play_ahead(3.6);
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
