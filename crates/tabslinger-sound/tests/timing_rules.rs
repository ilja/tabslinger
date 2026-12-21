//! When notes start and stop: ties, tuplets, grace notes, strums, let ring, repeats, voices.

mod common;

use common::*;
use tabslinger_core::{Fraction, PlayCount, Voice};
use tabslinger_sound::{EventKind, ScheduleOptions, SongPos, Speed, schedule};

#[test]
fn a_note_is_picked_on_its_beat_and_let_go_at_its_end() {
    let events = play(&one_bar(vec![beat(4, &[]), beat(4, &[(2, 5)])]));
    let picks = picks(&events);
    assert_eq!(picks.len(), 1);
    near(picks[0].0, 0.5);
    assert_eq!((picks[0].1, picks[0].2.pitch), (2, 64.0));
    assert_eq!(releases(&events).len(), 1);
    near(releases(&events)[0].0, 1.0);
    near(events.end, 1.0);
}

#[test]
fn a_tied_note_holds_without_a_new_pick_also_across_the_barline() {
    let song = song(vec![
        vec![beat(2, &[]), beat(2, &[(1, 3)])],
        vec![tied(beat(4, &[(1, 3)]))],
    ]);
    let events = play(&song);
    assert_eq!(picks(&events).len(), 1);
    near(releases(&events)[0].0, 2.5);
}

#[test]
fn a_tie_without_a_sounding_note_is_picked() {
    let events = play(&one_bar(vec![tied(beat(4, &[(1, 3)]))]));
    assert_eq!(picks(&events).len(), 1);
}

#[test]
fn triplets_divide_their_time_exactly() {
    let notes = [(1, 0)];
    let events = play(&one_bar(vec![
        triplet(8, &notes),
        triplet(8, &notes),
        triplet(8, &notes),
    ]));
    let times: Vec<f64> = picks(&events).iter().map(|pick| pick.0).collect();
    near(times[1], 0.5 / 3.0);
    near(times[2], 1.0 / 3.0);
}

const GRACE: &str = r#"{"grace":[{"string":1,"fret":2,"length":"1/32"}]}"#;

#[test]
fn a_grace_note_before_the_beat_takes_time_from_the_note_before() {
    let events = play(&one_bar(vec![
        beat(4, &[(2, 1)]),
        beat_marks(beat(4, &[(1, 3)]), GRACE),
    ]));
    let picks = picks(&events);
    near(picks[1].0, 0.5 - 2.0 / 32.0);
    near(picks[2].0, 0.5);
    near(releases(&events)[0].0, 0.5 - 2.0 / 32.0);
}

#[test]
fn an_on_beat_grace_note_takes_time_from_its_beat() {
    let on_beat = GRACE.replace("{\"grace\"", "{\"grace_on_beat\":true,\"grace\"");
    let events = play(&one_bar(vec![
        beat(4, &[(2, 1)]),
        beat_marks(beat(4, &[(1, 3)]), &on_beat),
    ]));
    let picks = picks(&events);
    near(picks[1].0, 0.5);
    near(picks[2].0, 0.5 + 2.0 / 32.0);
}

#[test]
fn a_grace_note_slides_bends_or_hammers_into_its_beat() {
    let kinds = |transition: &str| {
        let grace = format!(
            r#"{{"grace":[{{"string":1,"fret":2,"transition":"{transition}"}}],"grace_on_beat":true}}"#
        );
        play(&one_bar(vec![beat_marks(beat(4, &[(1, 4)]), &grace)]))
    };
    let legato = kinds("legato");
    assert_eq!(picks(&legato).len(), 1);
    assert!(legato.events.iter().any(|event| matches!(
        event.kind,
        EventKind::Hammer { pitch, .. } if pitch == 68.0
    )));
    let slid = kinds("slide");
    assert_eq!(picks(&slid).len(), 1);
    assert!(slid.events.iter().any(|event| matches!(
        event.kind,
        EventKind::Slide { pitch, .. } if pitch == 68.0
    )));
    let bent = kinds("bend");
    assert_eq!(picks(&bent).len(), 1);
    assert!(
        bends(&bent)
            .iter()
            .any(|&(_, semitones, _)| semitones == 2.0)
    );
}

