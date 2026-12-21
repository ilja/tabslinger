//! A song with one bar per group of techniques, that `--scene techniques` shows.

use crate::{
    Accent, Attack, Bar, Beat, BeatContent, BendCurve, Duration, Dynamic, Endings, Fret,
    FretNumber, GraceLength, GraceNote, GraceTransition, Hairpin, Harmonic, Key, LeftFinger,
    MarkText, MasterBar, Mode, Note, NoteMarks, PlayCount, Rasgueado, RightFinger, SlideIn,
    SlideOut, Song, StringNumber, Strum, TimeSignature, Touch, Track, Tremolo, Trill, Tuning,
    Vibrato, Voice, WhammyCurve,
};

pub fn technique_song() -> Song {
    let groups = [
        ("Legato", legato()),
        ("Slides", slides()),
        ("Bends", bends()),
        ("Whammy", whammy()),
        ("Vibrato", vibrato()),
        ("Muting", muting()),
        ("Harmonics", harmonics()),
        ("Attacks", attacks()),
        ("Strums", strums()),
        ("Ghost", ghosts()),
        ("Dynamics", dynamics()),
        ("Swells", swells()),
        ("Grace", graces()),
        ("Accents", accents()),
        ("Picking", picking()),
        ("Words", words()),
        ("Repeat", repeated(7)),
        ("First ending", repeated(5)),
        ("Second ending", repeated(3)),
    ];
    let master = |name: &str| MasterBar {
        meter: TimeSignature::COMMON,
        key: Key::new(0, Mode::Major).expect("C major is a key"),
        tempo_bpm: 96,
        section: Some(name.to_string()),
        repeat_start: false,
        repeat_end: None,
        ending: Default::default(),
    };
    let mut song = Song {
        voices_enabled: false,
        title: "Techniques".into(),
        subtitle: "One bar for each group".into(),
        artist: String::new(),
        bars: groups.iter().map(|(name, _)| master(name)).collect(),
        tracks: vec![Track {
            name: "Guitar".into(),
            instrument: String::new(),
            tuning: Tuning::STANDARD,
            capo: 0,
            bars: groups.into_iter().map(|(_, bar)| bar).collect(),
        }],
    };
    repeat_signs(&mut song.bars);
    song
}

/// The last three bars repeat, with a first and a second ending.
fn repeat_signs(bars: &mut [MasterBar]) {
    let [.., first, ending, second] = bars else {
        return;
    };
    first.repeat_start = true;
    ending.ending = Endings::new([1, 2]).expect("ending numbers");
    ending.repeat_end = PlayCount::new(3);
    second.ending = Endings::new([3]).expect("ending numbers");
}

fn bar(beats: Vec<Beat>) -> Bar {
    Bar {
        voices: vec![Voice { beats }],
    }
}

/// One note with marks.
fn note(string: u8, fret: u8, mark: impl FnOnce(&mut NoteMarks)) -> Note {
    let mut note = Note::new(string, Fret::Number(fret));
    mark(&mut note.marks);
    note
}

fn beat(denominator: i64, notes: Vec<Note>) -> Beat {
    let mut notes = notes.into_iter();
    let first = notes.next().expect("a beat needs a note");
    Beat {
        duration: Duration::plain(denominator),
        content: BeatContent::Notes {
            first,
            others: notes.collect(),
        },
        marks: Default::default(),
    }
}

fn one(denominator: i64, string: u8, fret: u8, mark: impl FnOnce(&mut NoteMarks)) -> Beat {
    beat(denominator, vec![note(string, fret, mark)])
}

fn plain(denominator: i64, string: u8, fret: u8) -> Beat {
    one(denominator, string, fret, |_| {})
}

fn with(mut beat: Beat, mark: impl FnOnce(&mut crate::BeatMarks)) -> Beat {
    mark(&mut beat.marks);
    beat
}

