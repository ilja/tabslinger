//! Random songs full of techniques: marks stay apart and inside their rows.

use proptest::option::of;
use proptest::prelude::*;
use tabslinger_core::{
    Accent, Arpeggio, ArpeggioSpeed, Attack, Bar, Barre, BarreFret, Beat, BeatContent, BeatMarks,
    BendCurve, Duration, Dynamic, EndSign, Endings, Fret, FretNumber, GraceLength, GraceNote,
    GraceTransition, Hairpin, Harmonic, LeftFinger, MarkText, Note, NoteMarks, Ottava, PlayCount,
    Rake, RakeStrings, Rasgueado, RightFinger, SlideIn, SlideOut, Song, StartSign, StringNumber,
    Strum, Swell, Swing, Touch, TrackSound, Tremolo, Trill, Tuplet, Tuplets, Vibrato, Voice, Wah,
    WhammyCurve, new_document_song,
};
use tabslinger_engrave::{
    Bounds, DrawItem, LayoutOptions, LineRole, MarkClass, ScoreLayout, SystemLayout, TextRole,
    layout_score,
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
    let flags = proptest::collection::vec(proptest::bool::weighted(0.16), 5);
    let hands = (
        rare(vec![Accent::Normal, Accent::Heavy]),
        rare(vec![
            LeftFinger::Thumb,
            LeftFinger::Index,
            LeftFinger::Little,
        ]),
    );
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
        rare(vec![Strum::Down, Strum::Up]),
    );
    (flags, slides, sounds, hands).prop_map(|(flags, (slide_out, slide_in), sounds, hands)| {
        let (vibrato, attack, trill, harmonic, bend, right_finger, pick_scrape) = sounds;
        NoteMarks {
            legato: flags[0] && slide_out.is_none(),
            palm_mute: flags[1],
            let_ring: flags[2],
            ghost: flags[3],
            staccato: flags[4],
            accent: hands.0,
            left_finger: hands.1,
            slide_out,
            slide_in,
            vibrato,
            attack,
            trill,
            harmonic,
            bend,
            right_finger,
            pick_scrape,
        }
    })
}

fn grace_note() -> impl Strategy<Value = GraceNote> {
    (
        1u8..=6,
        0u8..=24,
        proptest::sample::select(vec![GraceLength::Sixteenth, GraceLength::SixtyFourth]),
        pick(vec![
            GraceTransition::Legato,
            GraceTransition::Slide,
            GraceTransition::Bend,
        ]),
    )
        .prop_map(|(string, fret, length, transition)| GraceNote {
            string: StringNumber::new(string).expect("a string"),
            fret: Fret::Number(fret),
            length,
            transition,
        })
}

fn barre(fret: u8, half: bool) -> Barre {
    Barre {
        fret: BarreFret::new(fret).expect("a fret"),
        half,
    }
}

fn of_rake() -> impl Strategy<Value = Option<Rake>> {
    proptest::option::weighted(
        0.2,
        (
            proptest::sample::select(vec![Strum::Down, Strum::Up]),
            1u8..=5,
        ),
    )
    .prop_map(|rake| {
        rake.map(|(direction, strings)| Rake {
            direction,
            strings: RakeStrings::new(strings).expect("a count"),
        })
    })
}

