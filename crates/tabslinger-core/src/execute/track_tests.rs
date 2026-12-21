use crate::{
    AddTrack, Author, BeatPosition, ClearRange, Command, CommandError, DeleteTime, DeleteTrack,
    Document, DuplicateTrack, Fraction, Fret, MAX_TEXT_CHARS, MAX_TRACKS, Mix, MoveTrack,
    NoteInput, NoteValue, SetVoicesEnabled, Touched, TrackSound, Tuning, Volume, WriteBeat,
    decode_song, encode_song, new_document_song, sample_song,
};

fn add(name: &str, at: Option<u32>) -> Command {
    Command::AddTrack(AddTrack {
        name: name.into(),
        instrument: String::new(),
        tuning: Tuning::STANDARD,
        capo: 0,
        at,
    })
}

fn write(track: u32, bar: u32, voice: u32) -> Command {
    Command::WriteBeat(WriteBeat {
        at: BeatPosition {
            track,
            bar,
            voice,
            pos: Fraction::ZERO,
        },
        value: NoteValue::plain(4),
        notes: vec![NoteInput {
            string: 1,
            fret: Fret::Number(3),
        }],
    })
}

fn voices(enabled: bool) -> Command {
    Command::SetVoicesEnabled(SetVoicesEnabled { enabled })
}

fn names(doc: &Document) -> Vec<String> {
    doc.song().tracks.iter().map(|t| t.name.clone()).collect()
}

fn run(doc: &mut Document, command: Command) {
    doc.apply(Author::User, "test", &command).unwrap();
}

#[test]
fn tracks_are_added_moved_and_deleted_with_the_songs_bars() {
    let mut doc = Document::new(sample_song());
    let outcome = doc
        .apply(Author::User, "add", &add("Bass", Some(1)))
        .unwrap();
    assert_eq!(outcome.tracks, vec![1]);
    assert_eq!(outcome.touched, Touched::AllBars);
    assert!(
        outcome.warnings.is_empty(),
        "a new empty track warns nothing"
    );
    assert_eq!(doc.song().tracks[0].bars.len(), doc.song().bars.len());

    let outcome = doc
        .apply(
            Author::User,
            "move",
            &Command::MoveTrack(MoveTrack { track: 1, to: 2 }),
        )
        .unwrap();
    assert_eq!(outcome.tracks, vec![2]);
    assert_eq!(names(&doc)[1], "Bass");
    assert!(outcome.warnings.is_empty());

    run(&mut doc, Command::DeleteTrack(DeleteTrack { track: 1 }));
    assert_eq!(names(&doc), ["Bass"]);
    let error = doc
        .apply(
            Author::User,
            "delete",
            &Command::DeleteTrack(DeleteTrack { track: 1 }),
        )
        .unwrap_err();
    assert_eq!(error.code(), "cannot_delete_last_track");
}

#[test]
fn a_song_takes_no_more_than_the_track_limit() {
    let mut doc = Document::new(new_document_song());
    for _ in 1..MAX_TRACKS {
        run(&mut doc, add("T", None));
    }
    let error = doc.apply(Author::User, "add", &add("T", None)).unwrap_err();
    assert_eq!(error, CommandError::TooManyTracks { max: MAX_TRACKS });
    let error = Document::new(new_document_song())
        .apply(Author::User, "add", &add("T", Some(3)))
        .unwrap_err();
    assert_eq!(error.code(), "no_track");
}

#[test]
fn swapping_tracks_with_equal_settings_conflicts_with_earlier_agent_edits() {
    let mut doc = Document::new(new_document_song());
    run(&mut doc, add("Guitar", None));
    doc.apply(Author::Agent, "edit", &write(1, 1, 1)).unwrap();
    let edit = doc.revision();
    run(&mut doc, Command::MoveTrack(MoveTrack { track: 1, to: 2 }));
    assert_eq!(doc.history().last().unwrap().touched, Touched::AllBars);
    assert_eq!(doc.agent_undo(Some(edit)).unwrap_err().code(), "conflict");
}

#[test]
fn agent_undo_of_a_move_moves_the_track_back() {
    let mut doc = Document::new(new_document_song());
    run(&mut doc, add("Bass", None));
    doc.apply(
        Author::Agent,
        "move",
        &Command::MoveTrack(MoveTrack { track: 2, to: 1 }),
    )
    .unwrap();
    let undone = doc.agent_undo(None).unwrap();
    assert_eq!(undone.outcome.touched, Touched::AllBars);
    assert_eq!(names(&doc), ["Guitar", "Bass"]);
}

