use tabslinger_core::{
    Attack, Bar, Beat, BeatContent, BeatMarks, BendCurve, Duration, Dynamic, Fret, FretNumber,
    Hairpin, Harmonic, Note, NoteMarks, Rasgueado, RightFinger, SlideIn, SlideOut, Strum,
    TrackSound, Trill, Vibrato, Voice, WhammyCurve,
};

use crate::{DrawItem, LayoutOptions, MarkClass, ScoreLayout, TextRole, layout_score};

/// Quarter notes on string 3, frets 5, 7, 9 and 7, with marks set by beat index.
fn bar(mark: impl Fn(usize, &mut NoteMarks, &mut BeatMarks)) -> Bar {
    let beats = [5, 7, 9, 7]
        .into_iter()
        .enumerate()
        .map(|(index, fret)| {
            let mut note = Note::new(3, Fret::Number(fret));
            let mut marks = BeatMarks::default();
            mark(index, &mut note.marks, &mut marks);
            Beat {
                duration: Duration::plain(4),
                content: BeatContent::Notes {
                    first: note,
                    others: Vec::new(),
                },
                marks,
            }
        })
        .collect();
    Bar {
        voices: vec![Voice { beats }],
    }
}

fn layout(bars: Vec<Bar>) -> ScoreLayout {
    layout_score(&crate::test_song::song(bars), LayoutOptions::default())
}

/// The class, bar and beat of every mark but the bar number lines.
fn marks_of(layout: &ScoreLayout) -> Vec<(MarkClass, usize, usize)> {
    layout
        .systems
        .iter()
        .flat_map(|system| &system.marks)
        .filter(|mark| mark.class != MarkClass::BarLine)
        .map(|mark| (mark.class, mark.bar, mark.beat))
        .collect()
}

