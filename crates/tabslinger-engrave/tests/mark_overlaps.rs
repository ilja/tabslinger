//! Random songs full of techniques: marks stay apart and inside their rows.

use proptest::option::of;
use proptest::prelude::*;
use tabslinger_core::{
    Accent, Attack, Bar, Beat, BeatContent, BeatMarks, BendCurve, Duration, Dynamic, Fret,
    FretNumber, Hairpin, Harmonic, Note, NoteMarks, Rasgueado, RightFinger, SlideIn, SlideOut,
    Song, Strum, Touch, Trill, Vibrato, Voice, WhammyCurve, new_document_song,
};
use tabslinger_engrave::{
    Bounds, DrawItem, LayoutOptions, ScoreLayout, SystemLayout, TextRole, layout_score,
};

/// Slack for boxes that only touch.
const TOUCH: f64 = 1e-6;

fn pick<T: Clone + std::fmt::Debug + 'static>(values: Vec<T>) -> impl Strategy<Value = Option<T>> {
    of(proptest::sample::select(values))
}

/// Each mark is on about one note in six, so that beats combine a few.
fn rare<T: Clone + std::fmt::Debug + 'static>(values: Vec<T>) -> impl Strategy<Value = Option<T>> {
    proptest::option::weighted(0.16, proptest::sample::select(values))
}

fn note_marks() -> impl Strategy<Value = NoteMarks> {
    let fret = FretNumber::new(19).expect("a fret");
    let flags = proptest::collection::vec(proptest::bool::weighted(0.16), 4);
    let slides = (
        rare(vec![
            SlideOut::Shift,
            SlideOut::Legato,
            SlideOut::Down,
            SlideOut::Up,
        ]),
        rare(vec![SlideIn::Below, SlideIn::Above]),
    );
    let sounds = (
        rare(vec![Vibrato::Slight, Vibrato::Wide]),
        rare(vec![Attack::Tap, Attack::Slap, Attack::Pop]),
        rare(vec![Trill {
            fret,
            speed: Default::default(),
        }]),
        rare(vec![
            Harmonic::Natural,
            Harmonic::Artificial {
                touch: Touch::default(),
            },
            Harmonic::Pinch,
            Harmonic::Tapped { fret },
            Harmonic::Feedback,
        ]),
        rare(vec![
            BendCurve::full(),
            BendCurve::bend_release(),
            BendCurve::pre_bend_release(),
        ]),
        rare(vec![RightFinger::P, RightFinger::A]),
    );
    (flags, slides, sounds).prop_map(|(flags, (slide_out, slide_in), sounds)| {
        let (vibrato, attack, trill, harmonic, bend, right_finger) = sounds;
        NoteMarks {
            legato: flags[0] && slide_out.is_none(),
            palm_mute: flags[1],
            let_ring: flags[2],
            ghost: flags[3],
            accent: Some(Accent::Normal),
            slide_out,
            slide_in,
            vibrato,
            attack,
            trill,
            harmonic,
            bend,
            right_finger,
            ..NoteMarks::NONE
        }
    })
}

fn beat_marks() -> impl Strategy<Value = BeatMarks> {
    (
        rare(vec![WhammyCurve::dip(), WhammyCurve::pre_dive_return()]),
        rare(vec![Strum::Down, Strum::Up]),
        rare(vec![Rasgueado::MiiTriplet, Rasgueado::Peami]),
        rare(vec![Dynamic::Ppp, Dynamic::F, Dynamic::Fff]),
        rare(vec![Hairpin::Crescendo, Hairpin::Diminuendo]),
    )
        .prop_map(|(whammy, strum, rasgueado, dynamic, hairpin)| BeatMarks {
            whammy,
            strum,
            rasgueado,
            dynamic,
            hairpin,
            ..BeatMarks::default()
        })
}