fn beat_marks() -> impl Strategy<Value = BeatMarks> {
    let played = (
        rare(vec![WhammyCurve::dip(), WhammyCurve::pre_dive_return()]),
        rare(vec![Strum::Down, Strum::Up]),
        rare(vec![Rasgueado::MiiTriplet, Rasgueado::Peami]),
        rare(vec![Tremolo::Eighth, Tremolo::ThirtySecond]),
        proptest::collection::vec(grace_note(), 0..3),
        proptest::bool::weighted(0.16),
        of_rake(),
    );
    let written = (
        rare(vec![Dynamic::Ppp, Dynamic::F, Dynamic::Fff]),
        rare(vec![Hairpin::Crescendo, Hairpin::Diminuendo]),
        proptest::bool::weighted(0.1),
        rare(vec!["C", "F#m7b5"]),
        rare(vec!["rit.", "let the strings ring out here"]),
        rare(vec![TrackSound::Clean, TrackSound::Distorted]),
    );
    let signs = (
        rare(vec![Strum::Down, Strum::Up]),
        rare(vec![barre(3, false), barre(19, true)]),
        rare(vec![
            Ottava::Up8,
            Ottava::Down8,
            Ottava::Up15,
            Ottava::Down15,
        ]),
    );
    let gestures = (
        rare(vec![Strum::Down, Strum::Up]),
        rare(vec![Swell::In, Swell::Out, Swell::Both]),
        rare(vec![Wah::Open, Wah::Closed, Wah::Off]),
        proptest::bool::ANY,
    );
    (played, written, signs, gestures).prop_map(|(played, written, signs, gestures)| {
        let (rolled, swell, wah, swell_joined) = gestures;
        let (pick_stroke, barre, octave) = signs;
        let (whammy, strum, rasgueado, tremolo, grace, grace_on_beat, rake) = played;
        let (dynamic, hairpin, fermata, chord_name, text, sound) = written;
        let strum = strum.filter(|_| rake.is_none());
        let rasgueado = rasgueado.filter(|_| rake.is_none());
        let grace = if rake.is_none() { grace } else { Vec::new() };
        let pick_stroke = pick_stroke.filter(|_| rake.is_none() && rasgueado.is_none());
        let other = strum.is_some() || rasgueado.is_some() || rake.is_some() || tremolo.is_some();
        let arpeggio = rolled
            .filter(|_| !other && pick_stroke.is_none())
            .map(|direction| Arpeggio {
                direction,
                speed: ArpeggioSpeed::ThirtySecond,
            });
        BeatMarks {
            pick_stroke,
            barre,
            octave,
            grace,
            grace_on_beat,
            whammy,
            tremolo,
            strum,
            rasgueado,
            rake,
            dynamic,
            hairpin,
            fermata,
            chord_name: chord_name.and_then(MarkText::new),
            text: text.and_then(MarkText::new),
            sound,
            arpeggio,
            swell,
            swell_joined,
            wah,
        }
    })
}

fn beat() -> impl Strategy<Value = Beat> {
    let notes = proptest::collection::btree_map(1u8..=6, (0u8..=24, note_marks()), 0..4);
    let tuplets = prop_oneof![
        6 => Just(Vec::new()),
        2 => Just(vec![Tuplet::TRIPLET]),
        1 => Just(vec![Tuplet::new(5, 3).expect("a tuplet")]),
        1 => Just(vec![Tuplet::TRIPLET, Tuplet::TRIPLET]),
    ];
    (
        proptest::sample::select(vec![1i64, 2, 4, 8, 16]),
        tuplets,
        notes,
        beat_marks(),
    )
        .prop_map(|(denominator, tuplets, notes, marks)| {
            let mut notes = notes.into_iter().map(|(string, (fret, marks))| {
                let mut note = Note::new(string, Fret::Number(fret));
                note.marks = marks;
                if string >= NoteMarks::FIRST_WOUND_STRING && marks.pick_scrape.is_some() {
                    note.fret = Fret::Muted;
                    note.marks = NoteMarks {
                        legato: false,
                        vibrato: None,
                        trill: None,
                        harmonic: None,
                        bend: None,
                        slide_in: None,
                        slide_out: None,
                        attack: None,
                        palm_mute: false,
                        ..marks
                    };
                } else {
                    note.marks.pick_scrape = None;
                }
                note
            });
            let content = notes
                .next()
                .map_or(BeatContent::Rest, |first| BeatContent::Notes {
                    first,
                    others: notes.collect(),
                });
            let mut duration = Duration::plain(denominator);
            duration.tuplets = Tuplets::new(tuplets).unwrap_or(Tuplets::NONE);
            Beat {
                duration,
                content,
                marks,
            }
        })
}

/// The repeat signs of one bar: a start, a play count and the ending numbers.
fn repeats() -> impl Strategy<Value = (bool, Option<u8>, Vec<u8>)> {
    (
        proptest::bool::weighted(0.2),
        rare(vec![2u8, 5]),
        prop_oneof![4 => Just(Vec::new()), 1 => Just(vec![1u8, 2, 3]), 1 => Just(vec![4u8])],
    )
}

/// Segno or Coda, a jump word and the swing of one bar.
fn course() -> impl Strategy<Value = (Option<StartSign>, Option<EndSign>, Swing)> {
    (
        rare(vec![StartSign::Segno, StartSign::Coda]),
        rare(vec![EndSign::ToCoda, EndSign::Fine, EndSign::DsAlCoda]),
        proptest::sample::select(Swing::ALL.to_vec()),
    )
}

