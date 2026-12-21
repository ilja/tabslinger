//! The bars for tuplets, grace notes, the signs by notes, words over the staff and repeats.

use crate::{
    Accent, Bar, Endings, Fret, GraceLength, GraceNote, GraceTransition, LeftFinger, MarkText,
    MasterBar, NoteMarks, PlayCount, StringNumber, Tremolo, Tuplet, Tuplets,
};

use super::{bar, beat, note, one, plain, with};

pub(super) fn graces() -> Bar {
    let grace = |string: u8, fret: u8, transition| GraceNote {
        string: StringNumber::new(string).expect("a string"),
        fret: Fret::Number(fret),
        length: GraceLength::default(),
        transition,
    };
    let before = |notes: Vec<GraceNote>| move |marks: &mut crate::BeatMarks| marks.grace = notes;
    bar(vec![
        with(
            plain(4, 3, 7),
            before(vec![grace(3, 5, Some(GraceTransition::Legato))]),
        ),
        with(
            plain(4, 2, 10),
            before(vec![
                grace(2, 7, Some(GraceTransition::Legato)),
                grace(2, 8, Some(GraceTransition::Slide)),
            ]),
        ),
        with(
            plain(4, 3, 9),
            before(vec![grace(3, 7, Some(GraceTransition::Bend))]),
        ),
        with(plain(4, 1, 7), |marks| {
            marks.grace = vec![grace(1, 6, None), grace(1, 9, None), grace(2, 8, None)];
            marks.grace_on_beat = true;
        }),
    ])
}

pub(super) fn accents() -> Bar {
    let short = |m: &mut NoteMarks| m.staccato = true;
    let accent = |accent| move |m: &mut NoteMarks| m.accent = Some(accent);
    bar(vec![
        one(8, 3, 5, short),
        one(8, 1, 8, short),
        one(8, 3, 7, accent(Accent::Normal)),
        one(8, 1, 8, accent(Accent::Heavy)),
        one(4, 4, 5, |m| {
            m.staccato = true;
            m.accent = Some(Accent::Normal);
        }),
        beat(
            4,
            vec![
                note(2, 5, |m| m.left_finger = Some(LeftFinger::Index)),
                note(3, 7, |m| m.left_finger = Some(LeftFinger::Ring)),
                note(4, 7, |m| m.left_finger = Some(LeftFinger::Little)),
            ],
        ),
    ])
}

pub(super) fn picking() -> Bar {
    let tremolo = |speed| move |marks: &mut crate::BeatMarks| marks.tremolo = Some(speed);
    bar(vec![
        with(plain(4, 3, 7), tremolo(Tremolo::Eighth)),
        with(plain(8, 2, 8), tremolo(Tremolo::Sixteenth)),
        with(plain(8, 2, 8), tremolo(Tremolo::ThirtySecond)),
        with(plain(8, 4, 5), tremolo(Tremolo::ThirtySecond)),
        plain(8, 4, 5),
        with(plain(4, 1, 5), |marks| marks.fermata = true),
    ])
}

pub(super) fn words() -> Bar {
    let chord = |name: &'static str| {
        move |marks: &mut crate::BeatMarks| marks.chord_name = MarkText::new(name)
    };
    let low = |string: u8, fret: u8| {
        beat(
            4,
            vec![
                note(string, fret, |_| {}),
                note(string + 1, fret + 2, |_| {}),
                note(string + 2, fret + 2, |_| {}),
            ],
        )
    };
    bar(vec![
        with(low(4, 2), chord("Em7")),
        with(low(3, 5), |marks| {
            marks.chord_name = MarkText::new("Cmaj7");
            marks.text = MarkText::new("with feeling");
        }),
        with(plain(4, 1, 19), chord("F\u{266f}m7\u{266d}5")),
        with(plain(4, 2, 8), |marks| marks.text = MarkText::new("rit.")),
    ])
}

/// The last three bars repeat, with a first and a second ending.
pub(super) fn repeat_signs(bars: &mut [MasterBar]) {
    let [.., first, ending, second] = bars else {
        return;
    };
    first.repeat_start = true;
    ending.ending = Endings::new([1, 2]).expect("ending numbers");
    ending.repeat_end = PlayCount::new(3);
    second.ending = Endings::new([3]).expect("ending numbers");
}

/// A plain bar whose notes start at fret `fret`.
pub(super) fn repeated(fret: u8) -> Bar {
    bar(vec![
        plain(4, 3, fret),
        plain(4, 3, fret + 2),
        plain(4, 2, fret),
        plain(4, 2, fret + 1),
    ])
}

/// A bracketed triplet, two beamed triplets, a triplet inside a triplet and a quintuplet.
pub(super) fn tuplets() -> Bar {
    let triplet = [Tuplet::TRIPLET];
    let nested = [Tuplet::TRIPLET, Tuplet::TRIPLET];
    let quintuplet = [Tuplet::new(5, 4).expect("a tuplet")];
    let in_tuplet = |denominator, levels: &[Tuplet], string, fret| {
        let mut beat = plain(denominator, string, fret);
        beat.duration.tuplets = Tuplets::new(levels.iter().copied()).expect("on the grid");
        beat
    };
    let mut beats = vec![in_tuplet(4, &triplet, 3, 7), in_tuplet(8, &triplet, 3, 9)];
    beats.extend([5, 7, 8, 7, 5, 7].map(|fret| in_tuplet(16, &triplet, 2, fret)));
    beats.push(in_tuplet(8, &triplet, 2, 8));
    beats.extend([10, 8, 7].map(|fret| in_tuplet(16, &nested, 2, fret)));
    beats.push(in_tuplet(8, &triplet, 2, 5));
    beats.extend([5, 7, 9, 7, 5].map(|fret| in_tuplet(16, &quintuplet, 3, fret)));
    bar(beats)
}
