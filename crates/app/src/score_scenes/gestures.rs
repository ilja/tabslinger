//! The scenes of the arpeggio, the pick scrape, the volume swell and the wah.

use tabslinger_core::{
    Author, BeatPosition, Command, Cursor, Fraction, Fret, InsertBars, LensKind, Mark, NoteInput,
    NoteValue, RangeEnd, SetMark, SetTechnique, Strum, Swell, Technique, Wah, WriteBeat,
};

use crate::AppState;
use crate::app_settings::ThemeChoice;

/// Four bars: arpeggios, pick scrapes, volume swells and wah signs.
pub(super) fn sample(state: &mut AppState, theme: ThemeChoice) {
    *state = AppState::with_song(tabslinger_core::new_document_song());
    state.change_settings(|settings| settings.theme = theme);
    for command in commands() {
        state
            .open
            .session_mut()
            .edit_document(|document| document.apply(Author::User, "Scene", &command))
            .expect("the scene's command");
    }
    state.refresh_score();
}

/// [`sample`] with a lens open on the first beat of bar `bar`.
pub(super) fn lens(
    state: &mut AppState,
    theme: ThemeChoice,
    bar: usize,
    string: u8,
    lens: LensKind,
) {
    sample(state, theme);
    state.open.session_mut().set_cursor(Cursor {
        track: 0,
        bar,
        voice: 0,
        pos: Fraction::ZERO,
        string,
    });
    state.refresh_score();
    state
        .open_lens(lens)
        .expect("the scene's note takes the lens");
}

fn commands() -> Vec<Command> {
    let at = |bar, quarter| BeatPosition {
        track: 1,
        bar,
        voice: 1,
        pos: Fraction::new(quarter, 4),
    };
    let write = |bar, quarter, value, notes: &[(u8, Fret)]| {
        Command::WriteBeat(WriteBeat {
            at: at(bar, quarter),
            value: NoteValue::plain(value),
            notes: notes
                .iter()
                .map(|&(string, fret)| NoteInput { string, fret })
                .collect(),
        })
    };
    let technique = |bar, quarter, string, technique| {
        Command::SetTechnique(SetTechnique {
            at: at(bar, quarter),
            string,
            to: None,
            technique,
        })
    };
    let mark = |bar, quarter, to: Option<i64>, mark| {
        Command::SetMark(SetMark {
            at: at(bar, quarter),
            to: to.map(|to| RangeEnd {
                bar,
                pos: Fraction::new(to, 4),
            }),
            mark,
        })
    };
    let fret = Fret::Number;
    let e_minor = [
        (1, fret(0)),
        (2, fret(0)),
        (3, fret(0)),
        (4, fret(2)),
        (5, fret(2)),
        (6, fret(0)),
    ];
    let c_major = [
        (1, fret(0)),
        (2, fret(1)),
        (3, fret(0)),
        (4, fret(2)),
        (5, fret(3)),
    ];
    let lead = [(3, fret(7)), (2, fret(8))];
    let mut commands = vec![
        Command::InsertBars(InsertBars { bar: 2, count: 2 }),
        write(1, 0, 2, &e_minor),
        write(1, 2, 2, &c_major),
        write(2, 0, 2, &[(6, Fret::Muted)]),
        write(2, 2, 4, &[(5, Fret::Muted)]),
        write(2, 3, 4, &[(6, fret(0)), (5, fret(2))]),
    ];
    let roll = |direction| Technique::Arpeggio {
        direction,
        speed: Default::default(),
    };
    let scrape = |direction| Technique::PickScrape { direction };
    commands.extend([
        technique(1, 0, None, roll(Strum::Down)),
        technique(1, 2, None, roll(Strum::Up)),
        technique(2, 0, Some(6), scrape(Strum::Down)),
        technique(2, 2, Some(5), scrape(Strum::Up)),
    ]);
    for quarter in 0..4 {
        commands.push(write(3, quarter, 4, &lead));
        for half in 0..2 {
            commands.push(Command::WriteBeat(WriteBeat {
                at: BeatPosition {
                    pos: Fraction::new(quarter * 2 + half, 8),
                    ..at(4, 0)
                },
                value: NoteValue::plain(8),
                notes: vec![NoteInput {
                    string: 3,
                    fret: fret([7, 9][usize::from(half == 1)]),
                }],
            }));
        }
    }
    commands.extend([
        mark(3, 0, None, Mark::Swell { shape: Swell::In }),
        mark(3, 1, None, Mark::Swell { shape: Swell::Out }),
        mark(3, 2, Some(3), Mark::Swell { shape: Swell::Both }),
    ]);
    for eighth in 0..8_i64 {
        let pedal = match eighth {
            6 => Wah::Off,
            7 => continue,
            even if even % 2 == 0 => Wah::Closed,
            _ => Wah::Open,
        };
        commands.push(Command::SetMark(SetMark {
            at: BeatPosition {
                pos: Fraction::new(eighth, 8),
                ..at(4, 0)
            },
            to: None,
            mark: Mark::Wah { pedal },
        }));
    }
    commands
}
