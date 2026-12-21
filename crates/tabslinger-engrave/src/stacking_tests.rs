//! Layout tests of the room that systems make.

use tabslinger_core::{Bar, Beat, BeatContent, Duration, Fret, Note, Voice};

use crate::ink::ink_of;
use crate::{Bounds, DrawItem, LayoutOptions, LineRole, ScoreLayout, TextRole, layout_score};

/// A bar with a note so high that it reaches over the bar number line.
pub(crate) fn high_note_layout() -> ScoreLayout {
    let beat = |fret| Beat {
        duration: Duration::plain(1),
        content: BeatContent::Notes {
            first: Note::new(1, Fret::Number(fret)),
            others: Vec::new(),
        },
        marks: Default::default(),
    };
    let bar = |fret| Bar {
        voices: vec![Voice {
            beats: vec![beat(fret)],
        }],
    };
    let song = crate::test_song::song(vec![bar(24), bar(5)]);
    layout_score(&song, LayoutOptions::default())
}

#[test]
fn a_high_note_moves_the_staves_down_and_the_numbers_clear_of_it() {
    let layout = high_note_layout();
    let system = &layout.systems[0];
    let frame = system.frame;
    assert!(frame.staff_top > 5.75);
    assert_eq!(frame.tab_top - frame.staff_top, 11.5);
    assert_eq!(system.height, frame.body);
    assert!(frame.body > 25.75);

    let ink = ink_of(system.items.iter().filter(|item| !is_header(item)));
    assert!(ink.iter().all(|bounds| bounds.at.y >= -0.125 - 1e-9));
    for mark in &system.marks {
        for bounds in &ink {
            assert!(!meet(mark.bounds, *bounds), "{:?} {bounds:?}", mark.bounds);
        }
    }
}

/// The bar number line and the staff and string lines behind everything.
fn is_header(item: &DrawItem) -> bool {
    matches!(
        item,
        DrawItem::BarPill { .. }
            | DrawItem::SectionBox { .. }
            | DrawItem::Text {
                role: TextRole::BarNumber | TextRole::Tempo,
                ..
            }
            | DrawItem::Line {
                role: LineRole::Staff | LineRole::String | LineRole::Barline,
                ..
            }
    )
}

fn meet(a: Bounds, b: Bounds) -> bool {
    a.at.x < b.at.x + b.width
        && b.at.x < a.at.x + a.width
        && a.at.y < b.at.y + b.height
        && b.at.y < a.at.y + a.height
}
