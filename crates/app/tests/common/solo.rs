//! The song the release test must save, written out by hand: it is not derived from the app.

use tabslinger_core::{
    Bar, Beat, BeatContent, BeatMarks, BendCurve, CurvePoint, Duration, Endings, Fret, Key,
    MasterBar, Note, NoteMarks, SlideOut, Song, TimeSignature, Track, Tuplet, Tuplets, Voice,
    tuning_preset,
};

pub fn expected_song() -> Song {
    let master = MasterBar {
        meter: TimeSignature::new(4, 4).expect("4/4"),
        key: Key::C_MAJOR,
        tempo_bpm: 120,
        section: None,
        repeat_start: false,
        repeat_end: None,
        ending: Endings::default(),
        swing: Default::default(),
        start_sign: None,
        end_sign: None,
    };
    let bars = solo_bars();
    Song {
        title: String::new(),
        subtitle: String::new(),
        artist: String::new(),
        voices_enabled: false,
        bars: vec![master; bars.len()],
        tracks: vec![Track {
            name: "Guitar".into(),
            instrument: String::new(),
            tuning: tuning_preset("drop_d").expect("Drop D"),
            capo: 0,
            mix: Default::default(),
            bars,
        }],
    }
}

fn solo_bars() -> Vec<Bar> {
    let bend = BendCurve::new(&[point(0, 0), point(6, 4), point(12, 4)]).expect("a bend");
    let bent = NoteMarks {
        bend: Some(bend),
        ..NoteMarks::NONE
    };
    let slid = NoteMarks {
        slide_out: Some(SlideOut::Shift),
        ..NoteMarks::NONE
    };
    let legato = NoteMarks {
        legato: true,
        ..NoteMarks::NONE
    };
    let triplet = Duration {
        tuplets: Tuplets::new([Tuplet::TRIPLET]).expect("a triplet"),
        ..Duration::plain(8)
    };
    let mut bars = vec![
        // The chord and a rest.
        bar(vec![
            notes(2, &[note(6, 0), note(5, 0), note(4, 0)]),
            Beat::rest(Duration::plain(4)),
            notes(4, &[note(3, 7)]),
        ]),
        // The bend, under the note the user typed, and the slide.
        bar(vec![
            notes(2, &[marked(3, 9, bent), note(1, 3)]),
            notes(4, &[marked(3, 7, slid)]),
            notes(4, &[note(3, 9)]),
        ]),
        // The hammer-on, the triplet and the first half of the tied note.
        bar(vec![
            notes(4, &[marked(2, 5, legato)]),
            notes(4, &[note(2, 8)]),
            beat(triplet, &[note(3, 7)]),
            beat(triplet, &[note(3, 9)]),
            beat(triplet, &[note(3, 7)]),
            notes(4, &[note(2, 8)]),
        ]),
        bar(vec![
            notes(
                4,
                &[Note {
                    tied: true,
                    ..note(2, 8)
                }],
            ),
            notes(2, &[note(1, 5)]),
            Beat::rest(Duration::plain(4)),
        ]),
    ];
    let plain = || bar(vec![notes(2, &[note(4, 7)]), notes(2, &[note(4, 5)])]);
    bars.resize_with(16, plain);
    // Bar 10: the agent's fix, then the user's note on its first beat.
    bars[9] = bar(vec![
        notes(2, &[note(4, 7), note(1, 2)]),
        notes(2, &[note(4, 5)]),
    ]);
    bars[15].voices[0].beats[1].marks.fermata = true;
    bars
}

fn point(time: u8, quarter_tones: i8) -> CurvePoint {
    CurvePoint {
        time,
        quarter_tones,
    }
}

fn note(string: u8, fret: u8) -> Note {
    Note::new(string, Fret::Number(fret))
}

fn marked(string: u8, fret: u8, marks: NoteMarks) -> Note {
    Note {
        marks,
        ..note(string, fret)
    }
}

/// A beat of one `1/denominator`.
fn notes(denominator: i64, notes: &[Note]) -> Beat {
    beat(Duration::plain(denominator), notes)
}

fn beat(duration: Duration, notes: &[Note]) -> Beat {
    let (&first, others) = notes.split_first().expect("a note");
    Beat {
        duration,
        content: BeatContent::Notes {
            first,
            others: others.to_vec(),
        },
        marks: BeatMarks::default(),
    }
}

fn bar(beats: Vec<Beat>) -> Bar {
    Bar {
        voices: vec![Voice { beats }],
    }
}
