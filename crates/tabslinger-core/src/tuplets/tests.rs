use super::*;
use crate::{BeatContent, Duration};

/// A voice of rests written as `(denominator, dots, tuplets)`.
fn voice(beats: &[(i64, u8, &str)]) -> Voice {
    Voice {
        beats: beats
            .iter()
            .map(|&(denominator, dots, tuplets)| Beat {
                duration: Duration {
                    base: Fraction::new(1, denominator),
                    dots,
                    tuplets: if tuplets.is_empty() {
                        Tuplets::NONE
                    } else {
                        tuplets.parse().unwrap()
                    },
                },
                content: BeatContent::Rest,
                marks: Default::default(),
            })
            .collect(),
    }
}

/// `(level, first, last)` of every group.
fn groups(beats: &[(i64, u8, &str)]) -> Vec<(usize, usize, usize)> {
    tuplet_groups(&voice(beats))
        .iter()
        .map(|group| (group.level, group.first_beat, group.last_beat))
        .collect()
}

const T: &str = "3:2";

#[test]
fn a_group_closes_when_its_written_length_is_n_note_values() {
    assert_eq!(groups(&[(8, 0, T), (8, 0, T), (8, 0, T)]), [(0, 0, 2)]);
    assert_eq!(groups(&[(4, 0, T), (8, 0, T)]), [(0, 0, 1)]);
    assert_eq!(groups(&[(8, 1, T), (16, 0, T), (8, 0, T)]), [(0, 0, 2)]);
    assert_eq!(groups(&[(16, 0, "6:4"); 6]), [(0, 0, 5)]);
    assert_eq!(groups(&[(16, 0, "5:4"); 5]), [(0, 0, 4)]);
    assert_eq!(groups(&[(8, 0, T); 6]), [(0, 0, 2), (0, 3, 5)]);
}

#[test]
fn an_inner_tuplet_counts_as_one_member_of_the_outer_one() {
    let inner = "3:2/3:2";
    let beats = [
        (8, 0, T),
        (16, 0, inner),
        (16, 0, inner),
        (16, 0, inner),
        (8, 0, T),
    ];
    assert_eq!(groups(&beats), [(0, 0, 4), (1, 1, 3)]);
}

#[test]
fn a_beat_without_the_tuplet_or_the_bar_end_closes_a_group() {
    assert_eq!(
        groups(&[(8, 0, T), (8, 0, ""), (8, 0, T), (8, 0, T)]),
        [(0, 0, 0), (0, 2, 3)]
    );
    assert_eq!(groups(&[(8, 0, T), (16, 0, "5:4")]), [(0, 0, 0), (0, 1, 1)]);
}

#[test]
fn tuplets_hold_three_levels_that_stay_on_the_time_grid() {
    assert_eq!("3:2/5:4".parse::<Tuplets>().unwrap().to_string(), "3:2/5:4");
    assert!("3:2/3:2/3:2".parse::<Tuplets>().is_ok());
    for bad in ["3:2/3:2/3:2/3:2", "7:4/7:4", "33:2", "3-2", "", "3:2/"] {
        assert!(bad.parse::<Tuplets>().is_err(), "{bad:?}");
    }
    let nested: Tuplets = "3:2/5:4".parse().unwrap();
    assert_eq!(nested.ratio(), Fraction::new(8, 15));
    assert_eq!(nested.removed(0).to_string(), "5:4");
    assert_eq!(
        nested.inserted(0, Tuplet::TRIPLET).unwrap().to_string(),
        "3:2/3:2/5:4"
    );
}
