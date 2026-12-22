//! Two voices that lead on or play grace notes at one instant.

use tabslinger_core::{
    Bar, Beat, BeatContent, Duration, Fret, GraceLength, GraceNote, GraceTransition, Note,
    StringNumber, Strum, Voice, new_document_song,
};
use tabslinger_engrave::{
    Bounds, DrawItem, LayoutOptions, MarkClass, ScoreLayout, TextRole, layout_score,
};

fn beat(fret: u8, change: impl FnOnce(&mut Beat, &mut Note)) -> Beat {
    let mut note = Note::new(2, Fret::Number(fret));
    let mut beat = Beat {
        duration: Duration::plain(4),
        content: BeatContent::Rest,
        marks: Default::default(),
    };
    change(&mut beat, &mut note);
    beat.content = BeatContent::Notes {
        first: note,
        others: Vec::new(),
    };
    beat
}

fn layout(voices: [Vec<Beat>; 2]) -> ScoreLayout {
    let mut song = new_document_song();
    song.voices_enabled = true;
    song.bars.truncate(1);
    song.tracks[0].bars = vec![Bar {
        voices: voices.into_iter().map(|beats| Voice { beats }).collect(),
    }];
    layout_score(&song, LayoutOptions::default())
}

/// The H, P and sl. letters of the one system.
fn letters(layout: &ScoreLayout) -> Vec<&str> {
    layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text {
                role: TextRole::Label | TextRole::Italic,
                value,
                ..
            } => Some(value.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn two_voices_that_hammer_on_one_string_at_once_write_one_letter() {
    let voice = |from, to| {
        vec![
            beat(from, |_, note| note.marks.legato = true),
            beat(to, |_, _| {}),
        ]
    };
    assert_eq!(letters(&layout([voice(5, 7), voice(3, 4)])), ["H"]);
    // The first voice's letter stands for a place where the two differ.
    assert_eq!(letters(&layout([voice(5, 7), voice(4, 3)])), ["H"]);
}

#[test]
fn a_later_voice_writes_the_letter_of_a_place_of_its_own() {
    let led = |fret, to| {
        [
            beat(fret, |_, note| note.marks.legato = true),
            beat(to, |_, _| {}),
        ]
    };
    let lower = |mut beat: Beat| {
        if let BeatContent::Notes { first, .. } = &mut beat.content {
            first.string = 3;
        }
        beat
    };
    let first = led(5, 7).to_vec();
    // Another string at the same time.
    let elsewhere = led(3, 4).map(lower).to_vec();
    assert_eq!(letters(&layout([first.clone(), elsewhere])), ["H", "H"]);
    // The same string a beat later.
    let later: Vec<Beat> = std::iter::once(beat(2, |_, _| {}))
        .chain(led(3, 4))
        .collect();
    assert_eq!(letters(&layout([first, later])), ["H", "H"]);
}

fn grace_boxes(layout: &ScoreLayout, class: MarkClass) -> Vec<Bounds> {
    layout.systems[0]
        .marks
        .iter()
        .filter(|mark| mark.class == class)
        .map(|mark| mark.bounds)
        .collect()
}

#[test]
fn grace_notes_of_two_voices_at_one_instant_do_not_cross() {
    for transition in [
        GraceTransition::Legato,
        GraceTransition::Slide,
        GraceTransition::Bend,
    ] {
        let graced = |fret| {
            vec![beat(fret, |beat, _| {
                beat.marks.grace = vec![GraceNote {
                    string: StringNumber::new(2).expect("a string"),
                    fret: Fret::Number(fret - 2),
                    length: GraceLength::Sixteenth,
                    transition: Some(transition),
                }];
            })]
        };
        let layout = layout([graced(7), graced(4)]);
        for class in [MarkClass::Grace, MarkClass::GraceTab] {
            // What one voice draws ends before the other's starts, so no line runs through.
            let [first, second] = grace_boxes(&layout, class)[..] else {
                panic!("a box per voice");
            };
            assert!(
                second.at.x + second.width < first.at.x,
                "{transition:?}: {second:?} reaches into {first:?}"
            );
        }
    }
}

#[test]
fn grace_notes_stay_clear_of_numbers_that_stand_side_by_side() {
    let half = |string, fret| {
        beat(fret, |beat, note| {
            beat.duration = Duration::plain(2);
            note.string = string;
        })
    };
    let mut graced = half(1, 0);
    graced.marks.strum = Some(Strum::Down);
    graced.marks.grace = [(6, 7), (1, 0)]
        .map(|(string, fret)| GraceNote {
            string: StringNumber::new(string).expect("a string"),
            fret: Fret::Number(fret),
            length: GraceLength::Sixteenth,
            transition: None,
        })
        .to_vec();
    let layout = layout([vec![half(6, 10)], vec![half(6, 10), graced]]);
    let numbers = layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text {
                role: TextRole::Fret,
                value,
                at,
                size,
                ..
            } => Some((value.as_str(), at.x, 0.3 * size * value.len() as f64)),
            _ => None,
        });
    let numbers: Vec<_> = numbers.collect();
    let right = numbers.iter().filter(|(value, ..)| *value == "10");
    let right = right.map(|(_, x, half)| x + half).fold(0.0, f64::max);
    let grace = numbers.iter().find(|(value, ..)| *value == "7");
    let &(_, x, half) = grace.expect("the first grace note");
    assert!(right < x - half, "{right} runs into {}", x - half);
}
