use tabslinger_core::{Bar, Beat, BeatContent, Duration, Endings, Fret, Note, PlayCount, Voice};

use crate::{
    DrawItem, LayoutOptions, LineRole, MarkClass, ScoreLayout, TextRole, bar_spans, layout_score,
};

/// `count` bars of eight eighths, with `set` applied to the master bars.
fn layout(count: usize, set: impl FnOnce(&mut [tabslinger_core::MasterBar])) -> ScoreLayout {
    let beat = Beat {
        duration: Duration::plain(8),
        content: BeatContent::Notes {
            first: Note::new(3, Fret::Number(5)),
            others: Vec::new(),
        },
        marks: Default::default(),
    };
    let bar = Bar {
        voices: vec![Voice {
            beats: vec![beat; 8],
        }],
    };
    let mut song = crate::test_song::song(vec![bar; count]);
    set(&mut song.bars);
    layout_score(&song, LayoutOptions::default())
}

fn dots(layout: &ScoreLayout) -> usize {
    layout
        .systems
        .iter()
        .flat_map(|system| &system.items)
        .filter(|item| {
            matches!(
                item,
                DrawItem::Glyph {
                    codepoint: '\u{E044}',
                    ..
                }
            )
        })
        .count()
}

fn words(layout: &ScoreLayout) -> Vec<String> {
    layout
        .systems
        .iter()
        .flat_map(|system| &system.items)
        .filter_map(|item| match item {
            DrawItem::Text {
                role: TextRole::Tempo,
                value,
                ..
            } => Some(value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_repeat_has_dots_on_both_staves_and_leaves_the_bars_their_spans() {
    let layout = layout(3, |bars| {
        bars[1].repeat_start = true;
        bars[1].repeat_end = PlayCount::new(2);
    });
    // Two dots a stave, at the start and at the end.
    assert_eq!(dots(&layout), 8);
    assert_eq!(words(&layout), Vec::<String>::new());
    let spans = bar_spans(&layout.systems[0]);
    assert_eq!(spans.len(), 3);
    assert!(spans.windows(2).all(|pair| pair[0].2 == pair[1].1));
}

#[test]
fn an_end_and_a_start_share_one_thick_line() {
    let layout = layout(2, |bars| {
        bars[0].repeat_end = PlayCount::new(2);
        bars[1].repeat_start = true;
    });
    let thick: Vec<f64> = layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Line {
                from,
                thickness: 0.5,
                role: LineRole::Barline,
                ..
            } => Some(from.x),
            _ => None,
        })
        .collect();
    // One over each stave.
    assert_eq!(thick.len(), 2);
    assert_eq!(dots(&layout), 8);
}

#[test]
fn a_passage_played_more_than_twice_says_how_often() {
    let layout = layout(1, |bars| bars[0].repeat_end = PlayCount::new(4));
    assert_eq!(words(&layout), ["\u{d7}4"]);
}

#[test]
fn an_ending_over_a_system_break_is_named_again_and_closes_only_at_its_end() {
    let layout = layout(8, |bars| {
        for bar in &mut bars[1..6] {
            bar.ending = Endings::new([1, 2, 3]).unwrap();
        }
        bars[5].repeat_end = PlayCount::new(3);
    });
    assert!(layout.systems.len() > 1);
    let words = words(&layout);
    assert_eq!(words, ["1.\u{2013}3.", "\u{d7}3", "(1.\u{2013}3.)"]);
    let brackets = layout
        .systems
        .iter()
        .flat_map(|system| &system.marks)
        .filter(|mark| mark.class == MarkClass::Ending)
        .count();
    assert_eq!(brackets, 2);
}
