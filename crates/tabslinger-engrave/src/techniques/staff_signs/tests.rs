use tabslinger_core::{
    Bar, Barre, BarreFret, Beat, BeatContent, BeatMarks, Duration, Fret, Note, Ottava, Strum, Voice,
};

use crate::{DrawItem, LayoutOptions, MarkBox, MarkClass, ScoreLayout, TextRole, layout_score};

/// Four quarter notes on string 1 with `marks` on each.
fn layout(marks: impl Fn(usize, &mut BeatMarks)) -> ScoreLayout {
    let beats: Vec<Beat> = (0..4)
        .map(|index| {
            let mut beat = Beat {
                duration: Duration::plain(4),
                content: BeatContent::Notes {
                    first: Note::new(1, Fret::Number(12)),
                    others: Vec::new(),
                },
                marks: Default::default(),
            };
            marks(index, &mut beat.marks);
            beat
        })
        .collect();
    let bar = Bar {
        voices: vec![Voice { beats }],
    };
    layout_score(&crate::test_song::song(vec![bar]), LayoutOptions::default())
}

fn mark(layout: &ScoreLayout, class: MarkClass) -> MarkBox {
    let marks = &layout.systems[0].marks;
    *marks
        .iter()
        .find(|mark| mark.class == class)
        .expect("the sign")
}

/// The height of the first notehead.
fn head_y(layout: &ScoreLayout) -> f64 {
    let items = &layout.systems[0].items;
    let head = items.iter().find_map(|item| match item {
        DrawItem::Glyph {
            origin,
            codepoint: '\u{E0A4}',
            ..
        } => Some(origin.y),
        _ => None,
    });
    head.expect("a head") - layout.systems[0].frame.staff_top
}

#[test]
fn an_octave_sign_writes_the_staff_away_and_spans_its_beats() {
    let plain = layout(|_, _| {});
    for (sign, moved, class) in [
        (Ottava::Up8, 3.5, MarkClass::OttavaAbove),
        (Ottava::Down15, -7.0, MarkClass::OttavaBelow),
    ] {
        let layout = layout(|index, marks| marks.octave = (index < 3).then_some(sign));
        assert!((head_y(&layout) - head_y(&plain) - moved).abs() < 1e-9);
        let bounds = mark(&layout, class).bounds;
        let columns = &layout.systems[0].columns;
        assert!(bounds.at.x < columns[0].x);
        assert!(bounds.at.x + bounds.width > columns[2].x);
        assert!(bounds.at.x + bounds.width < columns[3].x);
    }
}

#[test]
fn a_barre_reads_its_fret_over_the_tab_and_hooks_down_at_its_end() {
    let barre = Barre {
        fret: BarreFret::new(7).expect("a fret"),
        half: true,
    };
    let layout = layout(|_, marks| marks.barre = Some(barre));
    mark(&layout, MarkClass::Barre);
    let items = &layout.systems[0].items;
    let words = items.iter().any(|item| {
        matches!(item, DrawItem::Text { value, role: TextRole::BoldItalic, .. } if value == "½C VII")
    });
    assert!(words);
}

#[test]
fn each_pick_stroke_stands_over_its_column() {
    let layout = layout(|index, marks| {
        marks.pick_stroke = Some(if index % 2 == 0 {
            Strum::Down
        } else {
            Strum::Up
        });
    });
    let system = &layout.systems[0];
    let found: Vec<f64> = system
        .marks
        .iter()
        .filter(|mark| mark.class == MarkClass::PickStroke)
        .map(|mark| mark.bounds.at.x + mark.bounds.width / 2.0)
        .collect();
    assert_eq!(found.len(), 4);
    for (x, column) in found.iter().zip(&system.columns) {
        assert!((x - column.x).abs() < 0.01);
    }
}