fn legato() -> Bar {
    bar(vec![
        one(8, 3, 5, |m| m.legato = true),
        one(8, 3, 7, |m| m.legato = true),
        one(8, 3, 9, |m| m.legato = true),
        plain(8, 3, 7),
        beat(
            4,
            vec![
                note(1, 5, |m| m.legato = true),
                note(2, 5, |m| m.legato = true),
            ],
        ),
        beat(4, vec![note(1, 8, |_| {}), note(2, 8, |_| {})]),
    ])
}

fn slides() -> Bar {
    let out = |slide| move |m: &mut NoteMarks| m.slide_out = Some(slide);
    let into = |slide| move |m: &mut NoteMarks| m.slide_in = Some(slide);
    bar(vec![
        one(8, 3, 5, out(SlideOut::Shift)),
        plain(8, 3, 9),
        one(8, 3, 9, out(SlideOut::Legato)),
        plain(8, 3, 5),
        one(8, 2, 7, into(SlideIn::Below)),
        one(8, 2, 7, out(SlideOut::Down)),
        one(8, 2, 10, into(SlideIn::Above)),
        one(8, 2, 10, out(SlideOut::Up)),
    ])
}

fn bends() -> Bar {
    let bend = |curve| move |m: &mut NoteMarks| m.bend = Some(curve);
    bar(vec![
        one(4, 3, 9, bend(BendCurve::full())),
        one(4, 2, 10, bend(BendCurve::bend_release())),
        one(4, 3, 7, bend(BendCurve::pre_bend_release())),
        one(4, 1, 12, bend(BendCurve::half())),
    ])
}

fn whammy() -> Bar {
    let dip = |curve| move |marks: &mut crate::BeatMarks| marks.whammy = Some(curve);
    bar(vec![
        with(plain(4, 3, 7), dip(WhammyCurve::dip())),
        with(plain(4, 3, 7), dip(WhammyCurve::dive())),
        with(plain(4, 3, 7), dip(WhammyCurve::dive_return())),
        with(plain(4, 3, 7), dip(WhammyCurve::pre_dive())),
    ])
}

fn vibrato() -> Bar {
    let shake = |width| move |m: &mut NoteMarks| m.vibrato = Some(width);
    bar(vec![
        one(4, 2, 8, shake(Vibrato::Slight)),
        one(4, 2, 10, shake(Vibrato::Wide)),
        one(4, 3, 9, shake(Vibrato::Slight)),
        one(4, 3, 9, shake(Vibrato::Slight)),
    ])
}

fn muting() -> Bar {
    let mute = |m: &mut NoteMarks| m.palm_mute = true;
    let ring = |m: &mut NoteMarks| m.let_ring = true;
    bar(vec![
        one(8, 6, 3, mute),
        one(8, 6, 3, mute),
        one(8, 6, 5, mute),
        one(8, 6, 3, mute),
        one(8, 4, 5, ring),
        one(8, 3, 5, ring),
        one(8, 2, 5, ring),
        one(8, 1, 5, ring),
    ])
}

fn harmonics() -> Bar {
    let harmonic = |harmonic| move |m: &mut NoteMarks| m.harmonic = Some(harmonic);
    let fret = |value| FretNumber::new(value).expect("a fret");
    bar(vec![
        one(8, 3, 12, harmonic(Harmonic::Natural)),
        one(
            8,
            3,
            5,
            harmonic(Harmonic::Artificial {
                touch: Touch::default(),
            }),
        ),
        one(8, 3, 7, harmonic(Harmonic::Pinch)),
        one(8, 3, 5, harmonic(Harmonic::Tapped { fret: fret(17) })),
        one(8, 2, 7, harmonic(Harmonic::Semi)),
        one(8, 2, 7, harmonic(Harmonic::Feedback)),
        beat(
            4,
            vec![
                note(1, 7, harmonic(Harmonic::Natural)),
                note(2, 7, harmonic(Harmonic::Natural)),
            ],
        ),
    ])
}

