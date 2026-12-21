use super::*;
use crate::{
    Address, Author, BarRef, Beat, BeatContent, BeatPosition, ClearRange, Command, CommandError,
    DeleteBars, DeleteBeat, DeleteNote, Document, Duration, FillWarning, Fraction, Fret,
    InsertBars, MAX_BARS, Note, NoteInput, NotePosition, NoteValue, Replaced, SetDuration, SetNote,
    SetTie, TimeSignature, Touched, Tuplets, WriteBeat, new_document_song, sample_song, tie_source,
};

fn at(track: u32, bar: u32, voice: u32, pos: Fraction) -> BeatPosition {
    BeatPosition {
        track,
        bar,
        voice,
        pos,
    }
}

fn note_at(beat: BeatPosition, string: u8) -> NotePosition {
    NotePosition { beat, string }
}

fn write_cmd(at: BeatPosition, denominator: i64, notes: &[(u8, u8)]) -> Command {
    Command::WriteBeat(WriteBeat {
        at,
        value: NoteValue::plain(denominator),
        notes: notes
            .iter()
            .map(|&(string, fret)| NoteInput {
                string,
                fret: Fret::Number(fret),
            })
            .collect(),
    })
}

fn error_of(command: Command) -> CommandError {
    let mut song = sample_song();
    execute(&mut song, &command).unwrap_err()
}

#[test]
fn write_beat_into_empty_song_reports_created_and_warnings() {
    let mut doc = Document::new(new_document_song());
    let command = write_cmd(at(1, 1, 1, Fraction::ZERO), 8, &[(5, 9)]);
    let outcome = doc.apply(Author::User, "Write fret 9", &command).unwrap();
    assert!(outcome.changed);
    assert_eq!(outcome.revision, 1);
    assert_eq!(outcome.created, vec![at(1, 1, 1, Fraction::ZERO)]);
    assert!(outcome.replaced.is_empty());
    assert_eq!(
        outcome.warnings,
        vec![FillWarning {
            track: 1,
            bar: 1,
            voice: 1,
            delta: Fraction::new(-7, 8),
        }]
    );
    let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
    assert_eq!(
        beats,
        &vec![Beat {
            duration: Duration::plain(8),
            content: BeatContent::Notes {
                first: Note::new(5, Fret::Number(9)),
                others: vec![],
            },
            marks: Default::default(),
        }]
    );

    let mut doc = Document::new(new_document_song());
    let command = write_cmd(at(1, 1, 1, Fraction::new(1, 2)), 4, &[(1, 0)]);
    let outcome = doc.apply(Author::User, "Write fret 0", &command).unwrap();
    assert_eq!(outcome.created, vec![at(1, 1, 1, Fraction::new(1, 2))]);
    let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
    assert_eq!(
        beats,
        &vec![
            Beat {
                duration: Duration::plain(2),
                content: BeatContent::Rest,
                marks: Default::default(),
            },
            Beat {
                duration: Duration::plain(4),
                content: BeatContent::Notes {
                    first: Note::new(1, Fret::Number(0)),
                    others: vec![],
                },
                marks: Default::default(),
            },
        ]
    );
}

#[test]
fn writing_inside_a_beat_replaces_overlaps_and_keeps_later_beats() {
    let mut doc = Document::new(sample_song());
    let before = doc.song().tracks[0].bars[0].voices[0].beats.clone();
    let command = write_cmd(at(1, 1, 1, Fraction::new(1, 8)), 4, &[(1, 0)]);
    let outcome = doc.apply(Author::User, "Write fret 0", &command).unwrap();
    let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
    assert_eq!(beats.len(), 7);
    assert_eq!(
        beats
            .iter()
            .map(|beat| beat.duration.length())
            .collect::<Vec<_>>(),
        vec![
            Fraction::new(1, 8),
            Fraction::new(1, 4),
            Fraction::new(1, 8),
            Fraction::new(1, 8),
            Fraction::new(1, 8),
            Fraction::new(1, 8),
            Fraction::new(1, 8),
        ]
    );
    let replaced: Vec<(Fraction, Beat)> = outcome
        .replaced
        .iter()
        .map(|replaced| match replaced {
            Replaced::Beat { at, beat } => (at.pos, beat.clone()),
            Replaced::Note { .. } => panic!("expected replaced beats"),
        })
        .collect();
    assert_eq!(replaced.len(), 2);
    assert_eq!(replaced[0], (Fraction::new(1, 8), before[1].clone()));
    assert_eq!(replaced[1], (Fraction::new(1, 4), before[2].clone()));
    assert_eq!(&beats[2..], &before[3..]);
    assert_eq!(
        beats[1].content,
        BeatContent::Notes {
            first: Note::new(1, Fret::Number(0)),
            others: vec![],
        }
    );
}

