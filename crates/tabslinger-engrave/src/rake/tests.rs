use tabslinger_core::{
    Bar, Beat, BeatContent, Duration, Fret, Note, Rake, RakeStrings, Strum, Voice,
};

use crate::metrics::string_y;
use crate::{DrawItem, LayoutOptions, MarkClass, ScoreLayout, TextRole, layout_score};

/// Four quarter notes on string 3; the second is raked.
fn layout(rake: Option<(Strum, u8)>) -> ScoreLayout {
    let mut beats: Vec<Beat> = (0..4)
        .map(|_| Beat {
            duration: Duration::plain(16),
            content: BeatContent::Notes {
                first: Note::new(3, Fret::Number(9)),
                others: Vec::new(),
            },
            marks: Default::default(),
        })
        .collect();
    beats[1].marks.rake = rake.map(|(direction, strings)| Rake {
        direction,
        strings: RakeStrings::new(strings).expect("a count"),
    });
    let bar = Bar {
        voices: vec![Voice { beats }],
    };
    layout_score(&crate::test_song::song(vec![bar]), LayoutOptions::default())
}

/// `(x, y)` of every raked x on the tab, left to right.
fn crosses(layout: &ScoreLayout) -> Vec<(f64, f64)> {
    let mut found: Vec<(f64, f64)> = layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Text {
                role: TextRole::Fret,
                value,
                at,
                ..
            } if value == "x" => Some((at.x, at.y - 0.42)),
            _ => None,
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found
}

fn on_strings(found: &[(f64, f64)]) -> Vec<u8> {
    found
        .iter()
        .map(|&(_, y)| {
            (1..=6)
                .find(|&string| (string_y(string) - y).abs() < 1e-6)
                .expect("on a string line")
        })
        .collect()
}

#[test]
fn the_crossed_strings_show_in_playing_order_just_before_the_note() {
    let layout = layout(Some((Strum::Down, 3)));
    let found = crosses(&layout);
    assert_eq!(on_strings(&found), [6, 5, 4]);
    let columns = &layout.systems[0].columns;
    assert!(found[0].0 > columns[0].x && found[2].0 < columns[1].x);
    assert!(found.windows(2).all(|pair| pair[1].0 - pair[0].0 < 1.0));

    let up = crosses(&layout_up());
    assert_eq!(on_strings(&up), [1, 2]);
}

fn layout_up() -> ScoreLayout {
    layout(Some((Strum::Up, 5)))
}

#[test]
fn the_bar_makes_room_and_a_dashed_line_reaches_the_note() {
    let plain = layout(None);
    let raked = layout(Some((Strum::Down, 3)));
    let gap = |layout: &ScoreLayout| {
        let columns = &layout.systems[0].columns;
        columns[1].x - columns[0].x
    };
    assert!(gap(&raked) > gap(&plain));
    let system = &raked.systems[0];
    let mark = system
        .marks
        .iter()
        .find(|mark| mark.class == MarkClass::Rake)
        .expect("the word");
    let note = system.columns[1].x;
    assert!((mark.bounds.at.x + mark.bounds.width - note).abs() < 0.2);
    let staff_heads = system
        .items
        .iter()
        .filter(
            |item| matches!(item, DrawItem::Glyph { codepoint: '\u{E0A9}', em, .. } if *em < 4.0),
        )
        .count();
    assert_eq!(staff_heads, 3);
}
