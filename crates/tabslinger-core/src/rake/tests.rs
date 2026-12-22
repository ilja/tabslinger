use crate::{
    Beat, BeatContent, BeatMarks, Duration, Fret, Note, Rake, RakeStrings, Rasgueado, Strum,
};

fn beat(strings: &[u8], direction: Strum, count: u8) -> Beat {
    let mut notes = strings
        .iter()
        .map(|&string| Note::new(string, Fret::Number(5)));
    let content = notes
        .next()
        .map_or(BeatContent::Rest, |first| BeatContent::Notes {
            first,
            others: notes.collect(),
        });
    Beat {
        duration: Duration::plain(4),
        content,
        marks: BeatMarks {
            rake: Some(Rake {
                direction,
                strings: RakeStrings::new(count).expect("a count"),
            }),
            ..BeatMarks::default()
        },
    }
}

#[test]
fn the_strings_directly_beside_the_note_are_crossed_toward_it() {
    assert_eq!(beat(&[2], Strum::Down, 3).raked_strings(), [5, 4, 3]);
    assert_eq!(beat(&[4], Strum::Up, 3).raked_strings(), [1, 2, 3]);
    assert_eq!(beat(&[3], Strum::Down, 1).raked_strings(), [4]);
}

#[test]
fn a_chord_is_raked_beside_its_outermost_note() {
    assert_eq!(beat(&[1, 3], Strum::Down, 2).raked_strings(), [5, 4]);
    assert_eq!(beat(&[3, 5], Strum::Up, 5).raked_strings(), [1, 2]);
}

#[test]
fn fewer_strings_are_used_where_no_more_exist() {
    assert_eq!(beat(&[5], Strum::Down, 3).raked_strings(), [6]);
    assert_eq!(beat(&[6], Strum::Down, 3).raked_strings(), [0; 0]);
    assert_eq!(beat(&[1], Strum::Up, 3).raked_strings(), [0; 0]);
    assert_eq!(beat(&[], Strum::Down, 3).raked_strings(), [0; 0]);
    assert_eq!(beat(&[2], Strum::Down, 1).rake_room(Strum::Down), 4);
    assert_eq!(beat(&[2], Strum::Down, 1).rake_room(Strum::Up), 1);
}

#[test]
fn a_strum_or_grace_beside_the_rake_keeps_it_silent() {
    let mut strummed = beat(&[2], Strum::Down, 3);
    strummed.marks.strum = Some(Strum::Down);
    assert!(strummed.raked_strings().is_empty());
    let mut stroked = beat(&[2], Strum::Down, 3);
    stroked.marks.pick_stroke = Some(Strum::Down);
    assert!(stroked.raked_strings().is_empty());
}

#[test]
fn a_pick_stroke_counts_only_where_nothing_else_says_how_the_pick_goes() {
    let mut marks = BeatMarks {
        pick_stroke: Some(Strum::Up),
        ..BeatMarks::default()
    };
    assert_eq!(marks.played_pick_stroke(), Some(Strum::Up));
    marks.strum = Some(Strum::Up);
    assert_eq!(marks.played_pick_stroke(), Some(Strum::Up));
    marks.strum = Some(Strum::Down);
    assert_eq!(marks.played_pick_stroke(), None);
    marks.strum = None;
    marks.rasgueado = Some(Rasgueado::Ii);
    assert_eq!(marks.played_pick_stroke(), None);
}

#[test]
fn a_rake_is_saved_and_a_beat_without_one_saves_as_before() {
    let mut song = crate::new_document_song();
    let before = crate::encode_song(&song);
    song.tracks[0].bars[0].voices[0].beats = vec![beat(&[2], Strum::Up, 1)];
    let saved = crate::encode_song(&song);
    assert!(saved.contains(r#""direction": "up""#), "{saved}");
    assert_eq!(crate::decode_song(&saved).expect("a song"), song);
    assert!(!before.contains("rake"));
}