fn song() -> impl Strategy<Value = Song> {
    // Mostly one voice, sometimes up to four that share the bar.
    let voices = prop_oneof![
        3 => proptest::collection::vec(proptest::collection::vec(beat(), 0..7), 1),
        2 => proptest::collection::vec(proptest::collection::vec(beat(), 0..6), 2),
        1 => proptest::collection::vec(proptest::collection::vec(beat(), 0..4), 3..=4),
    ];
    let bar = (
        voices,
        pick(vec!["Verse", "A rather long section name"]),
        90u16..93,
        repeats(),
        course(),
    );
    proptest::collection::vec(bar, 1..8).prop_map(|bars| {
        let mut song = new_document_song();
        let master = song.bars[0].clone();
        song.bars = bars
            .iter()
            .map(|(_, section, tempo, (start, plays, ending), course)| {
                let mut master = master.clone();
                master.section = section.map(String::from);
                master.tempo_bpm = *tempo;
                master.repeat_start = *start;
                master.repeat_end = plays.and_then(PlayCount::new);
                master.ending = Endings::new(ending.iter().copied()).expect("ending numbers");
                (master.start_sign, master.end_sign, master.swing) = *course;
                master
            })
            .collect();
        song.voices_enabled = true;
        song.tracks[0].bars = bars
            .into_iter()
            .map(|(voices, ..)| Bar {
                voices: voices.into_iter().map(|beats| Voice { beats }).collect(),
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

/// The parentheses of two voices' interleaved chords reach into each other's boxes.
/// `check_voices` holds them apart from the heads.
fn boxes_of_voices(system: &SystemLayout, a: MarkClass, b: MarkClass) -> bool {
    use MarkClass::{Parentheses, Tremolo};
    let shared = || system.items.iter().any(|item| item.voice() > Some(0));
    let parentheses_by_strokes = matches!((a, b), (Parentheses, Tremolo) | (Tremolo, Parentheses));
    ((a == Parentheses && b == Parentheses) || parentheses_by_strokes) && shared()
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
            let crossing = boxes_of_voices(system, mark.class, other.class);
            prop_assert!(
                crossing || !meet(bounds, other.bounds),
                "{mark:?} meets {other:?}"
            );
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

/// The x's of a rake, on the tab and the staff, stay clear of every number, head, accidental,
/// stem and beam.
fn check_rakes(system: &SystemLayout) -> Result<(), TestCaseError> {
    let cross = |item: &DrawItem| -> Option<Bounds> {
        match item {
            DrawItem::Text {
                role: TextRole::Fret,
                value,
                size,
                ..
            } if value == "x" && *size < 1.5 => word_box(item).map(|(bounds, _)| bounds),
            DrawItem::Glyph {
                origin,
                codepoint: '\u{E0A9}',
                em,
                ..
            } if *em < 3.0 => Some(Bounds {
                at: tabslinger_engrave::Point {
                    x: origin.x,
                    y: origin.y - 0.3,
                },
                width: 0.76,
                height: 0.6,
            }),
            _ => None,
        }
    };
    for (index, item) in system.items.iter().enumerate() {
        let Some(bounds) = cross(item) else {
            continue;
        };
        for (other_index, other) in system.items.iter().enumerate() {
            if index == other_index {
                continue;
            }
            let number = match other {
                DrawItem::Text {
                    role: TextRole::Fret,
                    ..
                } => word_box(other).is_some_and(|(other, _)| meet(bounds, other)),
                _ => false,
            };
            let full = sign_box(other).is_some_and(|(other, _)| meet(bounds, other));
            let small_head = cross(other).is_some_and(|other| meet(bounds, other));
            let stroke = matches!(item, DrawItem::Glyph { .. })
                && matches!(other, DrawItem::Line { .. } | DrawItem::Beam { .. })
                && covers(bounds, other);
            prop_assert!(
                !(number || full || small_head || stroke),
                "{item:?} meets {other:?}"
            );
        }
    }
    Ok(())
}

/// Marks that stand by their notes, among the noteheads and stems.
fn by_its_notes(class: MarkClass) -> bool {
    matches!(
        class,
        MarkClass::Grace
            | MarkClass::GraceTab
            | MarkClass::Articulation
            | MarkClass::Parentheses
            | MarkClass::LeftFinger
            | MarkClass::Tremolo
    )
}

/// Whether `bounds` covers a part of a notehead, a stem or a beam.
fn covers(bounds: Bounds, item: &DrawItem) -> bool {
    match item {
        DrawItem::Glyph {
            origin,
            codepoint: '\u{E0A2}'..='\u{E0DB}',
            em,
            ..
        } => meet(
            bounds,
            Bounds {
                at: tabslinger_engrave::Point {
                    x: origin.x,
                    y: origin.y - em / 8.0,
                },
                width: em / 4.0,
                height: em / 4.0,
            },
        ),
        DrawItem::Line {
            from,
            to,
            role: LineRole::Stem,
            ..
        } => meet(
            bounds,
            Bounds {
                at: tabslinger_engrave::Point {
                    x: from.x - 0.05,
                    y: from.y.min(to.y),
                },
                width: 0.1,
                height: (to.y - from.y).abs(),
            },
        ),
        DrawItem::Beam { corners, .. } => {
            let [top_left, top_right, _, bottom_left] = corners;
            let thickness = bottom_left.y - top_left.y;
            let from = bounds.at.x.max(top_left.x);
            let to = (bounds.at.x + bounds.width).min(top_right.x);
            (0..)
                .map(|step| from + 0.1 * f64::from(step))
                .take_while(|&x| x < to)
                .any(|x| {
                    let share = (x - top_left.x) / (top_right.x - top_left.x);
                    let top = top_left.y + (top_right.y - top_left.y) * share;
                    bounds.at.y + TOUCH < top + thickness
                        && top + TOUCH < bounds.at.y + bounds.height
                })
        }
        _ => false,
    }
}

fn check_ink(system: &SystemLayout) -> Result<(), TestCaseError> {
    for mark in system.marks.iter().filter(|mark| !by_its_notes(mark.class)) {
        if let Some(item) = system.items.iter().find(|item| covers(mark.bounds, item)) {
            prop_assert!(false, "{mark:?} covers {item:?}");
        }
    }
    Ok(())
}

/// The box of a full-size notehead, rest or accidental, and what it is.
fn sign_box(item: &DrawItem) -> Option<(Bounds, Sign)> {
    let DrawItem::Glyph {
        origin,
        codepoint,
        em,
        address,
    } = item
    else {
        return None;
    };
    if (*em - 4.0).abs() > TOUCH {
        return None;
    }
    let (kind, width, above, below): (fn(Beat3) -> Sign, f64, f64, f64) = match codepoint {
        '\u{E0A2}' => (Sign::Head, 1.68, 0.45, 0.45),
        '\u{E0A3}' | '\u{E0A4}' => (Sign::Head, 1.18, 0.45, 0.45),
        '\u{E260}'..='\u{E264}' => (Sign::Accidental, 0.6, 0.6, 0.6),
        '\u{E0F5}' | '\u{E0F6}' => (Sign::Parenthesis, 0.3, 0.6, 0.6),
        // A whole rest hangs under its line, a half rest sits on it.
        '\u{E4E3}' => (Sign::Rest, 1.1, 0.0, 0.5),
        '\u{E4E4}' => (Sign::Rest, 1.1, 0.5, 0.0),
        '\u{E4E5}'..='\u{E4EA}' => (Sign::Rest, 0.9, 0.3, 0.3),
        _ => return None,
    };
    let voice = address.map(|address| (address.voice, address.bar, address.beat))?;
    let bounds = Bounds {
        at: tabslinger_engrave::Point {
            x: origin.x,
            y: origin.y - above,
        },
        width,
        height: above + below,
    };
    Some((bounds, kind(voice)))
}

/// Voice, bar and beat.
type Beat3 = (usize, usize, usize);

#[derive(Clone, Copy, Debug)]
enum Sign {
    Head(Beat3),
    Accidental(#[expect(dead_code, reason = "shown when the test fails")] Beat3),
    Rest(#[expect(dead_code, reason = "shown when the test fails")] Beat3),
    Parenthesis(Beat3),
}

/// Heads of one kind in one place are one head; chord seconds share a stem's width.
fn one_head(a: Bounds, b: Bounds) -> bool {
    (a.at.x - b.at.x).abs() < TOUCH && (a.at.y - b.at.y).abs() < TOUCH
}

/// Noteheads, rests and accidentals of all voices stay apart.
fn check_voices(system: &SystemLayout) -> Result<(), TestCaseError> {
    let signs: Vec<(Bounds, Sign)> = system.items.iter().filter_map(sign_box).collect();
    for (index, &(bounds, sign)) in signs.iter().enumerate() {
        for &(other, other_sign) in &signs[index + 1..] {
            let allowed = match (sign, other_sign) {
                // The parentheses of a chord's heads stand in one column.
                (Sign::Parenthesis(_), Sign::Parenthesis(_)) => true,
                // A dense cluster within one chord is not what this checks.
                (Sign::Head(a), Sign::Head(b) | Sign::Parenthesis(b)) if a == b => true,
                (Sign::Parenthesis(a), Sign::Head(b)) if a == b => true,
                (Sign::Head(_), Sign::Head(_)) => {
                    let inset = Bounds {
                        at: tabslinger_engrave::Point {
                            x: bounds.at.x + 0.14,
                            y: bounds.at.y,
                        },
                        width: bounds.width - 0.28,
                        ..bounds
                    };
                    one_head(bounds, other) || !meet(inset, other)
                }
                // Rests of the beats of one voice stand in their own columns.
                _ => !meet(bounds, other),
            };
            prop_assert!(
                allowed,
                "{sign:?} at {bounds:?} meets {other_sign:?} at {other:?}"
            );
        }
    }
    let numbers: Vec<(Bounds, &str)> = system
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                DrawItem::Text {
                    role: TextRole::Fret,
                    size,
                    ..
                } if *size > 1.5
            )
        })
        .filter_map(word_box)
        .collect();
    for (index, (bounds, value)) in numbers.iter().enumerate() {
        for (other, other_value) in &numbers[index + 1..] {
            prop_assert!(
                !meet(*bounds, *other),
                "fret {value} at {bounds:?} meets {other_value} at {other:?}"
            );
        }
    }
    Ok(())
}

fn check_all(song: &Song) -> Result<(), TestCaseError> {
    let layout = layout_score(song, LayoutOptions::default());
    for system in &layout.systems {
        check_marks(&layout, system)?;
        check_words(system)?;
        check_voices(system)?;
        check_ink(system)?;
        check_rakes(system)?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn marks_never_meet_and_never_leave_their_row(song in song()) {
        check_all(&song)?;
    }
}

/// A beat of one note.
fn single(
    denominator: i64,
    string: u8,
    fret: u8,
    harmonic: Option<Harmonic>,
    tremolo: Option<Tremolo>,
) -> Beat {
    let mut note = Note::new(string, Fret::Number(fret));
    note.marks.harmonic = harmonic;
    let mut beat = Beat::rest(Duration::plain(denominator));
    beat.content = BeatContent::Notes {
        first: note,
        others: Vec::new(),
    };
    beat.marks.tremolo = tremolo;
    beat
}

/// A song of one bar of these voices, the first one first.
fn stays_apart(voices: Vec<Vec<Beat>>) {
    let mut song = new_document_song();
    song.voices_enabled = true;
    song.tracks[0].bars[0].voices = voices.into_iter().map(|beats| Voice { beats }).collect();
    song.bars.truncate(1);
    song.tracks[0].bars.truncate(1);
    check_all(&song).unwrap();
}

/// The width of a one-bar song of these voices; its only system is not stretched.
fn natural_width(voices: Vec<Vec<Beat>>) -> f64 {
    let mut song = new_document_song();
    song.voices_enabled = true;
    song.bars.truncate(1);
    song.tracks[0].bars.truncate(1);
    song.tracks[0].bars[0].voices = voices.into_iter().map(|beats| Voice { beats }).collect();
    layout_score(&song, LayoutOptions::default()).systems[0].width
}

/// The marks of one bar in voices 1 and 3, whose stems point the same way.
fn marks_stay_apart(first: Vec<Beat>, third: Vec<Beat>) {
    stays_apart(vec![first, Vec::new(), third]);
}

#[test]
fn tremolo_strokes_of_two_voices_stay_apart() {
    let natural = Some(Harmonic::Natural);
    marks_stay_apart(
        vec![single(2, 4, 10, natural, Some(Tremolo::ThirtySecond))],
        vec![
            single(8, 5, 0, natural, Some(Tremolo::Eighth)),
            single(8, 1, 8, None, None),
        ],
    );
}

#[test]
fn the_fingering_of_the_next_beat_clears_the_strokes_of_a_voice_that_stands_aside() {
    let mut fingered = single(2, 3, 10, None, None);
    let BeatContent::Notes { first, .. } = &mut fingered.content else {
        unreachable!("a note")
    };
    first.marks.left_finger = Some(LeftFinger::Little);
    marks_stay_apart(
        vec![single(8, 1, 0, None, None), fingered],
        vec![single(2, 2, 0, None, Some(Tremolo::Eighth))],
    );
}

/// A note with `marks` applied.
fn marked(string: u8, fret: u8, marks: impl FnOnce(&mut NoteMarks)) -> Note {
    let mut note = Note::new(string, Fret::Number(fret));
    marks(&mut note.marks);
    note
}

/// A beat of these notes, or a rest without any.
fn chord(denominator: i64, notes: Vec<Note>) -> Beat {
    let mut beat = Beat::rest(Duration::plain(denominator));
    let mut notes = notes.into_iter();
    if let Some(first) = notes.next() {
        beat.content = BeatContent::Notes {
            first,
            others: notes.collect(),
        };
    }
    beat
}

fn with_marks(mut beat: Beat, marks: impl FnOnce(&mut BeatMarks)) -> Beat {
    marks(&mut beat.marks);
    beat
}

fn picked(beat: Beat, tremolo: Tremolo) -> Beat {
    with_marks(beat, |marks| marks.tremolo = Some(tremolo))
}

fn plain(string: u8, fret: u8) -> Note {
    Note::new(string, Fret::Number(fret))
}

fn ghost(string: u8, fret: u8) -> Note {
    marked(string, fret, |marks| marks.ghost = true)
}

fn accented(string: u8, fret: u8) -> Note {
    marked(string, fret, |marks| marks.accent = Some(Accent::Normal))
}

#[test]
fn strokes_on_two_stems_keep_their_full_width_apart() {
    let mut scrape = marked(4, 0, |marks| marks.pick_scrape = Some(Strum::Down));
    scrape.fret = Fret::Muted;
    stays_apart(vec![
        vec![picked(chord(2, vec![scrape]), Tremolo::Eighth)],
        vec![picked(chord(2, vec![ghost(1, 0)]), Tremolo::Eighth)],
    ]);
}

#[test]
fn the_strokes_of_whole_notes_of_two_voices_stay_apart() {
    stays_apart(vec![
        vec![picked(chord(1, vec![plain(5, 0)]), Tremolo::Eighth)],
        vec![picked(chord(1, vec![plain(5, 13)]), Tremolo::ThirtySecond)],
    ]);
}

#[test]
fn the_strokes_of_a_whole_chord_stand_opposite_its_accent() {
    let notes = vec![accented(2, 0), plain(5, 0)];
    stays_apart(vec![vec![picked(chord(1, notes), Tremolo::Eighth)]]);
}

#[test]
fn ghost_heads_of_two_shapes_on_one_line_share_their_parentheses() {
    let harmonic = marked(5, 14, |marks| {
        marks.ghost = true;
        marks.harmonic = Some(Harmonic::Natural);
    });
    stays_apart(vec![vec![chord(
        2,
        vec![plain(3, 2), harmonic, ghost(6, 19)],
    )]]);
}

#[test]
fn the_parentheses_of_one_voice_clear_the_heads_of_another() {
    let harmonic = marked(1, 2, |marks| {
        marks.ghost = true;
        marks.harmonic = Some(Harmonic::Natural);
    });
    stays_apart(vec![
        vec![chord(2, vec![harmonic, plain(4, 13)])],
        vec![chord(1, vec![plain(2, 3), ghost(3, 0)])],
    ]);
}

#[test]
fn a_rest_clears_the_highest_notes_however_far_they_are() {
    let rest = with_marks(chord(2, Vec::new()), |marks| {
        marks.octave = Some(Ottava::Down15);
    });
    stays_apart(vec![
        vec![rest],
        vec![chord(2, vec![plain(1, 17), ghost(3, 10), plain(4, 0)])],
        vec![chord(4, Vec::new())],
    ]);
}

#[test]
fn an_accent_clears_the_accent_of_another_voice_however_tall_its_signs() {
    let low = with_marks(chord(1, vec![accented(1, 10)]), |marks| {
        marks.octave = Some(Ottava::Down15);
    });
    let dotted = marked(1, 13, |marks| marks.staccato = true);
    stays_apart(vec![
        Vec::new(),
        vec![chord(1, Vec::new()), low],
        Vec::new(),
        vec![
            chord(1, Vec::new()),
            chord(1, vec![dotted, accented(3, 14)]),
        ],
    ]);
}

/// A quarter of five in the time of three.
fn quintuplet(note: Note) -> Beat {
    let mut beat = chord(4, vec![note]);
    beat.duration.tuplets = Tuplets::new([Tuplet::new(5, 3).expect("a tuplet")]).expect("one");
    beat
}

#[test]
fn the_bracket_of_a_short_tuplet_stays_inside_the_last_bar_of_a_row() {
    let grace = |fret, transition| GraceNote {
        string: StringNumber::new(1).expect("a string"),
        fret: Fret::Number(fret),
        length: GraceLength::Sixteenth,
        transition,
    };
    let thumb = marked(3, 0, |marks| marks.left_finger = Some(LeftFinger::Thumb));
    stays_apart(vec![
        vec![
            chord(1, Vec::new()),
            with_marks(quintuplet(ghost(4, 0)), |marks| {
                marks.octave = Some(Ottava::Up8);
            }),
        ],
        vec![
            with_marks(chord(1, Vec::new()), |marks| {
                marks.grace = vec![grace(0, None)];
            }),
            with_marks(quintuplet(thumb), |marks| {
                marks.grace = vec![grace(9, Some(GraceTransition::Slide))];
                marks.strum = Some(Strum::Down);
            }),
        ],
        vec![with_marks(chord(1, vec![plain(1, 0)]), |marks| {
            marks.grace = vec![grace(9, None), grace(11, Some(GraceTransition::Legato))];
            marks.arpeggio = Some(Arpeggio {
                direction: Strum::Down,
                speed: ArpeggioSpeed::ThirtySecond,
            });
        })],
    ]);
}

#[test]
fn a_rest_clears_the_parentheses_of_another_voice() {
    let low = with_marks(chord(1, vec![ghost(2, 1)]), |marks| {
        marks.octave = Some(Ottava::Up15);
    });
    let mut scrape = marked(5, 0, |marks| marks.pick_scrape = Some(Strum::Down));
    scrape.fret = Fret::Muted;
    stays_apart(vec![
        vec![chord(1, vec![ghost(1, 0), plain(4, 0)])],
        vec![low],
        vec![chord(2, vec![ghost(3, 20), plain(4, 0), scrape])],
        vec![chord(16, Vec::new())],
    ]);
}

#[test]
fn the_strokes_of_a_muted_scrape_clear_those_of_a_ghost_note() {
    let mut scrape = marked(4, 0, |marks| marks.pick_scrape = Some(Strum::Down));
    scrape.fret = Fret::Muted;
    stays_apart(vec![
        vec![picked(chord(2, vec![scrape]), Tremolo::ThirtySecond)],
        vec![picked(chord(8, vec![ghost(2, 0)]), Tremolo::Eighth)],
    ]);
}

#[test]
fn a_head_of_another_voice_stops_short_of_a_parenthesis() {
    let high = with_marks(chord(2, vec![ghost(2, 1), plain(4, 8)]), |marks| {
        marks.octave = Some(Ottava::Up8);
    });
    let mut scrape = marked(4, 0, |marks| marks.pick_scrape = Some(Strum::Down));
    scrape.fret = Fret::Muted;
    stays_apart(vec![vec![high], vec![chord(1, vec![plain(3, 8), scrape])]]);
}

#[test]
fn two_ghost_notes_a_step_apart_need_little_more_room_than_two_plain_ones() {
    let bar = |note: Note| vec![chord(4, vec![note]); 4];
    let usual = natural_width(vec![bar(plain(1, 0)), bar(plain(2, 3))]);
    let ghosts = natural_width(vec![bar(ghost(1, 0)), bar(ghost(2, 3))]);
    assert!(ghosts < usual * 1.12, "{ghosts} against {usual}");
}
