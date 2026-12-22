//! The words and signs of one beat: harmonic and attack letters, trills, rasgueado, dynamics
//! and picking fingers.

use tabslinger_core::{Attack, Dynamic, Harmonic, Rasgueado, RightFinger, TrackSound};

use crate::bravura;
use crate::draw_item::{DrawItem, Point, TextRole};
use crate::ink::glyph_bounds;
use crate::stacking::{Mark, MarkClass};
use crate::techniques::{Ink, PlacedBeat, System, text};
use crate::text_width::text_width;

const WORD_SIZE: f64 = 1.2;
const LETTER_SIZE: f64 = 1.25;
const FINGER_SIZE: f64 = 1.35;
/// Height of the box of a line of words, and its baseline above the box's bottom.
const WORD_BOX: f64 = 1.2;
const WORD_DESCENT: f64 = 0.25;
/// Height of a dynamic's box, and its baseline below the box's top.
pub(crate) const DYNAMIC_BOX: f64 = 2.4;
const DYNAMIC_BASELINE: f64 = 1.78;
const TRILL_SIGN: char = '\u{E566}';
const TRILL_WAVE: char = '\u{EAA4}';
/// Advance of one piece of the trill's wavy line.
const TRILL_ADVANCE: f64 = 0.948;
/// Room a word keeps free after its end.
const WORD_GAP: f64 = 0.5;

pub(crate) fn draw(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    harmonic(system, beat, ink);
    attack(system, beat, ink);
    trill(system, beat, ink);
    if let Some(pattern) = beat.data.marks.rasgueado {
        let words = format!("rasg. {}", pattern_name(pattern));
        ink.marks.push(words_mark(
            system,
            beat,
            MarkClass::Rasgueado,
            words,
            (TextRole::Italic, WORD_SIZE),
        ));
    }
    if let Some(dynamic) = beat.data.marks.dynamic {
        ink.marks.push(dynamic_mark(system, beat, dynamic));
    }
    fingers(system, beat, ink);
    sound(system, beat, ink);
}

/// "clean" or "dist." over the tab, once for an instant: of two voices the lower one's.
fn sound(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let Some(sound) = beat.data.marks.sound else {
        return;
    };
    let voices = &system.bars[beat.bar].voices;
    let pos = voices[beat.voice].starts()[beat.beat];
    let said_below = voices[..beat.voice].iter().any(|voice| {
        voice
            .beat_at(pos)
            .is_some_and(|other| voice.beats[other].marks.sound.is_some())
    });
    if said_below {
        return;
    }
    let words = match sound {
        TrackSound::Clean => "clean",
        TrackSound::Distorted => "dist.",
    };
    let (role, size) = (TextRole::BoldItalic, WORD_SIZE);
    let width = text_width(role, words, size);
    // Where "P.M." starts too, at the left of the fret number.
    let left = system.fit(beat.x - 1.0, width + WORD_GAP);
    let address = Some(beat.address());
    ink.marks.push(Mark {
        class: MarkClass::Sound,
        left,
        right: left + width + WORD_GAP,
        height: WORD_BOX,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            vec![DrawItem::Text {
                at: Point {
                    x: left,
                    y: bottom - WORD_DESCENT,
                },
                role,
                value: words.to_string(),
                size,
                address,
            }]
        }),
    });
}

/// One line of words centred on the beat.
fn words_mark(
    system: &System<'_>,
    beat: &PlacedBeat<'_>,
    class: MarkClass,
    words: String,
    (role, size): (TextRole, f64),
) -> Mark {
    let width = text_width(role, &words, size);
    let left = system.fit(beat.x - width / 2.0, width);
    let address = beat
        .notes()
        .first()
        .and_then(|note| beat.note_address(note.string));
    Mark {
        class,
        left,
        right: left + width,
        height: WORD_BOX,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            vec![text(
                left + width / 2.0,
                bottom - WORD_DESCENT,
                role,
                &words,
                size,
                address,
            )]
        }),
    }
}

/// The labels of a beat's notes, each once, from the highest string down.
fn joined(mut labels: Vec<&'static str>) -> Option<String> {
    labels.dedup();
    (!labels.is_empty()).then(|| labels.join(" "))
}

fn harmonic(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let labels = beat
        .notes()
        .iter()
        .filter_map(|note| note.marks.harmonic)
        .map(|harmonic| match harmonic {
            Harmonic::Natural => "N.H.",
            Harmonic::Artificial { .. } => "A.H.",
            Harmonic::Pinch => "P.H.",
            Harmonic::Tapped { .. } => "T.H.",
            Harmonic::Semi => "S.H.",
            Harmonic::Feedback => "Fdbk.",
        })
        .collect();
    if let Some(words) = joined(labels) {
        ink.marks.push(words_mark(
            system,
            beat,
            MarkClass::Harmonic,
            words,
            (TextRole::Italic, WORD_SIZE),
        ));
    }
}

fn attack(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let labels = beat
        .notes()
        .iter()
        .filter_map(|note| note.marks.attack)
        .map(|attack| match attack {
            Attack::Tap => "T",
            Attack::Slap => "S",
            Attack::Pop => "P",
        })
        .collect();
    if let Some(words) = joined(labels) {
        ink.marks.push(words_mark(
            system,
            beat,
            MarkClass::Attack,
            words,
            (TextRole::Label, LETTER_SIZE),
        ));
    }
}