#[test]
fn writing_inside_a_beat_fills_a_sixteenth_gap_rest() {
    let mut doc = Document::new(sample_song());
    let sample = sample_song();
    let before = sample.tracks[0].bars[0].voices[0].beats.clone();
    let command = write_cmd(at(1, 1, 1, Fraction::new(3, 16)), 16, &[(1, 0)]);
    let outcome = doc.apply(Author::User, "Write fret 0", &command).unwrap();
    let voice = &doc.song().tracks[0].bars[0].voices[0];
    assert_eq!(voice.beats.len(), 9);
    assert_eq!(voice.length(), Fraction::new(1, 1));
    assert_eq!(voice.beats[0], before[0]);
    assert_eq!(
        voice.beats[1],
        Beat {
            duration: Duration::plain(16),
            content: BeatContent::Rest,
            marks: Default::default(),
        }
    );
    assert_eq!(
        voice.beats[2],
        Beat {
            duration: Duration::plain(16),
            content: BeatContent::Notes {
                first: Note::new(1, Fret::Number(0)),
                others: vec![],
            },
            marks: Default::default(),
        }
    );
    assert_eq!(&voice.beats[3..], &before[2..]);
    let replaced: Vec<(Fraction, Beat)> = outcome
        .replaced
        .iter()
        .map(|replaced| match replaced {
            Replaced::Beat { at, beat } => (at.pos, beat.clone()),
            Replaced::Note { .. } => panic!("expected replaced beats"),
        })
        .collect();
    assert_eq!(replaced, vec![(Fraction::new(1, 8), before[1].clone())]);
}

#[test]
fn set_duration_shortening_leaves_a_gap_rest_and_drops_target_replacement() {
    let mut doc = Document::new(sample_song());
    let sample = sample_song();
    let before = sample.tracks[0].bars[1].voices[0].beats.clone();
    let command = Command::SetDuration(SetDuration {
        at: at(1, 2, 1, Fraction::ZERO),
        value: NoteValue::plain(4),
    });
    let outcome = doc.apply(Author::User, "Set duration", &command).unwrap();
    let voice = &doc.song().tracks[0].bars[1].voices[0];
    assert_eq!(
        voice
            .beats
            .iter()
            .map(|beat| beat.duration)
            .collect::<Vec<_>>(),
        vec![
            Duration::plain(4),
            Duration::plain(4),
            Duration::plain(8),
            Duration::plain(8),
            Duration::plain(4),
        ]
    );
    assert_eq!(voice.beats[0].content, before[0].content);
    assert_eq!(voice.beats[1].content, BeatContent::Rest);
    assert_eq!(&voice.beats[2..], &before[1..]);
    assert_eq!(voice.length(), Fraction::new(1, 1));
    assert_eq!(outcome.created, vec![at(1, 2, 1, Fraction::ZERO)]);
    assert!(outcome.replaced.is_empty());
}

