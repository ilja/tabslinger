use tabslinger_core::{
    Arpeggio, ArpeggioSpeed, Bar, Beat, BeatContent, BeatMarks, Duration, Fret, Note, Strum, Swell,
    Voice, Wah,
};

use crate::{DrawItem, LayoutOptions, MarkBox, MarkClass, ScoreLayout, TextRole, layout_score};

/// Four quarter chords on strings 6 and 3, with `marks` on each.
fn layout(marks: impl Fn(usize, &mut BeatMarks), scrape: Option<Strum>) -> ScoreLayout {
    let beats: Vec<Beat> = (0..4)
        .map(|index| {
            let mut low = Note::new(6, Fret::Number(3));
            if let Some(direction) = scrape {
                low.fret = Fret::Muted;
                low.marks.pick_scrape = Some(direction);
            }
            let mut beat = Beat {
                duration: Duration::plain(4),
                content: BeatContent::Notes {
                    first: low,
                    others: vec![Note::new(3, Fret::Number(12))],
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

fn marks_of(layout: &ScoreLayout, class: MarkClass) -> Vec<MarkBox> {
    let marks = &layout.systems[0].marks;
    marks
        .iter()
        .filter(|mark| mark.class == class)
        .copied()
        .collect()
}

fn strokes(layout: &ScoreLayout) -> usize {
    let items = &layout.systems[0].items;
    items
        .iter()
        .filter(|item| matches!(item, DrawItem::Stroke { dash: None, .. }))
        .count()
}

#[test]
fn an_arpeggio_draws_an_arrow_on_the_tab_and_the_staff_and_takes_room() {
    let rolled = |_, marks: &mut BeatMarks| {
        marks.arpeggio = Some(Arpeggio {
            direction: Strum::Down,
            speed: ArpeggioSpeed::default(),
        });
    };
    let plain = layout(|_, _| {}, None);
    let arrows = layout(rolled, None);
    assert_eq!(strokes(&arrows), strokes(&plain) + 8);
}

#[test]
fn a_scrape_is_labelled_and_its_line_runs_on_the_tab_and_the_staff() {
    let plain = layout(|_, _| {}, None);
    let scraped = layout(|_, _| {}, Some(Strum::Down));
    assert_eq!(marks_of(&scraped, MarkClass::Attack).len(), 4);
    assert_eq!(strokes(&scraped), strokes(&plain) + 8);
    let labelled = scraped.systems[0].items.iter().any(|item| {
        matches!(item, DrawItem::Text { role: TextRole::Italic, value, .. } if value == "P.S.")
    });
    assert!(labelled);
}

#[test]
fn joined_beats_share_a_wedge_and_others_have_their_own() {
    let swelled = |joined: bool| {
        layout(
            |index, marks| {
                marks.swell = (index < 3).then_some(Swell::In);
                marks.swell_joined = joined && index > 0;
            },
            None,
        )
    };
    assert_eq!(marks_of(&swelled(false), MarkClass::Swell).len(), 3);
    let one = marks_of(&swelled(true), MarkClass::Swell);
    assert_eq!(one.len(), 1);
    assert!(one[0].bounds.width > 8.0, "{one:?}");
}

#[test]
fn each_wah_mark_stands_over_its_beat() {
    let marked = layout(
        |index, marks| {
            marks.wah = Some([Wah::Open, Wah::Closed, Wah::Off, Wah::Open][index]);
        },
        None,
    );
    let signs = marks_of(&marked, MarkClass::Wah);
    assert_eq!(signs.len(), 4);
    assert!(
        signs
            .windows(2)
            .all(|pair| pair[0].bounds.at.x < pair[1].bounds.at.x)
    );
}
