//! Bars that several voices share.

use tabslinger_core::{
    Address, Bar, Beat, BeatContent, Duration, Fret, Note, PlayCount, Song, Voice,
    new_document_song, sample_song,
};
use tabslinger_engrave::{
    DrawItem, LayoutOptions, LineRole, Point, ScoreLayout, TextRole, dump_layout, hit_test_system,
    layout_score, voice_at,
};

/// A beat of 1/`value` with these (string, fret) notes, or a rest without any.
fn beat(value: i64, notes: &[(u8, u8)]) -> Beat {
    let mut notes = notes
        .iter()
        .map(|&(string, fret)| Note::new(string, Fret::Number(fret)));
    let content = match notes.next() {
        Some(first) => BeatContent::Notes {
            first,
            others: notes.collect(),
        },
        None => BeatContent::Rest,
    };
    Beat {
        duration: Duration::plain(value),
        content,
        marks: Default::default(),
    }
}

/// One bar with these voices.
fn song(voices: Vec<Vec<Beat>>) -> Song {
    let mut song = new_document_song();
    song.voices_enabled = true;
    song.bars.truncate(1);
    song.tracks[0].bars = vec![Bar {
        voices: voices.into_iter().map(|beats| Voice { beats }).collect(),
    }];
    song
}

fn layout(voices: Vec<Vec<Beat>>) -> ScoreLayout {
    layout_score(&song(voices), LayoutOptions::default())
}

/// Whether each stem of voice `voice` points up, in beat order.
fn stems_up(layout: &ScoreLayout, voice: usize) -> Vec<bool> {
    layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Line {
                from,
                to,
                role: LineRole::Stem,
                address: Some(address),
                ..
            } if address.voice == voice => Some(to.y < from.y),
            _ => None,
        })
        .collect()
}

/// The pen positions of the noteheads and rests of voice `voice`.
fn signs(layout: &ScoreLayout, voice: usize) -> Vec<(char, Point)> {
    layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Glyph {
                origin,
                codepoint: codepoint @ ('\u{E0A0}'..='\u{E0FF}' | '\u{E4E3}'..='\u{E4EA}'),
                address: Some(address),
                ..
            } if address.voice == voice => Some((*codepoint, *origin)),
            _ => None,
        })
        .collect()
}

fn numbers(layout: &ScoreLayout, voice: usize) -> Vec<Point> {
    layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text {
                at,
                role: TextRole::Fret,
                address: Some(address),
                ..
            } if address.voice == voice => Some(*at),
            _ => None,
        })
        .collect()
}

#[test]
fn voices_that_share_a_bar_point_their_stems_apart() {
    // High notes in voice 2 and low ones in voice 1, each against its usual direction.
    let both = layout(vec![
        vec![beat(4, &[(6, 3)]), beat(4, &[(6, 3)])],
        vec![beat(4, &[(1, 8)]), beat(4, &[(1, 8)])],
    ]);
    assert_eq!(stems_up(&both, 0), [true, true]);
    assert_eq!(stems_up(&both, 1), [false, false]);
    // A voice alone keeps the stems its notes ask for.
    let alone = layout(vec![Vec::new(), vec![beat(4, &[(1, 8)])]]);
    assert_eq!(stems_up(&alone, 1), [false]);
}

#[test]
fn rests_move_to_their_voices_side() {
    let layout = layout(vec![vec![beat(4, &[])], vec![beat(4, &[])]]);
    let y = |voice| signs(&layout, voice)[0].1.y;
    let middle = layout.systems[0].frame.staff_top + 2.0;
    assert!(y(0) < middle && y(1) > middle, "{} {}", y(0), y(1));
}

#[test]
fn a_unison_shares_its_head_only_for_one_written_value() {
    // String 3 open and string 4 fret 5 are one pitch.
    let shared = layout(vec![vec![beat(4, &[(3, 0)])], vec![beat(4, &[(4, 5)])]]);
    assert_eq!(signs(&shared, 0)[0].1, signs(&shared, 1)[0].1);
    let apart = layout(vec![vec![beat(4, &[(3, 0)])], vec![beat(2, &[(4, 5)])]]);
    let distance = (signs(&apart, 0)[0].1.x - signs(&apart, 1)[0].1.x).abs();
    assert!(distance > 1.18, "{distance}");
}