#[test]
fn set_duration_across_a_barline_ties_the_remainder() {
    let mut doc = Document::new(sample_song());
    let sample = sample_song();
    let command = Command::SetDuration(SetDuration {
        at: at(1, 6, 1, Fraction::new(3, 4)),
        value: NoteValue::plain(2),
    });
    let outcome = doc.apply(Author::User, "Set duration", &command).unwrap();
    assert_eq!(
        outcome.created,
        vec![
            at(1, 6, 1, Fraction::new(3, 4)),
            at(1, 7, 1, Fraction::ZERO),
        ]
    );
    assert_eq!(
        outcome.touched,
        Touched::Bars(vec![BarRef { track: 0, bar: 6 }])
    );
    assert_eq!(doc.song().tracks[0].bars[5], sample.tracks[0].bars[5]);
    let bar7 = &doc.song().tracks[0].bars[6].voices[0];
    assert_eq!(bar7.beats.len(), 7);
    assert_eq!(
        bar7.beats[0],
        Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: Note {
                    string: 2,
                    fret: Fret::Number(8),
                    tied: true,
                    marks: Default::default(),
                },
                others: vec![],
            },
            marks: Default::default(),
        }
    );
    assert_eq!(
        &bar7.beats[1..],
        &sample.tracks[0].bars[6].voices[0].beats[2..]
    );
    let replaced: Vec<(BeatPosition, Beat)> = outcome
        .replaced
        .iter()
        .map(|replaced| match replaced {
            Replaced::Beat { at, beat } => (*at, beat.clone()),
            Replaced::Note { .. } => panic!("expected replaced beats"),
        })
        .collect();
    assert_eq!(
        replaced,
        vec![
            (
                at(1, 7, 1, Fraction::ZERO),
                sample.tracks[0].bars[6].voices[0].beats[0].clone()
            ),
            (
                at(1, 7, 1, Fraction::new(1, 8)),
                sample.tracks[0].bars[6].voices[0].beats[1].clone()
            ),
        ]
    );
}

#[test]
fn write_beat_errors_leave_the_document_unchanged() {
    let sample = sample_song();
    let mut doc = Document::new(sample.clone());
    let command = write_cmd(at(1, 8, 1, Fraction::new(1, 2)), 1, &[(1, 0)]);
    let error = doc.apply(Author::User, "Write", &command).unwrap_err();
    assert_eq!(error, CommandError::NoNextBar { bar: 8 });
    assert_eq!(doc.revision(), 0);
    assert_eq!(doc.song(), &sample);
    assert!(doc.history().is_empty());

    assert_eq!(
        error_of(write_cmd(at(1, 1, 1, Fraction::new(1, 1)), 4, &[(1, 0)])),
        CommandError::PosOutsideBar {
            bar: 1,
            pos: Fraction::new(1, 1),
            length: Fraction::new(1, 1),
        }
    );
    assert_eq!(
        error_of(write_cmd(at(1, 9, 1, Fraction::ZERO), 4, &[(1, 0)])),
        CommandError::NoBar { bar: 9, bars: 8 }
    );
    assert_eq!(
        error_of(write_cmd(at(1, 1, 1, Fraction::new(5, 4)), 4, &[(7, 0)])),
        CommandError::PosOutsideBar {
            bar: 1,
            pos: Fraction::new(5, 4),
            length: Fraction::new(1, 1),
        }
    );
    assert_eq!(
        error_of(Command::WriteBeat(WriteBeat {
            at: at(1, 1, 1, Fraction::new(5, 4)),
            value: NoteValue {
                length: Fraction::new(3, 8),
                dots: 0,
                tuplet: Tuplets::NONE,
            },
            notes: vec![NoteInput {
                string: 1,
                fret: Fret::Number(0)
            }],
        })),
        CommandError::PosOutsideBar {
            bar: 1,
            pos: Fraction::new(5, 4),
            length: Fraction::new(1, 1),
        }
    );
    assert_eq!(
        error_of(write_cmd(at(1, 1, 1, Fraction::ZERO), 4, &[(1, 0), (1, 3)])),
        CommandError::DuplicateString { string: 1 }
    );
    assert_eq!(
        error_of(write_cmd(at(1, 1, 1, Fraction::ZERO), 4, &[(7, 0)])),
        CommandError::InvalidString { string: 7 }
    );
    assert_eq!(
        error_of(write_cmd(at(1, 1, 1, Fraction::ZERO), 4, &[(1, 25)])),
        CommandError::InvalidFret { fret: 25 }
    );
    assert_eq!(
        error_of(Command::WriteBeat(WriteBeat {
            at: at(1, 1, 1, Fraction::ZERO),
            value: NoteValue {
                length: Fraction::new(3, 8),
                dots: 0,
                tuplet: Tuplets::NONE,
            },
            notes: vec![NoteInput {
                string: 1,
                fret: Fret::Number(0)
            }],
        })),
        CommandError::InvalidLength {
            length: Fraction::new(3, 8)
        }
    );
    assert_eq!(
        error_of(Command::WriteBeat(WriteBeat {
            at: at(1, 1, 1, Fraction::ZERO),
            value: NoteValue {
                length: Fraction::new(1, 4),
                dots: 4,
                tuplet: Tuplets::NONE,
            },
            notes: vec![NoteInput {
                string: 1,
                fret: Fret::Number(0)
            }],
        })),
        CommandError::InvalidDots { dots: 4 }
    );
    assert_eq!(
        error_of(Command::WriteBeat(WriteBeat {
            at: at(1, 1, 1, Fraction::ZERO),
            value: NoteValue {
                length: Fraction::new(1, 1),
                dots: 0,
                tuplet: crate::Tuplet::new(1, 32).unwrap().into(),
            },
            notes: vec![NoteInput {
                string: 1,
                fret: Fret::Number(0)
            }],
        })),
        CommandError::NoNextBar { bar: 8 }
    );
}