fn attacks() -> Bar {
    let attack = |attack| move |m: &mut NoteMarks| m.attack = Some(attack);
    let trill = |m: &mut NoteMarks| {
        m.trill = Some(Trill {
            fret: FretNumber::new(7).expect("a fret"),
            speed: Default::default(),
        });
    };
    bar(vec![
        one(8, 1, 12, attack(Attack::Tap)),
        one(8, 6, 5, attack(Attack::Slap)),
        one(8, 4, 7, attack(Attack::Pop)),
        one(8, 6, 5, attack(Attack::Slap)),
        one(2, 2, 5, trill),
    ])
}

fn strums() -> Bar {
    let chord = || {
        vec![
            note(2, 8, |_| {}),
            note(3, 9, |_| {}),
            note(4, 9, |_| {}),
            note(5, 7, |_| {}),
        ]
    };
    let strum = |direction| move |marks: &mut crate::BeatMarks| marks.strum = Some(direction);
    let finger = |finger| move |m: &mut NoteMarks| m.right_finger = Some(finger);
    bar(vec![
        with(beat(4, chord()), strum(Strum::Down)),
        with(beat(4, chord()), strum(Strum::Up)),
        with(beat(4, chord()), |marks| {
            marks.rasgueado = Some(Rasgueado::MiiTriplet);
        }),
        one(16, 5, 7, finger(RightFinger::P)),
        one(16, 3, 7, finger(RightFinger::I)),
        one(16, 2, 8, finger(RightFinger::M)),
        one(16, 1, 7, finger(RightFinger::A)),
    ])
}

fn ghosts() -> Bar {
    let ghost = |m: &mut NoteMarks| m.ghost = true;
    let dead = Beat {
        content: BeatContent::Notes {
            first: Note::new(4, Fret::Muted),
            others: Vec::new(),
        },
        ..plain(8, 4, 0)
    };
    bar(vec![
        plain(8, 4, 7),
        dead.clone(),
        one(8, 3, 9, ghost),
        dead,
        one(8, 2, 10, ghost),
        one(8, 3, 9, |m| m.accent = Some(Accent::Normal)),
        one(4, 2, 12, |m| {
            m.ghost = true;
            m.harmonic = Some(Harmonic::Natural);
        }),
    ])
}

fn dynamics() -> Bar {
    let at = |dynamic| move |marks: &mut crate::BeatMarks| marks.dynamic = Some(dynamic);
    let swell = |shape| move |marks: &mut crate::BeatMarks| marks.hairpin = Some(shape);
    bar(vec![
        with(plain(8, 3, 5), at(Dynamic::Ppp)),
        with(plain(8, 3, 7), swell(Hairpin::Crescendo)),
        with(plain(8, 3, 9), swell(Hairpin::Crescendo)),
        with(plain(8, 3, 7), swell(Hairpin::Crescendo)),
        with(plain(8, 2, 8), at(Dynamic::Fff)),
        with(plain(8, 2, 8), swell(Hairpin::Diminuendo)),
        with(plain(8, 2, 8), swell(Hairpin::Diminuendo)),
        with(plain(8, 2, 8), at(Dynamic::Mp)),
    ])
}

fn swells() -> Bar {
    let at = |dynamic| move |marks: &mut crate::BeatMarks| marks.dynamic = Some(dynamic);
    bar(vec![
        with(plain(4, 6, 0), at(Dynamic::P)),
        with(plain(4, 1, 12), at(Dynamic::Mf)),
        with(plain(4, 6, 1), at(Dynamic::F)),
        with(plain(4, 1, 17), at(Dynamic::Ff)),
    ])
}

fn graces() -> Bar {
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

fn accents() -> Bar {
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

fn picking() -> Bar {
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

fn words() -> Bar {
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

/// A plain bar whose notes start at fret `fret`.
fn repeated(fret: u8) -> Bar {
    bar(vec![
        plain(4, 3, fret),
        plain(4, 3, fret + 2),
        plain(4, 2, fret),
        plain(4, 2, fret + 1),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bar_is_full() {
        let song = technique_song();
        let meter = TimeSignature::COMMON.length();
        for bar in &song.tracks[0].bars {
            assert_eq!(bar.voices[0].length(), meter);
        }
    }
}