#[test]
fn voices_two_to_four_need_the_song_flag() {
    let mut doc = Document::new(new_document_song());
    let error = doc.apply(Author::User, "w", &write(1, 1, 2)).unwrap_err();
    assert_eq!(error.code(), "voices_disabled");
    run(&mut doc, voices(true));
    let outcome = doc.apply(Author::User, "w", &write(1, 1, 2)).unwrap();
    let warned: Vec<u32> = outcome.warnings.iter().map(|w| w.voice).collect();
    assert_eq!(warned, vec![1, 2]);

    let error = doc.apply(Author::User, "off", &voices(false)).unwrap_err();
    assert_eq!(error, CommandError::VoicesInUse { track: 1, bar: 1 });
}

#[test]
fn an_emptied_voice_is_trimmed_and_voices_can_then_be_turned_off() {
    let mut doc = Document::new(new_document_song());
    run(&mut doc, voices(true));
    run(&mut doc, write(1, 1, 3));
    assert_eq!(doc.song().tracks[0].bars[0].voices.len(), 3);
    run(
        &mut doc,
        Command::ClearRange(ClearRange {
            track: 1,
            voice: 3,
            first_bar: 1,
            last_bar: 1,
        }),
    );
    assert_eq!(doc.song().tracks[0].bars[0].voices.len(), 1);

    run(&mut doc, write(1, 2, 2));
    run(
        &mut doc,
        Command::DeleteTime(DeleteTime {
            at: BeatPosition {
                track: 1,
                bar: 2,
                voice: 2,
                pos: Fraction::ZERO,
            },
            length: Fraction::new(1, 4),
        }),
    );
    assert_eq!(doc.song().tracks[0].bars[1].voices.len(), 1);
    run(&mut doc, voices(false));
    assert!(!doc.song().voices_enabled);
}

#[test]
fn a_file_with_notes_in_a_second_voice_loads_with_voices_on() {
    let mut doc = Document::new(new_document_song());
    run(&mut doc, voices(true));
    run(&mut doc, write(1, 1, 2));
    let text = encode_song(doc.song()).replace("\"voices_enabled\": true,", "");
    assert!(decode_song(&text).unwrap().voices_enabled);
}

#[test]
fn a_duplicated_track_follows_the_original_with_its_notes() {
    let mut doc = Document::new(sample_song());
    run(&mut doc, add("Last", None));
    let outcome = doc
        .apply(
            Author::User,
            "duplicate",
            &Command::DuplicateTrack(DuplicateTrack { track: 1 }),
        )
        .unwrap();
    assert_eq!(outcome.tracks, vec![2]);
    let [original, copy, last] = &doc.song().tracks[..] else {
        panic!("three tracks");
    };
    assert_eq!(copy.name, format!("{} copy", original.name));
    assert_eq!(copy.bars, original.bars);
    assert_eq!(copy.tuning, original.tuning);
    assert_eq!(last.name, "Last");

    doc.undo().unwrap();
    assert_eq!(doc.song().tracks.len(), 2);
}

#[test]
fn a_copy_of_a_track_with_the_longest_name_still_fits() {
    let mut doc = Document::new(sample_song());
    run(&mut doc, add(&"n".repeat(MAX_TEXT_CHARS), None));
    run(
        &mut doc,
        Command::DuplicateTrack(DuplicateTrack { track: 2 }),
    );
    let name = &doc.song().tracks[2].name;
    assert_eq!(name.chars().count(), MAX_TEXT_CHARS);
    assert!(name.ends_with(" copy"));
}

#[test]
fn set_track_changes_only_the_given_playback_settings_and_undo_restores_them() {
    let mut doc = Document::new(sample_song());
    let command: Command = serde_json::from_str(
        r#"{"tool":"set_track","sound":"distorted","double_take":true,"volume":55,"muted":true}"#,
    )
    .unwrap();
    doc.apply(Author::User, "mix", &command).unwrap();
    assert_eq!(
        doc.song().tracks[0].mix,
        Mix {
            sound: TrackSound::Distorted,
            double_take: true,
            volume: Volume::new(55).unwrap(),
            muted: true,
            solo: false,
        }
    );
    let solo: Command = serde_json::from_str(r#"{"tool":"set_track","solo":true}"#).unwrap();
    doc.apply(Author::User, "solo", &solo).unwrap();
    assert_eq!(doc.song().tracks[0].mix.sound, TrackSound::Distorted);
    assert!(doc.song().tracks[0].mix.solo);
    doc.undo().unwrap();
    doc.undo().unwrap();
    assert_eq!(doc.song().tracks[0].mix, Mix::default());
    assert!(serde_json::from_str::<Command>(r#"{"tool":"set_track","volume":101}"#).is_err());
}