#[test]
fn no_beat_at_display_and_code_match_mcp() {
    let mut song = sample_song();
    let error = execute(
        &mut song,
        &Command::DeleteBeat(DeleteBeat {
            at: at(1, 2, 1, Fraction::new(3, 8)),
        }),
    )
    .unwrap_err();
    assert_eq!(error.code(), "no_beat_at");
    assert_eq!(
        error.to_string(),
        "No beat at bar 2 pos 3/8 voice 1. Beats there: 0, 1/2, 5/8, 3/4."
    );
}

#[test]
fn set_note_delete_note_and_delete_rest_beat() {
    let mut doc = Document::new(new_document_song());
    doc.apply(
        Author::User,
        "Rest",
        &Command::WriteBeat(WriteBeat {
            at: at(1, 1, 1, Fraction::ZERO),
            value: NoteValue::plain(4),
            notes: vec![],
        }),
    )
    .unwrap();
    let note_pos = note_at(at(1, 1, 1, Fraction::ZERO), 2);
    let outcome = doc
        .apply(
            Author::User,
            "Set note",
            &Command::SetNote(SetNote {
                at: note_pos,
                fret: Fret::Number(3),
            }),
        )
        .unwrap();
    assert!(outcome.changed);
    assert!(outcome.replaced.is_empty());
    assert_eq!(
        doc.song().tracks[0].bars[0].voices[0].beats[0].content,
        BeatContent::Notes {
            first: Note::new(2, Fret::Number(3)),
            others: vec![],
        }
    );
    let outcome = doc
        .apply(
            Author::User,
            "Set note",
            &Command::SetNote(SetNote {
                at: note_pos,
                fret: Fret::Number(5),
            }),
        )
        .unwrap();
    assert_eq!(
        outcome.replaced,
        vec![Replaced::Note {
            at: note_pos,
            note: Note::new(2, Fret::Number(3)),
        }]
    );
    assert_eq!(
        doc.song().tracks[0].bars[0].voices[0].beats[0].content,
        BeatContent::Notes {
            first: Note::new(2, Fret::Number(5)),
            others: vec![],
        }
    );
    let outcome = doc
        .apply(
            Author::User,
            "Delete note",
            &Command::DeleteNote(DeleteNote { at: note_pos }),
        )
        .unwrap();
    assert!(outcome.changed);
    let beat = &doc.song().tracks[0].bars[0].voices[0].beats[0];
    assert_eq!(beat.duration, Duration::plain(4));
    assert_eq!(beat.content, BeatContent::Rest);

    let revision = doc.revision();
    let history = doc.history().len();
    let outcome = doc
        .apply(
            Author::User,
            "Delete beat",
            &Command::DeleteBeat(DeleteBeat {
                at: at(1, 1, 1, Fraction::ZERO),
            }),
        )
        .unwrap();
    assert!(!outcome.changed);
    assert_eq!(outcome.revision, revision);
    assert_eq!(outcome.touched, Touched::Bars(vec![]));
    assert_eq!(doc.revision(), revision);
    assert_eq!(doc.history().len(), history);
}

