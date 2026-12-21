use tabslinger_core::{
    Bar, Beat, BeatContent, Duration, Fret, GraceLength, GraceNote, GraceTransition, Note,
    StringNumber, Voice,
};

use crate::{DrawItem, LayoutOptions, MarkClass, ScoreLayout, TextRole, layout_score};

fn grace(fret: u8, transition: Option<GraceTransition>) -> GraceNote {
    GraceNote {
        string: StringNumber::new(3).expect("a string"),
        fret: Fret::Number(fret),
        length: GraceLength::ThirtySecond,
        transition,
    }
}

/// Four quarter notes; the second has `grace` before it.
fn layout(grace: Vec<GraceNote>, on_beat: bool) -> ScoreLayout {
    let mut beats: Vec<Beat> = (0..4)
        .map(|_| Beat {
            duration: Duration::plain(4),
            content: BeatContent::Notes {
                first: Note::new(3, Fret::Number(9)),
                others: Vec::new(),
            },
            marks: Default::default(),
        })
        .collect();
    beats[1].marks.grace = grace;
    beats[1].marks.grace_on_beat = on_beat;
    let bar = Bar {
        voices: vec![Voice { beats }],
    };
    layout_score(&crate::test_song::song(vec![bar]), LayoutOptions::default())
}

fn numbers(layout: &ScoreLayout) -> Vec<(String, f64, f64)> {
    layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text {
                role: TextRole::Fret,
                value,
                at,
                size,
                ..
            } => Some((value.clone(), at.x, *size)),
            _ => None,
        })
        .collect()
}

fn beams(layout: &ScoreLayout) -> usize {
    layout.systems[0]
        .items
        .iter()
        .filter(|item| matches!(item, DrawItem::Beam { .. }))
        .count()
}

/// The slash is the one slanted stroke of a lone grace note without a transition.
fn strokes(layout: &ScoreLayout) -> usize {
    layout.systems[0]
        .items
        .iter()
        .filter(|item| matches!(item, DrawItem::Stroke { .. }))
        .count()
}

#[test]
fn grace_notes_stand_small_between_the_beat_before_and_their_own() {
    let layout = layout(vec![grace(5, None), grace(7, None)], false);
    let numbers = numbers(&layout);
    let columns: Vec<f64> = layout.systems[0]
        .columns
        .iter()
        .map(|column| column.x)
        .collect();
    let small: Vec<&(String, f64, f64)> =
        numbers.iter().filter(|(value, ..)| value != "9").collect();
    assert_eq!(small.len(), 2);
    assert!(small.iter().all(|(.., size)| *size < 1.2));
    assert!(columns[0] < small[0].1 && small[0].1 < small[1].1 && small[1].1 < columns[1]);
    // A chain of 32nds has three beams.
    assert_eq!(beams(&layout), 3);
}

#[test]
fn only_grace_notes_before_the_beat_are_slashed() {
    let before = layout(vec![grace(5, None)], false);
    let on = layout(vec![grace(5, None)], true);
    assert_eq!((strokes(&before), strokes(&on)), (1, 0));
}

#[test]
fn a_grace_note_reserves_room_on_both_staves() {
    let layout = layout(vec![grace(5, Some(GraceTransition::Slide))], true);
    let marks = &layout.systems[0].marks;
    let side = |class| {
        marks
            .iter()
            .find(|mark| mark.class == class)
            .expect("a grace box")
            .bounds
    };
    let (staff, tab) = (side(MarkClass::Grace), side(MarkClass::GraceTab));
    let column = layout.systems[0].columns[1].x;
    assert!(staff.at.x + staff.width < column);
    assert!(tab.at.y > layout.systems[0].frame.staff_bottom());
}