#[test]
fn numbers_stand_side_by_side_only_on_one_string() {
    let strings = layout(vec![vec![beat(4, &[(1, 5)])], vec![beat(4, &[(6, 3)])]]);
    assert_eq!(numbers(&strings, 0)[0].x, numbers(&strings, 1)[0].x);
    let one = layout(vec![vec![beat(4, &[(2, 5)])], vec![beat(4, &[(2, 10)])]]);
    assert!(numbers(&one, 1)[0].x - numbers(&one, 0)[0].x > 1.7);
}

#[test]
fn beats_of_both_voices_stand_in_time_order() {
    let layout = layout(vec![
        vec![beat(4, &[(1, 5)]), beat(4, &[(1, 5)]), beat(2, &[(1, 5)])],
        vec![beat(8, &[(6, 3)]); 8],
    ]);
    let x = |voice: usize, beat: usize| {
        layout.systems[0]
            .columns
            .iter()
            .find(|column| (column.voice, column.beat) == (voice, beat))
            .expect("a column")
            .x
    };
    assert_eq!([x(0, 0), x(0, 1), x(0, 2)], [x(1, 0), x(1, 2), x(1, 4)]);
}

#[test]
fn a_click_and_the_cursor_work_in_the_named_voice() {
    let layout = layout(vec![
        vec![beat(4, &[(1, 5)]), beat(4, &[(1, 5)])],
        vec![beat(2, &[(6, 3)])],
    ]);
    let system = &layout.systems[0];
    let number = numbers(&layout, 1)[0];
    let on_number = Point {
        x: number.x,
        y: number.y - 0.55,
    };
    assert_eq!(voice_at(system, on_number, 0), Some(1));
    // Between the voices no note is under the pointer.
    let empty = Point {
        x: number.x,
        y: system.frame.tab_top + 2.75,
    };
    assert_eq!(voice_at(system, empty, 0), None);
    let second_column = system.columns[1].x;
    let hit = |voice| {
        let at = Point {
            x: second_column,
            y: system.frame.tab_top,
        };
        hit_test_system(system, at, voice).map(|hit| (hit.voice, hit.beat))
    };
    assert_eq!(hit(0), Some((0, 1)));
    // Voice 2 has no beat there: the half note it holds is the nearest.
    assert_eq!(hit(1), Some((1, 0)));
    let cursor = Address {
        track: 0,
        bar: 0,
        voice: 1,
        beat: 0,
        string: Some(6),
    };
    let geometry = layout.locate_cursor(cursor).expect("a cursor in voice 2");
    assert_eq!(geometry.fret.as_deref(), Some("3"));
}

#[test]
fn a_voice_without_beats_takes_its_first_one_at_the_start() {
    let layout = layout(vec![vec![beat(1, &[(1, 5)])]]);
    let cursor = Address {
        track: 0,
        bar: 0,
        voice: 2,
        beat: 0,
        string: Some(1),
    };
    assert!(layout.locate_cursor(cursor).is_some());
}

#[test]
fn signs_that_every_voice_shares_belong_to_no_voice() {
    let mut song = song(vec![vec![beat(1, &[(1, 5)])], vec![beat(1, &[(6, 3)])]]);
    song.bars[0].repeat_start = true;
    song.bars[0].repeat_end = PlayCount::new(2);
    let layout = layout_score(&song, LayoutOptions::default());
    // Meter digits and repeat dots.
    let voices: Vec<Option<usize>> = layout.systems[0]
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Glyph {
                    codepoint: '\u{E080}'..='\u{E089}' | '\u{E044}',
                    ..
                }
            )
        })
        .map(DrawItem::voice)
        .collect();
    assert_eq!(voices, [None; 10]);
}

/// The mockup's music: the sample with a half and a quarter note in voice 2 of bar 5.
#[test]
fn two_voices_match_their_snapshot() {
    let mut song = sample_song();
    song.voices_enabled = true;
    let second = vec![beat(2, &[(6, 7)]), beat(4, &[(6, 10)])];
    song.tracks[0].bars[4].voices.push(Voice { beats: second });
    let layout = layout_score(&song, LayoutOptions::default());
    insta::assert_snapshot!("voices", dump_layout(&layout));
}