fn beat() -> impl Strategy<Value = Beat> {
    let notes = proptest::collection::btree_map(1u8..=6, (0u8..=24, note_marks()), 0..4);
    (
        proptest::sample::select(vec![2i64, 4, 8, 16]),
        notes,
        beat_marks(),
    )
        .prop_map(|(denominator, notes, marks)| {
            let mut notes = notes.into_iter().map(|(string, (fret, marks))| {
                let mut note = Note::new(string, Fret::Number(fret));
                note.marks = marks;
                note
            });
            let content = notes
                .next()
                .map_or(BeatContent::Rest, |first| BeatContent::Notes {
                    first,
                    others: notes.collect(),
                });
            Beat {
                duration: Duration::plain(denominator),
                content,
                marks,
            }
        })
}

fn song() -> impl Strategy<Value = Song> {
    let bar = (
        proptest::collection::vec(beat(), 0..7),
        pick(vec!["Verse", "A rather long section name"]),
        90u16..93,
    );
    proptest::collection::vec(bar, 1..8).prop_map(|bars| {
        let mut song = new_document_song();
        let master = song.bars[0].clone();
        song.bars = bars
            .iter()
            .map(|(_, section, tempo)| {
                let mut master = master.clone();
                master.section = section.map(String::from);
                master.tempo_bpm = *tempo;
                master
            })
            .collect();
        song.tracks[0].bars = bars
            .into_iter()
            .map(|(beats, ..)| Bar {
                voices: vec![Voice { beats }],
            })
            .collect();
        song
    })
}

fn meet(a: Bounds, b: Bounds) -> bool {
    a.at.x + TOUCH < b.at.x + b.width
        && b.at.x + TOUCH < a.at.x + a.width
        && a.at.y + TOUCH < b.at.y + b.height
        && b.at.y + TOUCH < a.at.y + a.height
}

fn check_marks(layout: &ScoreLayout, system: &SystemLayout) -> Result<(), TestCaseError> {
    let left = layout.options.margin;
    let right = left + system.width;
    for (index, mark) in system.marks.iter().enumerate() {
        let bounds = mark.bounds;
        prop_assert!(bounds.at.y >= -0.125 - TOUCH, "{mark:?} leaves the top");
        prop_assert!(
            bounds.at.y + bounds.height <= system.frame.body + TOUCH,
            "{mark:?} leaves the bottom of {}",
            system.frame.body
        );
        prop_assert!(bounds.at.x >= left - TOUCH, "{mark:?} leaves the left");
        prop_assert!(
            bounds.at.x + bounds.width <= right + TOUCH,
            "{mark:?} passes {right}"
        );
        for other in &system.marks[index + 1..] {
            prop_assert!(!meet(bounds, other.bounds), "{mark:?} meets {other:?}");
        }
    }
    Ok(())
}

/// The box a word or sign takes, a little smaller than the engraver assumes.
fn word_box(item: &DrawItem) -> Option<(Bounds, &str)> {
    let DrawItem::Text {
        at,
        role,
        value,
        size,
        ..
    } = item
    else {
        return None;
    };
    let width = 0.4 * size * value.chars().count() as f64;
    let left = match role {
        TextRole::Fret | TextRole::Label | TextRole::SectionLetter => at.x - width / 2.0,
        _ => at.x,
    };
    let bounds = Bounds {
        at: tabslinger_engrave::Point {
            x: left,
            y: at.y - 0.65 * size,
        },
        width,
        height: 0.65 * size,
    };
    Some((bounds, value))
}

fn check_words(system: &SystemLayout) -> Result<(), TestCaseError> {
    let words: Vec<(Bounds, &str)> = system.items.iter().filter_map(word_box).collect();
    for (index, (bounds, value)) in words.iter().enumerate() {
        for (other, other_value) in &words[index + 1..] {
            prop_assert!(
                !meet(*bounds, *other),
                "{value} at {bounds:?} meets {other_value} at {other:?}"
            );
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn marks_never_meet_and_never_leave_their_row(song in song()) {
        let layout = layout_score(&song, LayoutOptions::default());
        for system in &layout.systems {
            check_marks(&layout, system)?;
            check_words(system)?;
        }
    }
}