#[test]
fn ties_need_the_same_fret_before_and_cross_barlines() {
    let mut doc = Document::new(new_document_song());
    for pos in [Fraction::ZERO, Fraction::new(1, 4)] {
        doc.apply(
            Author::User,
            "Write fret 9",
            &write_cmd(at(1, 1, 1, pos), 4, &[(3, 9)]),
        )
        .unwrap();
    }
    let tie_pos = note_at(at(1, 1, 1, Fraction::new(1, 4)), 3);
    let outcome = doc
        .apply(
            Author::User,
            "Tie",
            &Command::SetTie(SetTie {
                at: tie_pos,
                tied: true,
            }),
        )
        .unwrap();
    assert!(outcome.changed);
    let beats = &doc.song().tracks[0].bars[0].voices[0].beats;
    assert!(!beats[0].content.notes().next().unwrap().tied);
    assert!(beats[1].content.notes().next().unwrap().tied);
    let outcome = doc
        .apply(
            Author::User,
            "Untie",
            &Command::SetTie(SetTie {
                at: tie_pos,
                tied: false,
            }),
        )
        .unwrap();
    assert!(outcome.changed);
    assert!(
        !doc.song().tracks[0].bars[0].voices[0].beats[1]
            .content
            .notes()
            .next()
            .unwrap()
            .tied
    );

    let mut doc = Document::new(sample_song());
    let error = doc
        .apply(
            Author::User,
            "Tie",
            &Command::SetTie(SetTie {
                at: note_at(at(1, 1, 1, Fraction::new(1, 4)), 4),
                tied: true,
            }),
        )
        .unwrap_err();
    assert_eq!(
        error,
        CommandError::NoTieSource {
            bar: 1,
            pos: Fraction::new(1, 4),
            voice: 1,
            string: 4,
            fret: "10".into(),
        }
    );

    let mut doc = Document::new(sample_song());
    doc.apply(
        Author::User,
        "Set duration",
        &Command::SetDuration(SetDuration {
            at: at(1, 6, 1, Fraction::new(3, 4)),
            value: NoteValue::plain(2),
        }),
    )
    .unwrap();
    assert_eq!(
        tie_source(
            &doc.song().tracks[0].bars,
            Address {
                track: 0,
                bar: 6,
                voice: 0,
                beat: 0,
                string: Some(2),
            },
        ),
        Some(Address {
            track: 0,
            bar: 5,
            voice: 0,
            beat: 2,
            string: Some(2),
        })
    );
    let barline_tie = note_at(at(1, 7, 1, Fraction::ZERO), 2);
    let outcome = doc
        .apply(
            Author::User,
            "Untie",
            &Command::SetTie(SetTie {
                at: barline_tie,
                tied: false,
            }),
        )
        .unwrap();
    assert!(outcome.changed);
    let outcome = doc
        .apply(
            Author::User,
            "Tie",
            &Command::SetTie(SetTie {
                at: barline_tie,
                tied: true,
            }),
        )
        .unwrap();
    assert!(outcome.changed);
    assert!(
        doc.song().tracks[0].bars[6].voices[0].beats[0]
            .content
            .notes()
            .next()
            .unwrap()
            .tied
    );
}

