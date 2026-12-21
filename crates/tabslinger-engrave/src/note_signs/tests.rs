use tabslinger_core::{
    Accent, Bar, Beat, BeatContent, Duration, Fret, LeftFinger, Note, NoteMarks, Tremolo, Voice,
};

use crate::{Bounds, DrawItem, LayoutOptions, LineRole, MarkClass, ScoreLayout, layout_score};

/// One beat of string `string` written as `denominator`, with `mark` applied to its note.
fn beat(string: u8, denominator: i64, mark: impl FnOnce(&mut NoteMarks)) -> Beat {
    let mut note = Note::new(string, Fret::Number(5));
    mark(&mut note.marks);
    Beat {
        duration: Duration::plain(denominator),
        content: BeatContent::Notes {
            first: note,
            others: Vec::new(),
        },
        marks: Default::default(),
    }
}

fn layout(beats: Vec<Beat>) -> ScoreLayout {
    let bar = Bar {
        voices: vec![Voice { beats }],
    };
    layout_score(&crate::test_song::song(vec![bar]), LayoutOptions::default())
}

fn box_of(layout: &ScoreLayout, class: MarkClass) -> Bounds {
    layout.systems[0]
        .marks
        .iter()
        .find(|mark| mark.class == class)
        .expect("the mark")
        .bounds
}

fn head_y(layout: &ScoreLayout) -> f64 {
    layout.systems[0]
        .items
        .iter()
        .find_map(|item| match item {
            DrawItem::Glyph {
                codepoint: '\u{E0A4}',
                origin,
                ..
            } => Some(origin.y),
            _ => None,
        })
        .expect("a notehead")
}

#[test]
fn staccato_and_accent_stand_away_from_the_stem_and_the_accent_outside_the_staff() {
    // String 1 is high, so the stem points down and the signs stand above.
    let layout = layout(vec![beat(1, 4, |m| {
        m.staccato = true;
        m.accent = Some(Accent::Normal);
    })]);
    let system = &layout.systems[0];
    let signs: Vec<Bounds> = system
        .marks
        .iter()
        .filter(|mark| mark.class == MarkClass::Articulation)
        .map(|mark| mark.bounds)
        .collect();
    let union_top = signs
        .iter()
        .map(|bounds| bounds.at.y)
        .fold(f64::MAX, f64::min);
    assert!(union_top < head_y(&layout) - 1.0);
    assert!(union_top < system.frame.staff_top - 1.0);
}

#[test]
fn ghost_parentheses_stand_on_both_sides_of_the_head() {
    let layout = layout(vec![beat(3, 4, |m| m.ghost = true)]);
    let column = layout.systems[0].columns[0].x;
    let parens: Vec<Bounds> = layout.systems[0]
        .marks
        .iter()
        .filter(|mark| mark.class == MarkClass::Parentheses)
        .map(|mark| mark.bounds)
        .collect();
    assert_eq!(parens.len(), 2);
    assert!(parens[0].at.x + parens[0].width < column - 0.4);
    assert!(parens[1].at.x > column + 0.4);
}

#[test]
fn a_finger_stands_left_of_its_head() {
    let layout = layout(vec![beat(3, 4, |m| m.left_finger = Some(LeftFinger::Ring))]);
    let finger = box_of(&layout, MarkClass::LeftFinger);
    assert!(finger.at.x + finger.width < layout.systems[0].columns[0].x - 0.59);
    let middle = finger.at.y + finger.height / 2.0;
    assert!((middle - head_y(&layout)).abs() < 0.1);
}

#[test]
fn three_tremolo_strokes_fit_on_a_beamed_stem() {
    let mut beats = vec![beat(1, 8, |_| {}), beat(1, 8, |_| {})];
    for beat in &mut beats {
        beat.marks.tremolo = Some(Tremolo::ThirtySecond);
    }
    let layout = layout(beats);
    let strokes = box_of(&layout, MarkClass::Tremolo);
    let (from, to) = layout.systems[0]
        .items
        .iter()
        .find_map(|item| match item {
            DrawItem::Line {
                from,
                to,
                role: LineRole::Stem,
                ..
            } => Some((from.y, to.y)),
            _ => None,
        })
        .expect("a stem");
    // Clear of the head at one end and of the beam at the other.
    assert!(strokes.at.y > from + 0.25);
    assert!(strokes.at.y + strokes.height < to - 0.5 - 0.1);
}

#[test]
fn a_whole_note_takes_its_accent_on_the_side_a_stem_would_leave_free() {
    // String 1 is high, so a stem would point down and the accent stands above.
    let layout = layout(vec![beat(1, 1, |m| m.accent = Some(Accent::Normal))]);
    let accent = box_of(&layout, MarkClass::Articulation);
    let head = layout.systems[0]
        .items
        .iter()
        .find_map(|item| match item {
            DrawItem::Glyph {
                codepoint: '\u{E0A2}',
                origin,
                ..
            } => Some(origin.y),
            _ => None,
        })
        .expect("a whole head");
    assert!(accent.at.y + accent.height < head);
}
