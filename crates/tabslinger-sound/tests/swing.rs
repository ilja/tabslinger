//! Swing changes when the off-beats sound, not what is written.

mod common;

use common::{beat, beat_marks, near, one_bar, picks, play, song, triplet};
use tabslinger_core::{Beat, Fraction, Song, Swing, TimeSignature, Voice};
use tabslinger_sound::{ScheduleOptions, SongPos, Speed, TimeMap, schedule};

/// Seconds of a quarter at 120 bpm.
const QUARTER: f64 = 0.5;

fn swung(mut song: Song, swing: Swing) -> Song {
    song.bars.iter_mut().for_each(|bar| bar.swing = swing);
    song
}

fn metered(mut song: Song, numerator: u8, denominator: u8) -> Song {
    let meter = TimeSignature::new(numerator, denominator).expect("a meter");
    song.bars.iter_mut().for_each(|bar| bar.meter = meter);
    song
}

fn notes(denominator: i64, count: usize) -> Vec<Beat> {
    vec![beat(denominator, &[(1, 0)]); count]
}

fn starts(song: &Song) -> Vec<f64> {
    picks(&play(song)).iter().map(|&(at, ..)| at).collect()
}

fn assert_times(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    actual.iter().zip(expected).for_each(|(&a, &e)| near(a, e));
}

#[test]
fn swung_eighths_put_the_off_beat_at_two_thirds_of_its_quarter() {
    let song = swung(one_bar(notes(8, 4)), Swing::Eighths);
    let third = QUARTER / 3.0;
    assert_times(
        &starts(&song),
        &[0.0, 2.0 * third, 3.0 * third, 5.0 * third],
    );
}

#[test]
fn swung_sixteenths_put_the_off_beat_at_two_thirds_of_its_eighth() {
    let song = swung(one_bar(notes(16, 4)), Swing::Sixteenths);
    let sixth = QUARTER / 6.0;
    assert_times(
        &starts(&song),
        &[0.0, 2.0 * sixth, 3.0 * sixth, 5.0 * sixth],
    );
}

#[test]
fn straight_eighths_are_as_written() {
    let song = one_bar(notes(8, 4));
    assert_times(&starts(&song), &[0.0, 0.25, 0.5, 0.75]);
}

#[test]
fn shorter_notes_scale_inside_the_swung_halves() {
    // Four sixteenths under swung eighths: the first half is stretched, the second squeezed.
    let song = swung(one_bar(notes(16, 4)), Swing::Eighths);
    let third = QUARTER / 3.0;
    assert_times(&starts(&song), &[0.0, third, 2.0 * third, 2.5 * third]);
}

#[test]
fn a_beat_across_two_pairs_starts_and_ends_at_the_swung_places() {
    // An eighth, then a quarter from off-beat to off-beat.
    let song = swung(
        one_bar(vec![beat(8, &[]), beat(4, &[(1, 0)]), beat(8, &[(2, 0)])]),
        Swing::Eighths,
    );
    let third = QUARTER / 3.0;
    assert_times(&starts(&song), &[2.0 * third, 5.0 * third]);
}

#[test]
fn a_pair_with_a_tuplet_is_played_as_written_in_that_voice_only() {
    let mut triplets = vec![triplet(8, &[(1, 0)]); 3];
    triplets.extend(notes(8, 2));
    let mut song = one_bar(triplets);
    song.tracks[0].bars[0].voices.push(Voice {
        beats: (0..4).map(|_| beat(8, &[(6, 0)])).collect(),
    });
    let played = picks(&play(&swung(song, Swing::Eighths)));
    let third = QUARTER / 3.0;
    let at = |string| -> Vec<f64> {
        played
            .iter()
            .filter(|pick| pick.1 == string)
            .map(|pick| pick.0)
            .collect()
    };
    assert_times(
        &at(1),
        &[0.0, third, 2.0 * third, QUARTER, QUARTER + 2.0 * third],
    );
    assert_times(&at(6), &[0.0, 2.0 * third, QUARTER, QUARTER + 2.0 * third]);
}