#[test]
fn insert_delete_and_clear_bars_touch_all_or_listed_bars() {
    let sample = sample_song();
    let mut doc = Document::new(sample.clone());
    let outcome = doc
        .apply(
            Author::User,
            "Insert bars",
            &Command::InsertBars(InsertBars { bar: 3, count: 2 }),
        )
        .unwrap();
    assert_eq!(outcome.touched, Touched::AllBars);
    assert_eq!(outcome.revision, 1);
    let track = &doc.song().tracks[0];
    assert_eq!(track.bars.len(), 10);
    for index in [2, 3] {
        assert_eq!(doc.song().bars[index].meter, TimeSignature::COMMON);
        assert_eq!(track.bars[index].voices.len(), 1);
        assert!(track.bars[index].voices[0].beats.is_empty());
    }
    assert_eq!(track.bars[4], sample.tracks[0].bars[2]);
    assert_eq!(&track.bars[5..], &sample.tracks[0].bars[3..]);

    let mut doc = Document::new(sample.clone());
    doc.apply(
        Author::User,
        "Append bars",
        &Command::InsertBars(InsertBars { bar: 9, count: 2 }),
    )
    .unwrap();
    assert_eq!(doc.song().tracks[0].bars.len(), 10);
    assert_eq!(doc.song().tracks[0].bars[..8], sample.tracks[0].bars[..]);
    for index in [8, 9] {
        assert_eq!(
            doc.song().tracks[0].bars[index],
            crate::Bar {
                voices: vec![Voice { beats: vec![] }],
            }
        );
    }

    let mut doc = Document::new(sample.clone());
    let error = doc
        .apply(
            Author::User,
            "Insert bars",
            &Command::InsertBars(InsertBars { bar: 10, count: 1 }),
        )
        .unwrap_err();
    assert_eq!(
        error,
        CommandError::InvalidBarRange {
            first: 10,
            last: 10,
            bars: 8,
        }
    );
    let error = doc
        .apply(
            Author::User,
            "Delete bars",
            &Command::DeleteBars(DeleteBars { bar: 1, count: 8 }),
        )
        .unwrap_err();
    assert_eq!(error, CommandError::CannotDeleteAllBars);
    assert_eq!(doc.revision(), 0);
    assert_eq!(doc.song(), &sample);

    let outcome = doc
        .apply(
            Author::User,
            "Clear range",
            &Command::ClearRange(ClearRange {
                track: 1,
                voice: 1,
                first_bar: 2,
                last_bar: 3,
            }),
        )
        .unwrap();
    assert_eq!(
        outcome.touched,
        Touched::Bars(vec![
            BarRef { track: 0, bar: 1 },
            BarRef { track: 0, bar: 2 },
        ])
    );
    assert!(doc.song().tracks[0].bars[1].voices[0].beats.is_empty());
    assert!(doc.song().tracks[0].bars[2].voices[0].beats.is_empty());
    assert_eq!(doc.song().tracks[0].bars[0], sample.tracks[0].bars[0]);
    assert_eq!(doc.song().tracks[0].bars[3], sample.tracks[0].bars[3]);
}

#[test]
fn insert_bars_rejects_ranges_past_the_bar_limit() {
    let sample = sample_song();
    let mut doc = Document::new(sample.clone());
    let error = doc
        .apply(
            Author::User,
            "Insert bars",
            &Command::InsertBars(InsertBars {
                bar: 1,
                count: u32::MAX,
            }),
        )
        .unwrap_err();
    assert_eq!(
        error,
        CommandError::InvalidBarRange {
            first: 1,
            last: u32::MAX - 1,
            bars: 8,
        }
    );
    assert_eq!(doc.song(), &sample);
    assert_eq!(doc.revision(), 0);

    let mut doc = Document::new(sample.clone());
    let error = doc
        .apply(
            Author::User,
            "Insert bars",
            &Command::InsertBars(InsertBars {
                bar: 1,
                count: MAX_BARS,
            }),
        )
        .unwrap_err();
    assert_eq!(
        error,
        CommandError::InvalidBarRange {
            first: 1,
            last: MAX_BARS,
            bars: 8,
        }
    );
    assert_eq!(doc.song(), &sample);
    assert_eq!(doc.revision(), 0);

    let mut doc = Document::new(sample.clone());
    let error = doc
        .apply(
            Author::User,
            "Insert bars",
            &Command::InsertBars(InsertBars {
                bar: 9,
                count: MAX_BARS - 7,
            }),
        )
        .unwrap_err();
    assert_eq!(
        error,
        CommandError::InvalidBarRange {
            first: 9,
            last: MAX_BARS + 1,
            bars: 8,
        }
    );
    assert_eq!(doc.song(), &sample);

    let mut doc = Document::new(sample);
    doc.apply(
        Author::User,
        "Insert bars",
        &Command::InsertBars(InsertBars {
            bar: 9,
            count: MAX_BARS - 8,
        }),
    )
    .unwrap();
    assert_eq!(doc.song().tracks[0].bars.len(), MAX_BARS as usize);
}

