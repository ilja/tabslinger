//! Places in the played song and their times.

mod common;

use common::{beat, marked, near, one_bar, song};
use tabslinger_core::{Fraction, PlayCount, TimeSignature};
use tabslinger_sound::{Speed, TimeMap};

fn quarter(count: i64) -> Fraction {
    Fraction::new(count, 4)
}

#[test]
fn each_bar_takes_its_tempo_and_meter() {
    let mut song = song(vec![Vec::new(); 3]);
    song.bars[1].tempo_bpm = 60;
    song.bars[2].meter = TimeSignature::new(3, 4).unwrap();
    let map = TimeMap::new(&song, Speed::default());
    near(map.seconds(1, quarter(0)), 2.0);
    near(map.seconds(1, quarter(1)), 3.0);
    near(map.seconds(2, quarter(0)), 6.0);
    near(map.total(), 7.5);
}

#[test]
fn half_speed_takes_twice_as_long() {
    let map = TimeMap::new(&song(vec![Vec::new()]), Speed::new(0.5).unwrap());
    near(map.total(), 4.0);
    assert!(Speed::new(0.0).is_none());
    assert!(Speed::new(f64::NAN).is_none());
}

#[test]
fn a_fermata_holds_its_beat_longer_and_moves_everything_after() {
    let held = marked(beat(4, &[(1, 0)]), |marks| marks.fermata = true);
    let song = one_bar(vec![beat(4, &[]), held, beat(2, &[])]);
    let map = TimeMap::new(&song, Speed::default());
    near(map.seconds(0, quarter(1)), 0.5);
    near(map.seconds(0, quarter(2)), 0.5 + 0.5 * 1.75);
    near(map.total(), 2.0 + 0.5 * 0.75);
}

#[test]
fn a_time_leads_back_to_its_bar_position_and_pass() {
    let mut song = song(vec![Vec::new(); 2]);
    song.bars[1].repeat_end = PlayCount::new(2);
    let map = TimeMap::new(&song, Speed::default());
    let place = map.at(5.0).unwrap();
    assert_eq!((place.played, place.bar), (2, 0));
    near(place.pos, 0.5);
    assert_eq!(map.first_played(1), Some(1));
    assert_eq!(map.at(8.0), None);
    assert_eq!(map.at(-0.1), None);
}

#[test]
fn an_overfull_bar_takes_the_time_of_its_beats() {
    let song = one_bar(vec![beat(1, &[]), beat(4, &[])]);
    near(TimeMap::new(&song, Speed::default()).total(), 2.5);
}