#[test]
fn a_strum_spreads_the_strings_in_its_direction() {
    let chord = [(1, 0), (3, 1), (6, 3)];
    let strings = |json: &str| {
        let events = play(&one_bar(vec![beat_marks(beat(4, &chord), json)]));
        let picks = picks(&events);
        let gap = picks[1].0 - picks[0].0;
        assert!((0.015..=0.025).contains(&gap), "{gap}");
        picks.iter().map(|pick| pick.1).collect::<Vec<_>>()
    };
    assert_eq!(strings(r#"{"strum":"down"}"#), [6, 3, 1]);
    assert_eq!(strings(r#"{"strum":"up"}"#), [1, 3, 6]);
}

#[test]
fn a_rasgueado_plays_the_strokes_of_its_pattern_within_the_beat() {
    let events = play(&one_bar(vec![beat_marks(
        beat(4, &[(1, 0), (6, 0)]),
        r#"{"rasgueado":"mii_anapaest"}"#,
    )]));
    let picks = picks(&events);
    let strings: Vec<usize> = picks.iter().map(|pick| pick.1).collect();
    assert_eq!(strings, [6, 1, 6, 1, 1, 6]);
    near(picks[2].0, 0.125);
    near(picks[4].0, 0.25);
}

#[test]
fn tremolo_picking_repeats_the_note_at_its_speed() {
    let events = play(&one_bar(vec![beat_marks(
        beat(4, &[(1, 0)]),
        r#"{"tremolo":"1/16"}"#,
    )]));
    let times: Vec<f64> = picks(&events).iter().map(|pick| pick.0).collect();
    assert_eq!(times.len(), 4);
    near(times[3], 3.0 * 0.125);
}

#[test]
fn let_ring_holds_until_the_run_ends_or_the_string_is_needed() {
    let ring = |notes: &[(u8, u8)]| with(beat(8, notes), |marks| marks.let_ring = true);
    let events = play(&one_bar(vec![
        ring(&[(3, 2)]),
        ring(&[(2, 2)]),
        ring(&[(3, 4)]),
        beat(8, &[]),
    ]));
    assert_eq!(on_string(&events, 3).len(), 3, "pick, pick, release");
    near(releases(&events)[0].0, 0.75);
    near(releases(&events)[1].0, 0.75);
}

#[test]
fn a_staccato_note_is_short() {
    let events = play(&one_bar(vec![with(beat(2, &[(1, 0)]), |marks| {
        marks.staccato = true;
    })]));
    near(releases(&events)[0].0, 0.5);
}

#[test]
fn a_later_voice_takes_the_string() {
    let mut song = one_bar(vec![beat(1, &[(1, 0)])]);
    song.voices_enabled = true;
    song.tracks[0].bars[0].voices.push(Voice {
        beats: vec![beat(2, &[]), beat(4, &[(1, 5)])],
    });
    let events = play(&song);
    let picks = picks(&events);
    assert_eq!(picks.len(), 2);
    near(picks[1].0, 1.0);
    assert_eq!(releases(&events).len(), 1);
    near(releases(&events)[0].0, 1.5);
}

#[test]
fn all_voices_sound() {
    let mut song = one_bar(vec![beat(1, &[(1, 0)])]);
    song.voices_enabled = true;
    song.tracks[0].bars[0].voices.push(Voice {
        beats: vec![beat(1, &[(6, 0)])],
    });
    assert_eq!(picks(&play(&song)).len(), 2);
}

#[test]
fn notes_start_exactly_on_time_and_as_written_each_time_they_are_repeated() {
    let mut song = one_bar(vec![beat(4, &[]), beat(4, &[(1, 0)])]);
    song.bars[0].repeat_end = PlayCount::new(2);
    let picks = picks(&play(&song));
    assert_eq!(picks.len(), 2);
    near(picks[0].0, 0.5);
    near(picks[1].0, 2.5);
    assert_eq!((picks[0].2.velocity, picks[1].2.velocity), (0.75, 0.75));
}

#[test]
fn a_range_starts_at_zero_and_stops_at_its_end() {
    let quarters: Vec<_> = (0..4).map(|fret| beat(4, &[(1, fret)])).collect();
    let song = song(vec![quarters.clone(), quarters]);
    let place = |bar, quarter| SongPos {
        bar,
        pos: Fraction::new(quarter, 4),
    };
    let events = schedule(
        &song,
        0,
        &ScheduleOptions {
            from: place(0, 2),
            to: Some(place(1, 1)),
            speed: Speed::new(0.5).unwrap(),
        },
    );
    let pitches: Vec<f64> = picks(&events).iter().map(|pick| pick.2.pitch).collect();
    assert_eq!(pitches, [66.0, 67.0, 64.0]);
    near(picks(&events)[0].0, 0.0);
    near(picks(&events)[2].0, 2.0);
    near(events.end, 3.0);
}