#[test]
fn a_pos_off_the_time_grid_is_rejected_before_any_arithmetic() {
    let pos = Fraction::new(1, i64::MAX);
    let write = write_cmd(at(1, 1, 1, pos), 4, &[(1, 0)]);
    assert_eq!(error_of(write).code(), "invalid_pos");
    let set = Command::SetDuration(SetDuration {
        at: at(1, 1, 1, pos),
        value: NoteValue::plain(4),
    });
    assert_eq!(error_of(set).code(), "invalid_pos");
}

#[test]
fn unrelated_tuplets_add_up_in_one_bar() {
    let mut song = new_document_song();
    let mut pos = Fraction::ZERO;
    for n in [31, 29, 23, 19, 17, 13] {
        let value = NoteValue {
            length: Fraction::new(1, 128),
            dots: 3,
            tuplet: crate::Tuplet::new(n, 1).unwrap().into(),
        };
        let command = Command::WriteBeat(WriteBeat {
            at: at(1, 1, 1, pos),
            value,
            notes: Vec::new(),
        });
        execute(&mut song, &command).unwrap();
        pos = pos + value.duration().unwrap().length();
    }
    assert_eq!(song.tracks[0].bars[0].voices[0].length(), pos);
}

/// Four quarter notes in a bar that then became 2/4.
fn long_bar() -> Song {
    let mut song = new_document_song();
    for beat in 0..4 {
        let command = write_cmd(at(1, 1, 1, Fraction::new(beat, 4)), 4, &[(1, 5)]);
        execute(&mut song, &command).unwrap();
    }
    let sig = crate::TimeSignature {
        numerator: 2,
        denominator: 4,
    };
    let command = Command::SetTimeSignature(crate::SetTimeSignature { bar: 1, sig });
    execute(&mut song, &command).unwrap();
    song
}

#[test]
fn a_beat_past_the_bar_end_changes_length_in_place() {
    let mut song = long_bar();
    let command = Command::SetDuration(crate::SetDuration {
        at: at(1, 1, 1, Fraction::new(1, 2)),
        value: NoteValue::plain(8),
    });
    execute(&mut song, &command).unwrap();
    let lengths: Vec<Fraction> = song.tracks[0].bars[0].voices[0]
        .beats
        .iter()
        .map(|beat| beat.duration.length())
        .collect();
    let (quarter, eighth) = (Fraction::new(1, 4), Fraction::new(1, 8));
    assert_eq!(lengths, [quarter, quarter, eighth, eighth, quarter]);
    assert_eq!(
        song.tracks[0].bars[1],
        new_document_song().tracks[0].bars[1]
    );

    let delete = Command::DeleteTime(crate::DeleteTime {
        at: at(1, 1, 1, Fraction::new(3, 4)),
        length: quarter,
    });
    execute(&mut song, &delete).unwrap();
    assert_eq!(
        song.tracks[0].bars[0].voices[0].length(),
        Fraction::new(3, 4)
    );
}

#[test]
fn marks_that_lead_on_go_to_the_last_tied_piece() {
    let mut song = new_document_song();
    let first = at(1, 1, 1, Fraction::new(3, 4));
    execute(&mut song, &write_cmd(first, 4, &[(1, 5)])).unwrap();
    let marks = crate::NoteMarks {
        legato: true,
        slide_in: Some(crate::SlideIn::Below),
        accent: Some(crate::Accent::Normal),
        ..Default::default()
    };
    let BeatContent::Notes { first: note, .. } = &mut song.tracks[0].bars[0].voices[0]
        .beats
        .last_mut()
        .unwrap()
        .content
    else {
        panic!("a note");
    };
    note.marks = marks;
    let command = Command::SetDuration(crate::SetDuration {
        at: first,
        value: NoteValue::plain(2),
    });
    execute(&mut song, &command).unwrap();
    let marks_of = |bar: usize, beat: usize| {
        song.tracks[0].bars[bar].voices[0].beats[beat]
            .content
            .notes()
            .next()
            .unwrap()
            .marks
    };
    let head = song.tracks[0].bars[0].voices[0].beats.len() - 1;
    let start = crate::NoteMarks {
        legato: false,
        ..marks
    };
    let end = crate::NoteMarks {
        legato: true,
        ..Default::default()
    };
    assert_eq!((marks_of(0, head), marks_of(1, 0)), (start, end));
}
