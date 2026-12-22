use crate::Fraction;
use crate::{Bar, Barre, BarreFret, Beat, BeatContent, Duration, Fret, Note, Ottava, Voice};

fn barre(fret: u8, half: bool) -> Barre {
    Barre {
        fret: BarreFret::new(fret).expect("a fret"),
        half,
    }
}

fn beat(notes: &[(u8, u8)]) -> Beat {
    let mut notes = notes
        .iter()
        .map(|&(string, fret)| Note::new(string, Fret::Number(fret)));
    Beat {
        duration: Duration::plain(4),
        content: BeatContent::Notes {
            first: notes.next().expect("a note"),
            others: notes.collect(),
        },
        marks: Default::default(),
    }
}

#[test]
fn a_barre_is_labelled_with_a_roman_fret() {
    let labels = [1, 4, 7, 9, 12, 19, 24].map(|fret| barre(fret, false).label());
    assert_eq!(
        labels,
        ["C I", "C IV", "C VII", "C IX", "C XII", "C XIX", "C XXIV"]
    );
    assert_eq!(barre(7, true).label(), "½C VII");
}

#[test]
fn a_barre_is_suggested_from_the_lowest_fretted_notes() {
    let chord = beat(&[(1, 5), (2, 6), (3, 0), (6, 5)]);
    assert_eq!(Barre::suggested([&chord]), barre(5, false));
    let high = beat(&[(1, 7), (3, 7), (4, 9)]);
    assert_eq!(Barre::suggested([&high]), barre(7, true));
    assert_eq!(Barre::suggested([&beat(&[(2, 0)])]), barre(1, false));
}

#[test]
fn a_sign_of_one_voice_holds_for_the_time_of_every_voice() {
    let mut marked = beat(&[(1, 0)]);
    marked.marks.octave = Some(Ottava::Up8);
    let bar = Bar {
        voices: vec![
            Voice {
                beats: vec![beat(&[(1, 0)]), beat(&[(1, 0)])],
            },
            Voice {
                beats: vec![marked],
            },
        ],
    };
    assert_eq!(bar.octave_at(Fraction::new(1, 8)), Some(Ottava::Up8));
    assert_eq!(bar.octave_at(Fraction::new(1, 4)), None);
}