#[test]
fn compound_meters_do_not_swing_the_note_they_group_in_threes() {
    let six_eight = metered(one_bar(notes(8, 6)), 6, 8);
    let straight = starts(&six_eight);
    assert_times(&starts(&swung(six_eight, Swing::Eighths)), &straight);

    let six_eight = metered(one_bar(notes(16, 4)), 6, 8);
    let sixth = QUARTER / 6.0;
    assert_times(
        &starts(&swung(six_eight, Swing::Sixteenths)),
        &[0.0, 2.0 * sixth, 3.0 * sixth, 5.0 * sixth],
    );
}

#[test]
fn a_lone_last_eighth_of_an_odd_meter_is_straight() {
    let song = swung(metered(one_bar(notes(8, 5)), 5, 8), Swing::Eighths);
    let third = QUARTER / 3.0;
    assert_times(
        &starts(&song),
        &[0.0, 2.0 * third, 3.0 * third, 5.0 * third, 2.0 * QUARTER],
    );
}

#[test]
fn places_lead_back_from_swung_times() {
    let song = swung(one_bar(notes(8, 4)), Swing::Eighths);
    let map = TimeMap::new(&song, Speed::new(0.5).unwrap());
    let off = Fraction::new(1, 8);
    near(map.seconds(0, off), QUARTER * 2.0 * 2.0 / 3.0);
    let place = map.at(QUARTER * 2.0 * 2.0 / 3.0).unwrap();
    near(place.pos, 0.125);
    near(map.seconds_within(0, place.pos), QUARTER * 2.0 * 2.0 / 3.0);
}

#[test]
fn a_fermata_on_a_swung_off_beat_holds_its_swung_length() {
    let mut beats = notes(8, 2);
    beats[1].marks.fermata = true;
    let map = TimeMap::new(&swung(one_bar(beats), Swing::Eighths), Speed::default());
    let third = QUARTER / 3.0;
    near(
        map.seconds(0, Fraction::new(1, 4)),
        2.0 * third + third * 1.75,
    );
}

#[test]
fn play_from_an_off_beat_starts_with_that_note() {
    let song = swung(one_bar(notes(8, 4)), Swing::Eighths);
    let options = ScheduleOptions {
        from: SongPos {
            bar: 0,
            pos: Fraction::new(1, 8),
        },
        ..ScheduleOptions::default()
    };
    let at: Vec<f64> = picks(&schedule(&song, 0, &options))
        .iter()
        .map(|pick| pick.0)
        .collect();
    let third = QUARTER / 3.0;
    assert_times(&at, &[0.0, third, 3.0 * third]);
}

#[test]
fn a_tuplet_voice_keeps_its_note_at_the_place_play_starts() {
    let song = swung(one_bar(vec![triplet(8, &[(1, 0)]); 3]), Swing::Eighths);
    let options = ScheduleOptions {
        from: SongPos {
            bar: 0,
            pos: Fraction::new(1, 12),
        },
        ..ScheduleOptions::default()
    };
    assert_eq!(picks(&schedule(&song, 0, &options)).len(), 2);
}

#[test]
fn tremolo_picking_keeps_its_number_of_strokes() {
    let mut beats = notes(8, 2);
    for beat in &mut beats {
        *beat = beat_marks(beat.clone(), r#"{"tremolo":"1/32"}"#);
    }
    assert_eq!(
        picks(&play(&swung(one_bar(beats), Swing::Eighths))).len(),
        8
    );
}

#[test]
fn swing_holds_from_its_bar() {
    let mut two = song(vec![notes(8, 2), notes(8, 2)]);
    two.bars[1].swing = Swing::Eighths;
    let third = QUARTER / 3.0;
    assert_times(&starts(&two), &[0.0, 0.25, 2.0, 2.0 + 2.0 * third]);
}