fn words(layout: &ScoreLayout) -> Vec<String> {
    layout
        .systems
        .iter()
        .flat_map(|system| &system.items)
        .filter_map(|item| match item {
            DrawItem::Text {
                role: TextRole::Label | TextRole::Italic | TextRole::BoldItalic,
                value,
                ..
            } => Some(value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn each_mark_stacks_at_its_beat() {
    type Setup = fn(&mut NoteMarks, &mut BeatMarks);
    let trill = |note: &mut NoteMarks, _: &mut BeatMarks| {
        note.trill = Some(Trill {
            fret: FretNumber::new(11).unwrap(),
            speed: Default::default(),
        });
    };
    let cases: [(Setup, MarkClass, &[&str]); 12] = [
        (|n, _| n.palm_mute = true, MarkClass::PalmMute, &["P.M."]),
        (|n, _| n.let_ring = true, MarkClass::LetRing, &["let ring"]),
        (
            |n, _| n.vibrato = Some(Vibrato::Wide),
            MarkClass::Vibrato,
            &[],
        ),
        (
            |n, _| n.bend = Some(BendCurve::full()),
            MarkClass::Bend,
            &["full"],
        ),
        (
            |n, _| n.harmonic = Some(Harmonic::Pinch),
            MarkClass::Harmonic,
            &["P.H."],
        ),
        (
            |n, _| n.attack = Some(Attack::Tap),
            MarkClass::Attack,
            &["T"],
        ),
        (
            |n, _| n.right_finger = Some(RightFinger::M),
            MarkClass::Finger,
            &["m"],
        ),
        (
            |_, b| b.whammy = Some(WhammyCurve::dive()),
            MarkClass::Whammy,
            &["-2"],
        ),
        (
            |_, b| b.rasgueado = Some(Rasgueado::Mi),
            MarkClass::Rasgueado,
            &["rasg. mi"],
        ),
        (
            |_, b| b.dynamic = Some(Dynamic::Mf),
            MarkClass::Dynamic,
            &[],
        ),
        (trill, MarkClass::Trill, &["(11)"]),
        (
            |_, b| b.sound = Some(TrackSound::Distorted),
            MarkClass::Sound,
            &["dist."],
        ),
    ];
    for (setup, class, expected) in cases {
        let layout = layout(vec![bar(|index, note, beat| {
            if index == 1 {
                setup(note, beat);
            }
        })]);
        assert_eq!(marks_of(&layout), [(class, 0, 1)], "{class:?}");
        assert_eq!(words(&layout), expected, "{class:?}");
    }
}

#[test]
fn neighbouring_beats_share_one_line_also_over_a_barline() {
    let from_third = bar(|index, note, beat| {
        note.palm_mute = index >= 2;
        beat.hairpin = (index >= 2).then_some(Hairpin::Crescendo);
    });
    let to_second = bar(|index, note, beat| {
        note.palm_mute = index < 2;
        beat.hairpin = (index < 2).then_some(Hairpin::Crescendo);
    });
    let layout = layout(vec![from_third, to_second]);
    assert_eq!(
        marks_of(&layout),
        [(MarkClass::Dynamic, 0, 2), (MarkClass::PalmMute, 0, 2)]
    );
    assert_eq!(words(&layout), ["P.M."]);
}

#[test]
fn a_line_that_goes_on_is_named_again_on_the_next_system() {
    let bars = vec![bar(|_, note, _| note.let_ring = true); 8];
    let layout = layout(bars);
    assert!(layout.systems.len() > 1);
    let words = words(&layout);
    assert_eq!(words[0], "let ring");
    assert!(
        words[1..].iter().all(|word| word == "(let ring)"),
        "{words:?}"
    );
    assert_eq!(words.len(), layout.systems.len());
}

#[test]
fn signs_on_the_numbers_belong_to_their_note() {
    let cases: [fn(&mut NoteMarks); 7] = [
        |n| n.legato = true,
        |n| n.slide_out = Some(SlideOut::Shift),
        |n| n.slide_out = Some(SlideOut::Up),
        |n| n.slide_in = Some(SlideIn::Below),
        |n| n.ghost = true,
        |n| n.harmonic = Some(Harmonic::Natural),
        |n| n.bend = Some(BendCurve::full()),
    ];
    for setup in cases {
        let layout = layout(vec![bar(|index, note, _| {
            if index == 1 {
                setup(note);
            }
        })]);
        let tab_top = layout.systems[0].frame.tab_top;
        let owners: Vec<(usize, Option<u8>)> = layout.systems[0]
            .items
            .iter()
            .filter_map(|item| match item {
                DrawItem::Stroke { start, address, .. } if start.y > tab_top - 1.0 => *address,
                DrawItem::Polygon { points, address } if points[0].y > tab_top - 1.0 => *address,
                _ => None,
            })
            .map(|address| (address.beat, address.string))
            .collect();
        assert!(!owners.is_empty());
        assert!(
            owners.iter().all(|&owner| owner == (1, Some(3))),
            "{owners:?}"
        );
    }
}

#[test]
fn strum_arrows_span_the_chord_and_point_along_the_stroke() {
    for (strum, upward) in [(Strum::Down, true), (Strum::Up, false)] {
        let mut chord = bar(|index, _, beat| beat.strum = (index == 0).then_some(strum));
        chord.voices[0].beats[0].content = BeatContent::Notes {
            first: Note::new(2, Fret::Number(5)),
            others: vec![Note::new(5, Fret::Number(3))],
        };
        let layout = layout(vec![chord]);
        let system = &layout.systems[0];
        let string = |number: f64| system.frame.tab_top + (number - 1.0) * 1.375;
        let tip = system
            .items
            .iter()
            .find_map(|item| match item {
                DrawItem::Polygon { points, .. } => Some(points[0].y),
                _ => None,
            })
            .expect("an arrow head");
        let expected = if upward {
            string(2.0) - 0.75
        } else {
            string(5.0) + 0.75
        };
        assert!((tip - expected).abs() < 1e-9, "{strum:?}: {tip}");
    }
}

#[test]
fn whammy_graphs_of_neighbouring_beats_share_their_zero_line() {
    let curves = [
        WhammyCurve::dip(),
        WhammyCurve::dive(),
        WhammyCurve::dive_return(),
        WhammyCurve::pre_dive(),
    ];
    let layout = layout(vec![bar(|index, _, beat| {
        beat.whammy = Some(curves[index])
    })]);
    // The first point of the dip, the dive and the dive and return is the unbent pitch.
    let zeros: Vec<f64> = layout.systems[0]
        .items
        .iter()
        .filter_map(|item| match item {
            DrawItem::Stroke { start, .. } => Some(start.y),
            _ => None,
        })
        .take(3)
        .collect();
    assert_eq!(zeros.len(), 3);
    assert!(
        zeros.iter().all(|y| (y - zeros[0]).abs() < 1e-9),
        "{zeros:?}"
    );
}

#[test]
fn a_chord_name_stands_over_the_text_of_its_beat_and_below_the_bar_number() {
    let layout = layout(vec![bar(|index, _, beat| {
        if index == 1 {
            beat.chord_name = tabslinger_core::MarkText::new("Am7");
            beat.text = tabslinger_core::MarkText::new("softly");
        }
    })]);
    let top = |class| {
        layout.systems[0]
            .marks
            .iter()
            .find(|mark| mark.class == class)
            .expect("the mark")
            .bounds
            .at
            .y
    };
    assert!(top(MarkClass::ChordName) < top(MarkClass::Text));
    assert!(top(MarkClass::BarLine) < top(MarkClass::ChordName));
}

#[test]
fn rasgueado_stands_below_the_bar_number_line() {
    let layout = layout(vec![bar(|index, _, beat| {
        beat.rasgueado = (index == 0).then_some(Rasgueado::Mi);
    })]);
    let marks = &layout.systems[0].marks;
    let of = |class| {
        marks
            .iter()
            .find(|mark| mark.class == class)
            .unwrap()
            .bounds
    };
    let header = of(MarkClass::BarLine);
    assert!(of(MarkClass::Rasgueado).at.y >= header.at.y + header.height);
}

#[test]
fn sound_marks_stand_clear_of_a_crowd_and_show_once_for_two_voices() {
    let crowded = |index: usize, note: &mut NoteMarks, beat: &mut BeatMarks| {
        note.palm_mute = true;
        note.let_ring = true;
        beat.chord_name = tabslinger_core::MarkText::new("Am7");
        beat.dynamic = Some(Dynamic::Ff);
        beat.sound = Some(if index.is_multiple_of(2) {
            TrackSound::Distorted
        } else {
            TrackSound::Clean
        });
    };
    let mut two_voices = bar(crowded);
    two_voices.voices.push(two_voices.voices[0].clone());
    let layout = layout(vec![two_voices]);
    let marks = &layout.systems[0].marks;
    let sounds: Vec<_> = marks
        .iter()
        .filter(|mark| mark.class == MarkClass::Sound)
        .collect();

    assert_eq!(sounds.len(), 4);
    for sound in sounds {
        for other in marks.iter().filter(|other| other.bounds != sound.bounds) {
            let (a, b) = (sound.bounds, other.bounds);
            let apart = a.at.x + a.width <= b.at.x
                || b.at.x + b.width <= a.at.x
                || a.at.y + a.height <= b.at.y
                || b.at.y + b.height <= a.at.y;
            assert!(apart, "{sound:?} meets {other:?}");
        }
    }
}

/// Whether an edge of the outline crosses the upright line at `x` from `top` to `bottom`.
fn crosses(outline: &[crate::Point], x: f64, (top, bottom): (f64, f64)) -> bool {
    outline.iter().enumerate().any(|(index, from)| {
        let to = outline[(index + 1) % outline.len()];
        let share = (x - from.x) / (to.x - from.x);
        let y = from.y + (to.y - from.y) * share;
        (0.0..=1.0).contains(&share) && y > top && y < bottom
    })
}

#[test]
fn a_slur_over_mixed_stems_crosses_none_of_them() {
    // Low and high notes on one string, in both orders, so that stems point both ways.
    for frets in [[2, 14, 2, 14], [14, 2, 14, 2]] {
        for denominator in [4, 8] {
            let mut bar = bar(|_, note, _| note.legato = true);
            for (beat, fret) in bar.voices[0].beats.iter_mut().zip(frets) {
                beat.duration = Duration::plain(denominator);
                if let BeatContent::Notes { first, .. } = &mut beat.content {
                    first.string = 4;
                    first.fret = Fret::Number(fret);
                }
            }
            let layout = layout(vec![bar]);
            let items = &layout.systems[0].items;
            let staff_bottom = layout.systems[0].frame.staff_bottom();
            let slurs: Vec<&Vec<crate::Point>> = items
                .iter()
                .filter_map(|item| match item {
                    DrawItem::Polygon { points, .. } if points[0].y < staff_bottom + 2.0 => {
                        Some(points)
                    }
                    _ => None,
                })
                .collect();
            assert!(!slurs.is_empty());
            for item in items {
                let DrawItem::Line {
                    from,
                    to,
                    role: crate::LineRole::Stem,
                    ..
                } = item
                else {
                    continue;
                };
                // The ends of a stem may touch a slur; its middle may not cross one.
                let span = (from.y.min(to.y) + 0.2, from.y.max(to.y) - 0.2);
                for slur in &slurs {
                    assert!(
                        !crosses(slur, from.x, span),
                        "{frets:?} 1/{denominator}: a slur crosses the stem at {}",
                        from.x
                    );
                }
            }
        }
    }
}

#[test]
fn every_bent_note_of_a_chord_has_its_arrow_and_each_curve_one_size() {
    let cases = [
        (BendCurve::full(), BendCurve::full(), vec!["full"]),
        (BendCurve::half(), BendCurve::full(), vec!["\u{BD}", "full"]),
    ];
    for (high, low, sizes) in cases {
        let layout = layout(
            vec![bar(|_, _, _| ())]
                .into_iter()
                .map(|mut bar| {
                    let mut first = Note::new(2, Fret::Number(8));
                    first.marks.bend = Some(high);
                    let mut second = Note::new(3, Fret::Number(7));
                    second.marks.bend = Some(low);
                    bar.voices[0].beats[0].content = BeatContent::Notes {
                        first,
                        others: vec![second],
                    };
                    bar
                })
                .collect(),
        );
        assert_eq!(words(&layout), sizes);
        let system = &layout.systems[0];
        let mut strings: Vec<u8> = system
            .items
            .iter()
            .filter_map(|item| match item {
                DrawItem::Stroke { address, .. } => address.and_then(|address| address.string),
                _ => None,
            })
            .collect();
        strings.dedup();
        strings.sort_unstable();
        assert_eq!(strings, [2, 3]);
        // The sizes stand apart.
        let labels: Vec<crate::Point> = system
            .items
            .iter()
            .filter_map(|item| match item {
                DrawItem::Text {
                    at,
                    role: TextRole::BoldItalic,
                    ..
                } => Some(*at),
                _ => None,
            })
            .collect();
        if let [a, b] = labels[..] {
            assert!((a.y - b.y).abs() > 1.2, "{a:?} {b:?}");
        }
    }
}
