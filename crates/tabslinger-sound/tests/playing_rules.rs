//! How notes sound: the hands' techniques, loudness and pitch curves.

mod common;

use common::*;
use tabslinger_sound::{EventKind, Harmonic, PickStyle, TrackEvents};

fn kinds(events: &TrackEvents) -> Vec<EventKind> {
    events.events.iter().map(|event| event.kind).collect()
}

fn hammers(events: &TrackEvents) -> Vec<(f64, f64)> {
    events
        .events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Hammer { pitch, .. } => Some((event.at, pitch)),
            _ => None,
        })
        .collect()
}

fn slides(events: &TrackEvents) -> Vec<(f64, f64, f64)> {
    events
        .events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Slide { pitch, over } => Some((event.at, pitch, over)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_hammer_on_or_pull_off_is_not_picked() {
    let events = play(&one_bar(vec![
        with(beat(4, &[(1, 3)]), |marks| marks.legato = true),
        with(beat(4, &[(1, 5)]), |marks| marks.legato = true),
        beat(4, &[(1, 3)]),
    ]));
    assert_eq!(picks(&events).len(), 1);
    let hammers = hammers(&events);
    assert_eq!(
        hammers.iter().map(|hammer| hammer.1).collect::<Vec<_>>(),
        [69.0, 67.0]
    );
    near(hammers[1].0, 1.0);
    assert_eq!(releases(&events).len(), 1);
}

#[test]
fn a_hammer_on_holds_through_a_tie_to_the_next_note() {
    let events = play(&one_bar(vec![
        with(beat(4, &[(1, 3)]), |marks| marks.legato = true),
        tied(beat(4, &[(1, 3)])),
        beat(4, &[(1, 5)]),
    ]));
    near(hammers(&events)[0].0, 1.0);
}

#[test]
fn a_shift_slide_glides_and_picks_the_target() {
    let events = play(&one_bar(vec![
        note_marks(beat(4, &[(1, 3)]), r#"{"slide_out":"shift"}"#),
        beat(4, &[(1, 7)]),
    ]));
    assert_eq!(picks(&events).len(), 2);
    let (at, pitch, over) = slides(&events)[0];
    assert_eq!(pitch, 71.0);
    near(at + over, 0.5);
}

#[test]
fn a_legato_slide_glides_without_picking_the_target() {
    let events = play(&one_bar(vec![
        note_marks(beat(4, &[(1, 3)]), r#"{"slide_out":"legato"}"#),
        beat(4, &[(1, 7)]),
    ]));
    assert_eq!(picks(&events).len(), 1);
    assert_eq!(slides(&events)[0].1, 71.0);
    near(releases(&events)[0].0, 1.0);
}

#[test]
fn slides_in_and_out_move_a_few_frets() {
    let events = play(&one_bar(vec![note_marks(
        beat(2, &[(1, 7)]),
        r#"{"slide_in":"below","slide_out":"down"}"#,
    )]));
    assert_eq!(picks(&events)[0].2.pitch, 68.0);
    let slides = slides(&events);
    assert_eq!((slides[0].1, slides[1].1), (71.0, 66.0));
    near(slides[1].0 + slides[1].2, 1.0);
}

#[test]
fn a_bend_follows_its_curve_in_straight_lines() {
    let bend = r#"{"bend":[{"time":0,"quarter_tones":0},{"time":6,"quarter_tones":4},{"time":12,"quarter_tones":4}]}"#;
    let events = play(&one_bar(vec![note_marks(beat(2, &[(2, 7)]), bend)]));
    let bends = bends(&events);
    assert_eq!(bends.len(), 1, "{bends:?}");
    let (at, semitones, over) = bends[0];
    near(at, 0.0);
    assert_eq!(semitones, 2.0);
    near(over, 0.5);
}

#[test]
fn a_pre_bend_starts_bent_and_a_tie_keeps_the_bent_pitch() {
    let bend = r#"{"bend":[{"time":0,"quarter_tones":4},{"time":12,"quarter_tones":4}]}"#;
    let events = play(&one_bar(vec![
        note_marks(beat(4, &[(2, 7)]), bend),
        tied(beat(4, &[(2, 7)])),
    ]));
    assert_eq!(bends(&events).len(), 1);
    assert_eq!((bends(&events)[0].1, bends(&events)[0].2), (2.0, 0.0));
    assert!(matches!(kinds(&events)[0], EventKind::Pick(_)));
}

#[test]
fn the_whammy_bar_moves_every_sounding_string() {
    let dip = r#"{"whammy":[{"time":0,"quarter_tones":0},{"time":6,"quarter_tones":-4},{"time":12,"quarter_tones":0}]}"#;
    let events = play(&one_bar(vec![beat_marks(beat(4, &[(1, 0), (6, 0)]), dip)]));
    for string in [1, 6] {
        let values: Vec<f64> = on_string(&events, string)
            .iter()
            .filter_map(|event| match event.kind {
                EventKind::Bend { semitones, .. } => Some(semitones),
                _ => None,
            })
            .collect();
        assert_eq!(values, [-2.0, 0.0], "string {string}");
    }
}

#[test]
fn vibrato_pushes_up_from_the_note_and_fades_in() {
    let depth = |json: &str| {
        let events = play(&one_bar(vec![note_marks(beat(1, &[(3, 9)]), json)]));
        let values: Vec<(f64, f64)> = bends(&events)
            .iter()
            .map(|&(at, semitones, over)| (at + over, semitones))
            .collect();
        assert!(values.iter().all(|&(_, value)| value >= 0.0), "{values:?}");
        let early = values.iter().find(|value| value.1 > 0.0).unwrap();
        let top = values.iter().map(|value| value.1).fold(0.0, f64::max);
        assert!(early.1 < top / 2.0, "no fade in: {values:?}");
        top
    };
    let slight = depth(r#"{"vibrato":"slight"}"#);
    assert!((0.25..=0.3).contains(&slight), "{slight}");
    let wide = depth(r#"{"vibrato":"wide"}"#);
    assert!((0.9..=1.0).contains(&wide), "{wide}");
}

#[test]
fn vibrato_rides_on_top_of_a_bend() {
    let marks = r#"{"vibrato":"slight","bend":[{"time":0,"quarter_tones":4},{"time":12,"quarter_tones":4}]}"#;
    let events = play(&one_bar(vec![note_marks(beat(2, &[(3, 9)]), marks)]));
    let values: Vec<f64> = bends(&events).iter().map(|bend| bend.1).collect();
    assert!(values.iter().all(|&value| (2.0..=2.3).contains(&value)));
    assert!(values.iter().any(|&value| value > 2.2));
}

#[test]
fn a_trill_hammers_between_the_note_and_its_fret() {
    let events = play(&one_bar(vec![note_marks(
        beat(4, &[(1, 5)]),
        r#"{"trill":{"fret":7,"speed":"1/16"}}"#,
    )]));
    assert_eq!(picks(&events).len(), 1);
    let pitches: Vec<f64> = hammers(&events).iter().map(|hammer| hammer.1).collect();
    assert_eq!(pitches, [71.0, 69.0, 71.0]);
    near(hammers(&events)[0].0, 0.125);
}

#[test]
fn palm_mute_and_dead_notes_are_picked_so() {
    let mut dead = beat(4, &[(5, 0)]);
    if let tabslinger_core::BeatContent::Notes { first, .. } = &mut dead.content {
        first.fret = tabslinger_core::Fret::Muted;
    }
    let events = play(&one_bar(vec![
        with(beat(4, &[(5, 0)]), |marks| marks.palm_mute = true),
        dead,
    ]));
    let picks = picks(&events);
    assert_eq!((picks[0].2.mute, picks[0].2.dead), (0.75, false));
    assert_eq!((picks[1].2.mute, picks[1].2.dead), (0.0, true));
}

#[test]
fn a_tie_that_adds_palm_mute_presses_the_palm() {
    let events = play(&one_bar(vec![
        beat(4, &[(5, 0)]),
        with(tied(beat(4, &[(5, 0)])), |marks| marks.palm_mute = true),
    ]));
    assert!(kinds(&events).contains(&EventKind::Mute { depth: 0.75 }));
}

/// The velocity of each picked note.
fn velocities(events: &TrackEvents) -> Vec<f64> {
    picks(events).iter().map(|pick| pick.2.velocity).collect()
}

fn loud(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= EXACT,
        "{actual} is not about {expected}"
    );
}

#[test]
fn a_dynamic_holds_until_the_next_one() {
    let note = || beat(4, &[(1, 0)]);
    let events = play(&song(vec![
        vec![note(), beat_marks(note(), r#"{"dynamic":"pp"}"#)],
        vec![note()],
    ]));
    let velocities = velocities(&events);
    loud(velocities[0], 0.75);
    loud(velocities[1], 0.32);
    loud(velocities[2], 0.32);
}

#[test]
fn a_hairpin_changes_the_loudness_step_by_step_to_the_next_dynamic() {
    let note = || beat(4, &[(1, 0)]);
    let crescendo = || beat_marks(note(), r#"{"hairpin":"crescendo"}"#);
    let events = play(&one_bar(vec![
        beat_marks(note(), r#"{"dynamic":"p","hairpin":"crescendo"}"#),
        crescendo(),
        beat_marks(note(), r#"{"dynamic":"f"}"#),
        note(),
    ]));
    let velocities = velocities(&events);
    loud(velocities[0], 0.45);
    assert!(
        velocities[1] > 0.55 && velocities[1] < 0.75,
        "{velocities:?}"
    );
    loud(velocities[2], 0.85);
}

#[test]
fn accents_are_louder_and_ghost_notes_softer() {
    let events = play(&one_bar(vec![
        beat(4, &[(1, 0)]),
        note_marks(beat(4, &[(1, 0)]), r#"{"accent":"normal"}"#),
        note_marks(beat(4, &[(1, 0)]), r#"{"accent":"heavy"}"#),
        note_marks(beat(4, &[(1, 0)]), r#"{"ghost":true}"#),
    ]));
    let velocities = velocities(&events);
    assert!(velocities[1] > velocities[0] * 1.08, "{velocities:?}");
    assert!(velocities[2] > velocities[1], "{velocities:?}");
    assert!(velocities[3] < velocities[0] * 0.7, "{velocities:?}");
}

/// The pick of one note on string 3 with these marks.
fn pick_of(fret: u8, json: &str) -> tabslinger_sound::Pick {
    picks(&play(&one_bar(vec![note_marks(
        beat(4, &[(3, fret)]),
        json,
    )])))[0]
        .2
}

#[test]
fn a_natural_harmonic_touches_the_open_string_at_its_node() {
    for (fret, node) in [
        (12, 1.0 / 2.0),
        (7, 2.0 / 3.0),
        (5, 3.0 / 4.0),
        (4, 4.0 / 5.0),
        (3, 5.0 / 6.0),
        (9, 3.0 / 5.0),
    ] {
        let pick = pick_of(fret, r#"{"harmonic":{"kind":"natural"}}"#);
        assert_eq!(pick.pitch, 55.0);
        assert_eq!(
            pick.harmonic,
            Some(Harmonic::Touched { node }),
            "fret {fret}"
        );
    }
}

#[test]
fn artificial_and_tapped_harmonics_touch_above_the_fretted_note() {
    let artificial = pick_of(2, r#"{"harmonic":{"kind":"artificial"}}"#);
    assert_eq!(artificial.pitch, 57.0);
    assert_eq!(artificial.harmonic, Some(Harmonic::Touched { node: 0.5 }));
    let tapped = pick_of(2, r#"{"harmonic":{"kind":"tapped","fret":9}}"#);
    assert_eq!(tapped.style, PickStyle::Tap);
    assert_eq!(tapped.harmonic, Some(Harmonic::Touched { node: 2.0 / 3.0 }));
}

#[test]
fn pinch_semi_and_feedback_go_to_the_instrument() {
    for (kind, harmonic) in [
        ("pinch", Harmonic::Pinch),
        ("semi", Harmonic::Semi),
        ("feedback", Harmonic::Feedback),
    ] {
        let pick = pick_of(2, &format!(r#"{{"harmonic":{{"kind":"{kind}"}}}}"#));
        assert_eq!(pick.harmonic, Some(harmonic));
    }
}

#[test]
fn tap_slap_and_pop_are_their_own_attacks() {
    for (attack, style) in [
        ("tap", PickStyle::Tap),
        ("slap", PickStyle::Slap),
        ("pop", PickStyle::Pop),
    ] {
        let pick = pick_of(2, &format!(r#"{{"attack":"{attack}"}}"#));
        assert_eq!(pick.style, style);
    }
}

#[test]
fn tuning_and_capo_give_the_pitch() {
    let mut song = one_bar(vec![beat(4, &[(6, 3)])]);
    song.tracks[0].tuning = tabslinger_core::tuning_preset("drop_d").unwrap();
    song.tracks[0].capo = 2;
    assert_eq!(picks(&play(&song))[0].2.pitch, 43.0);
}

#[test]
fn a_slide_from_a_ringing_note_arrives_at_the_next_note() {
    let events = play(&one_bar(vec![
        note_marks(
            beat(4, &[(1, 3)]),
            r#"{"let_ring":true,"slide_out":"legato"}"#,
        ),
        note_marks(beat(4, &[(1, 7)]), r#"{"let_ring":true}"#),
        beat(2, &[]),
    ]));
    let (at, _, over) = slides(&events)[0];
    near(at + over, 0.5);
}

#[test]
fn a_bend_on_a_note_a_grace_bend_leads_into_starts_from_that_note() {
    let grace = r#"{"grace":[{"string":1,"fret":2,"transition":"bend"}],"grace_on_beat":true}"#;
    let bend = r#"{"bend":[{"time":0,"quarter_tones":0},{"time":12,"quarter_tones":2}]}"#;
    let events = play(&one_bar(vec![beat_marks(
        note_marks(beat(2, &[(1, 4)]), bend),
        grace,
    )]));
    // The grace note is fretted two below; the bend of one semitone comes on top.
    assert_eq!(bends(&events).last().unwrap().1, 3.0);
}

#[test]
fn a_tie_after_a_trill_holds_the_written_note() {
    let events = play(&one_bar(vec![
        note_marks(beat(4, &[(1, 5)]), r#"{"trill":{"fret":7}}"#),
        tied(beat(4, &[(1, 5)])),
    ]));
    let last = *hammers(&events).last().unwrap();
    assert_eq!(last.1, 69.0);
    near(last.0, 0.5);
}

#[test]
fn a_tremolo_picked_note_bends_and_slides_as_one_note() {
    let marked = note_marks(
        beat(4, &[(6, 7)]),
        r#"{"slide_in":"below","slide_out":"down","bend":[{"time":0,"quarter_tones":0},{"time":12,"quarter_tones":4}]}"#,
    );
    let events = play(&one_bar(vec![beat_marks(marked, r#"{"tremolo":"1/8"}"#)]));

    // Two strokes: only the first scoops up, only the last falls off.
    let picked: Vec<f64> = picks(&events).iter().map(|pick| pick.2.pitch).collect();
    assert_eq!(picked, [44.0, 47.0]);
    let slid: Vec<f64> = slides(&events).iter().map(|slide| slide.1).collect();
    assert_eq!(slid, [47.0, 42.0]);
    // One bend over the whole quarter: halfway at the second stroke, which holds it there.
    let at_second: Vec<(f64, f64, f64)> = bends(&events)
        .into_iter()
        .filter(|bend| bend.0 == 0.25)
        .collect();
    assert_eq!(at_second, [(0.25, 1.0, 0.0), (0.25, 2.0, 0.25)]);
}

#[test]
fn a_tremolo_picked_vibrato_runs_over_the_whole_note() {
    let marked = note_marks(beat(4, &[(3, 7)]), r#"{"vibrato":"wide"}"#);
    let events = play(&one_bar(vec![beat_marks(marked, r#"{"tremolo":"1/32"}"#)]));

    let deepest = bends(&events).iter().map(|bend| bend.1).fold(0.0, f64::max);
    assert!(deepest > 0.9, "{deepest}");
}

#[test]
fn a_trill_tied_to_a_trill_goes_on() {
    let trill = |beat| note_marks(beat, r#"{"trill":{"fret":7,"speed":"1/16"}}"#);
    let events = play(&one_bar(vec![
        trill(beat(8, &[(3, 5)])),
        tied(trill(beat(8, &[(3, 5)]))),
    ]));

    assert_eq!(
        hammers(&events),
        [(0.125, 62.0), (0.25, 60.0), (0.375, 62.0)]
    );
}

#[test]
fn a_tie_holds_over_a_beat_without_its_string() {
    let events = play(&one_bar(vec![
        beat(4, &[(6, 0), (1, 3)]),
        beat(4, &[(1, 5)]),
        tied(beat(4, &[(6, 0)])),
    ]));

    let low: Vec<EventKind> = on_string(&events, 6).iter().map(|e| e.kind).collect();
    assert!(
        matches!(low[..], [EventKind::Pick(_), EventKind::Release]),
        "{low:?}"
    );
    assert_eq!(on_string(&events, 6)[1].at, 1.5);
}