/// "tr" over the staff with a wavy line to the end of the note.
fn trill(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let Some(note) = beat
        .notes()
        .into_iter()
        .find(|note| note.marks.trill.is_some())
    else {
        return;
    };
    let sign = glyph_bounds(Point { x: 0.0, y: 0.0 }, TRILL_SIGN, bravura::EM)
        .expect("the trill sign has a box");
    let waves = (((beat.end - 0.5 - beat.x - 1.2) / TRILL_ADVANCE).floor()).max(2.0);
    let width = sign.width + 0.2 + waves * TRILL_ADVANCE;
    let left = system.fit(beat.x - 0.8, width);
    let address = beat.note_address(note.string);
    ink.marks.push(Mark {
        class: MarkClass::Trill,
        left,
        right: left + width,
        height: sign.height,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |bottom| {
            let glyph = |x, y, codepoint| DrawItem::Glyph {
                origin: Point { x, y },
                codepoint,
                em: bravura::EM,
                address,
            };
            let mut items = vec![glyph(left, bottom - 0.04, TRILL_SIGN)];
            items.extend((0..waves as u32).map(|index| {
                glyph(
                    left + sign.width + 0.3 + f64::from(index) * TRILL_ADVANCE,
                    bottom - 0.04,
                    TRILL_WAVE,
                )
            }));
            items
        }),
    });
}

fn pattern_name(pattern: Rasgueado) -> &'static str {
    match pattern {
        Rasgueado::Ii => "ii",
        Rasgueado::Mi => "mi",
        Rasgueado::MiiTriplet => "mii\u{B3}",
        Rasgueado::MiiAnapaest => "mii",
        Rasgueado::PmpTriplet => "pmp\u{B3}",
        Rasgueado::PmpAnapaest => "pmp",
        Rasgueado::PeiTriplet => "pei\u{B3}",
        Rasgueado::PeiAnapaest => "pei",
        Rasgueado::PaiTriplet => "pai\u{B3}",
        Rasgueado::PaiAnapaest => "pai",
        Rasgueado::AmiTriplet => "ami\u{B3}",
        Rasgueado::AmiAnapaest => "ami",
        Rasgueado::Ppp => "ppp",
        Rasgueado::Amii => "amii",
        Rasgueado::Amip => "amip",
        Rasgueado::Eami => "eami",
        Rasgueado::Eamii => "eamii",
        Rasgueado::Peami => "peami",
    }
}

pub(crate) fn dynamic_glyph(dynamic: Dynamic) -> char {
    match dynamic {
        Dynamic::Ppp => '\u{E52A}',
        Dynamic::Pp => '\u{E52B}',
        Dynamic::P => '\u{E520}',
        Dynamic::Mp => '\u{E52C}',
        Dynamic::Mf => '\u{E52D}',
        Dynamic::F => '\u{E522}',
        Dynamic::Ff => '\u{E52F}',
        Dynamic::Fff => '\u{E530}',
    }
}

/// The ink width of a dynamic.
pub(crate) fn dynamic_width(dynamic: Dynamic) -> f64 {
    glyph_bounds(
        Point { x: 0.0, y: 0.0 },
        dynamic_glyph(dynamic),
        bravura::EM,
    )
    .expect("dynamics have boxes")
    .width
}

fn dynamic_mark(system: &System<'_>, beat: &PlacedBeat<'_>, dynamic: Dynamic) -> Mark {
    let codepoint = dynamic_glyph(dynamic);
    let ink = glyph_bounds(Point { x: 0.0, y: 0.0 }, codepoint, bravura::EM)
        .expect("dynamics have boxes");
    let left = system.fit(beat.x - ink.width / 2.0, ink.width);
    let pen = left - ink.at.x;
    let address = Some(beat.address());
    Mark {
        class: MarkClass::Dynamic,
        left,
        right: left + ink.width,
        height: DYNAMIC_BOX,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |top| {
            vec![DrawItem::Glyph {
                origin: Point {
                    x: pen,
                    y: top + DYNAMIC_BASELINE,
                },
                codepoint,
                em: bravura::EM,
                address,
            }]
        }),
    }
}

/// The picking fingers of a beat in a column below the tab, the highest string on top.
fn fingers(system: &System<'_>, beat: &PlacedBeat<'_>, ink: &mut Ink) {
    let letters: Vec<(u8, &'static str)> = beat
        .notes()
        .iter()
        .filter_map(|note| {
            let letter = match note.marks.right_finger? {
                RightFinger::P => "p",
                RightFinger::I => "i",
                RightFinger::M => "m",
                RightFinger::A => "a",
                RightFinger::C => "c",
            };
            Some((note.string, letter))
        })
        .collect();
    if letters.is_empty() {
        return;
    }
    let width = 1.0;
    let left = system.fit(beat.x - width / 2.0, width);
    let address = beat.address();
    let height = WORD_BOX * letters.len() as f64;
    ink.marks.push(Mark {
        class: MarkClass::Finger,
        left,
        right: left + width,
        height,
        bar: beat.bar,
        beat: beat.beat,
        draw: Box::new(move |top| {
            letters
                .into_iter()
                .enumerate()
                .map(|(index, (string, letter))| {
                    let baseline = top + WORD_BOX * (index + 1) as f64 - WORD_DESCENT - 0.05;
                    text(
                        left + width / 2.0,
                        baseline,
                        TextRole::Italic,
                        letter,
                        FINGER_SIZE,
                        Some(tabslinger_core::Address {
                            string: Some(string),
                            ..address
                        }),
                    )
                })
                .collect()
        }),
    });
}
