use tabslinger_core::{Bar, Beat, BeatContent, Duration, Fret, Note, Tuplet, Voice};

use crate::{Bounds, DrawItem, LayoutOptions, MarkClass, ScoreLayout, layout_score};

/// A beat of string `string` written as `denominator` inside `levels`, outermost first.
fn beat(string: u8, denominator: i64, levels: &[(u8, u8)]) -> Beat {
    let mut duration = Duration::plain(denominator);
    duration.tuplets = tabslinger_core::Tuplets::new(
        levels
            .iter()
            .map(|&(n, m)| Tuplet::new(n, m).expect("a tuplet")),
    )
    .expect("tuplets on the grid");
    Beat {
        duration,
        content: BeatContent::Notes {
            first: Note::new(string, Fret::Number(5)),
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

fn tuplets_of(layout: &ScoreLayout, class: MarkClass) -> Vec<Bounds> {
    layout.systems[0]
        .marks
        .iter()
        .filter(|mark| mark.class == class)
        .map(|mark| mark.bounds)
        .collect()
}

fn digits(layout: &ScoreLayout) -> String {
    layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Glyph { codepoint, .. } => match u32::from(*codepoint) {
                code @ 0xE880..=0xE889 => char::from_digit(code - 0xE880, 10),
                0xE88A => Some(':'),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn brackets(layout: &ScoreLayout) -> usize {
    layout.systems[0]
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Stroke {
                    thickness: 0.16,
                    ..
                }
            )
        })
        .count()
}

fn beams(layout: &ScoreLayout) -> usize {
    layout.systems[0]
        .items
        .iter()
        .filter(|item| matches!(item, DrawItem::Beam { .. }))
        .count()
}

#[test]
fn a_beamed_triplet_has_a_number_under_its_down_beam_and_no_bracket() {
    // String 1 is high, so the stems point down.
    let layout = layout(vec![beat(1, 8, &[(3, 2)]); 3]);
    assert_eq!(digits(&layout), "3");
    assert_eq!(brackets(&layout), 0);
    let sign = tuplets_of(&layout, MarkClass::TupletBelow)[0];
    assert!(sign.at.y > layout.systems[0].frame.staff_bottom());
}

#[test]
fn a_triplet_without_one_beam_gets_a_bracket_on_its_stem_side() {
    let layout = layout(vec![beat(6, 4, &[(3, 2)]), beat(6, 8, &[(3, 2)])]);
    assert_eq!(digits(&layout), "3");
    // Two arms and two hooks.
    assert_eq!(brackets(&layout), 4);
    let sign = tuplets_of(&layout, MarkClass::TupletAbove)[0];
    let frame = layout.systems[0].frame;
    assert!(sign.at.y + sign.height < frame.staff_top);
}

#[test]
fn two_triplets_in_one_quarter_have_a_beam_each() {
    let beats = vec![beat(1, 16, &[(3, 2)]); 6];
    let layout = layout(beats);
    assert_eq!(digits(&layout), "33");
    // Two primary and two secondary beams.
    assert_eq!(beams(&layout), 4);
}

#[test]
fn an_unusual_ratio_prints_both_numbers() {
    let usual = layout(vec![beat(1, 16, &[(5, 4)]); 5]);
    assert_eq!(digits(&usual), "5");
    let unusual = layout(vec![beat(1, 16, &[(5, 3)]); 5]);
    assert_eq!(digits(&unusual), "5:3");
}

#[test]
fn an_outer_group_stands_beyond_its_inner_group() {
    let inner = beat(1, 16, &[(3, 2), (3, 2)]);
    let outer = beat(1, 8, &[(3, 2)]);
    let layout = layout(vec![
        outer.clone(),
        inner.clone(),
        inner.clone(),
        inner,
        outer,
    ]);
    let signs = tuplets_of(&layout, MarkClass::TupletBelow);
    assert_eq!(signs.len(), 2);
    let (inner, outer) = (signs[0], signs[1]);
    assert!(inner.width < outer.width);
    assert!(outer.at.y >= inner.at.y + inner.height);
}
