//! The fixed sample songs that `--scene sample` and `--scene long` show.

use crate::{
    Bar, Beat, BeatContent, Duration, Fret, Key, MasterBar, Mode, Note, Song, TimeSignature, Track,
    Tuning, Tuplet, Voice,
};

/// What `new_document` creates: one track "Guitar", standard tuning, 120 bpm, C major, empty
/// title, subtitle and artist, 4 bars of 4/4 each holding one empty voice.
pub fn new_document_song() -> Song {
    Song {
        title: String::new(),
        subtitle: String::new(),
        artist: String::new(),
        bars: vec![master_bar(120, Key::C_MAJOR); 4],
        tracks: vec![Track {
            name: "Guitar".into(),
            instrument: String::new(),
            tuning: Tuning::STANDARD,
            capo: 0,
            bars: vec![Bar::empty(); 4],
        }],
    }
}

/// "Night Signal": the eight bars of the design mockup, notes only.
pub fn sample_song() -> Song {
    let mut bars = vec![master_bar(96, Key::E_MINOR); 8];
    bars[0].section = Some("Intro".into());
    Song {
        title: "Night Signal".into(),
        subtitle: "Study for lead guitar".into(),
        artist: String::new(),
        bars,
        tracks: vec![Track {
            name: "Lead guitar · clean electric".into(),
            instrument: "Clean electric".into(),
            tuning: Tuning::STANDARD,
            capo: 0,
            bars: sample_bars(),
        }],
    }
}

/// A song of exactly `bars` bars: the sample's eight bars, repeated in order, in four sections.
/// The chorus changes key, meter and tempo.
pub fn long_sample_song(bars: usize) -> Song {
    let mut song = sample_song();
    let track = &mut song.tracks[0];
    track.bars = track.bars.iter().cycle().take(bars).cloned().collect();
    song.bars = (0..bars).map(long_master_bar).collect();
    song
}

fn long_master_bar(index: usize) -> MasterBar {
    let mut bar = master_bar(96, Key::E_MINOR);
    if index >= 10 {
        bar.key = Key::new(-1, Mode::Minor).expect("one flat is a key");
        // Cut time lasts as long as 4/4, so the repeated bars still fill it.
        bar.meter = TimeSignature {
            numerator: 2,
            denominator: 2,
        };
        bar.tempo_bpm = 112;
    }
    bar.section = match index {
        0 => Some("Intro".into()),
        4 => Some("Verse".into()),
        10 => Some("Chorus".into()),
        18 => Some("Outro".into()),
        _ => None,
    };
    bar
}

/// A 4/4 bar without a section.
fn master_bar(tempo_bpm: u16, key: Key) -> MasterBar {
    MasterBar {
        meter: TimeSignature::COMMON,
        key,
        tempo_bpm,
        section: None,
        repeat_start: false,
        repeat_end: None,
        ending: Default::default(),
    }
}

fn sample_bars() -> Vec<Bar> {
    vec![
        // Bar 1: eight eighths.
        bar(vec![
            note(8, &[(5, 9)]),
            note(8, &[(4, 7)]),
            note(8, &[(4, 10)]),
            note(8, &[(3, 10)]),
            note(8, &[(5, 10)]),
            note(8, &[(4, 9)]),
            note(8, &[(3, 8)]),
            note(8, &[(2, 7)]),
        ]),
        // Bar 2: a chord half, an eighth, an eighth, a quarter.
        bar(vec![
            note(2, &[(5, 7), (4, 9), (3, 9), (2, 8)]),
            note(8, &[(3, 7)]),
            note(8, &[(3, 9)]),
            note(4, &[(2, 8)]),
        ]),
        // Bar 3: a quarter, three triplet eighths, a quarter, two eighths.
        bar(vec![
            note(4, &[(4, 9)]),
            triplet(8, &[(2, 8)]),
            triplet(8, &[(2, 10)]),
            triplet(8, &[(2, 8)]),
            note(4, &[(3, 9)]),
            note(8, &[(2, 7)]),
            note(8, &[(3, 9)]),
        ]),
        // Bar 4: deliberately holds 7/8 in a 4/4 meter.
        bar(vec![
            note(4, &[(4, 9)]),
            note(4, &[(3, 8)]),
            note(4, &[(3, 9)]),
            note(8, &[(2, 8)]),
        ]),
        // Bar 5: eight eighths, with one muted string.
        bar(vec![
            note(8, &[(5, 7)]),
            note(8, &[(5, 7)]),
            note(8, &[(5, 10)]),
            muted(8, 5),
            note(8, &[(4, 7)]),
            note(8, &[(5, 7)]),
            note(8, &[(4, 9)]),
            note(8, &[(4, 7)]),
        ]),
        // Bar 6: a quarter, a half, a quarter.
        bar(vec![
            note(4, &[(3, 9)]),
            note(2, &[(2, 10)]),
            note(4, &[(2, 8)]),
        ]),
        // Bar 7: eight eighths walking down and back up.
        bar(vec![
            note(8, &[(5, 7)]),
            note(8, &[(4, 9)]),
            note(8, &[(3, 9)]),
            note(8, &[(2, 8)]),
            note(8, &[(1, 7)]),
            note(8, &[(2, 8)]),
            note(8, &[(3, 9)]),
            note(8, &[(4, 9)]),
        ]),
        // Bar 8: a whole-note chord.
        bar(vec![note(1, &[(5, 7), (4, 9), (3, 9)])]),
    ]
}

fn bar(beats: Vec<Beat>) -> Bar {
    Bar {
        voices: vec![Voice { beats }],
    }
}

/// One beat holding the given `(string, fret)` pairs at `denominator` of a whole note.
fn note(denominator: i64, strings: &[(u8, u8)]) -> Beat {
    let mut notes = strings
        .iter()
        .map(|&(string, fret)| Note::new(string, Fret::Number(fret)));
    let first = notes.next().expect("a beat needs at least one note");
    Beat {
        duration: Duration::plain(denominator),
        content: BeatContent::Notes {
            first,
            others: notes.collect(),
        },
        marks: Default::default(),
    }
}

/// A member of a 3:2 triplet written as `denominator`.
fn triplet(denominator: i64, strings: &[(u8, u8)]) -> Beat {
    let mut beat = note(denominator, strings);
    beat.duration.tuplets = Tuplet::TRIPLET.into();
    beat
}

/// One beat with a muted string at `denominator` of a whole note.
fn muted(denominator: i64, string: u8) -> Beat {
    Beat {
        duration: Duration::plain(denominator),
        content: BeatContent::Notes {
            first: Note::new(string, Fret::Muted),
            others: Vec::new(),
        },
        marks: Default::default(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::Fraction;

    #[test]
    fn new_document_song_is_a_blank_four_bar_guitar_part() {
        let song = new_document_song();
        assert_eq!(song.title, "");
        assert_eq!(song.subtitle, "");
        assert_eq!(song.bars, vec![master_bar(120, Key::C_MAJOR); 4]);
        assert_eq!(song.tracks.len(), 1);
        let track = &song.tracks[0];
        assert_eq!(track.name, "Guitar");
        assert_eq!(track.tuning, Tuning::STANDARD);
        assert_eq!(track.bars.len(), 4);
        for bar in &track.bars {
            assert_eq!(*bar, Bar::empty());
        }
    }

    fn bar_total(bar: &Bar) -> Fraction {
        bar.voices[0]
            .beats
            .iter()
            .fold(Fraction::ZERO, |sum, beat| sum + beat.duration.length())
    }

    fn tokens(bar: &Bar) -> Vec<Vec<String>> {
        bar.voices[0]
            .beats
            .iter()
            .map(|beat| {
                beat.content
                    .notes()
                    .map(|note| match note.fret {
                        Fret::Number(n) => format!("{}:{}", note.string, n),
                        Fret::Muted => format!("{}:x", note.string),
                    })
                    .collect()
            })
            .collect()
    }

    fn expected_tokens() -> Vec<Vec<Vec<&'static str>>> {
        vec![
            vec![
                vec!["5:9"],
                vec!["4:7"],
                vec!["4:10"],
                vec!["3:10"],
                vec!["5:10"],
                vec!["4:9"],
                vec!["3:8"],
                vec!["2:7"],
            ],
            vec![
                vec!["5:7", "4:9", "3:9", "2:8"],
                vec!["3:7"],
                vec!["3:9"],
                vec!["2:8"],
            ],
            vec![
                vec!["4:9"],
                vec!["2:8"],
                vec!["2:10"],
                vec!["2:8"],
                vec!["3:9"],
                vec!["2:7"],
                vec!["3:9"],
            ],
            vec![vec!["4:9"], vec!["3:8"], vec!["3:9"], vec!["2:8"]],
            vec![
                vec!["5:7"],
                vec!["5:7"],
                vec!["5:10"],
                vec!["5:x"],
                vec!["4:7"],
                vec!["5:7"],
                vec!["4:9"],
                vec!["4:7"],
            ],
            vec![vec!["3:9"], vec!["2:10"], vec!["2:8"]],
            vec![
                vec!["5:7"],
                vec!["4:9"],
                vec!["3:9"],
                vec!["2:8"],
                vec!["1:7"],
                vec!["2:8"],
                vec!["3:9"],
                vec!["4:9"],
            ],
            vec![vec!["5:7", "4:9", "3:9"]],
        ]
    }

    #[test]
    fn header_and_track_metadata_match_the_design() {
        let song = sample_song();
        assert_eq!(song.title, "Night Signal");
        assert_eq!(song.subtitle, "Study for lead guitar");
        assert_eq!(song.bars.len(), 8);
        assert!(
            song.bars
                .iter()
                .all(|bar| bar.tempo_bpm == 96 && bar.key == Key::E_MINOR)
        );
        assert_eq!(song.bars[0].section.as_deref(), Some("Intro"));
        assert_eq!(song.tracks.len(), 1);
        let track = &song.tracks[0];
        assert_eq!(track.name, "Lead guitar · clean electric");
        assert_eq!(track.tuning, Tuning::STANDARD);
        assert_eq!(track.bars.len(), 8);
        for (bar, master) in track.bars.iter().zip(&song.bars) {
            assert_eq!(master.meter, TimeSignature::COMMON);
            assert_eq!(bar.voices.len(), 1);
        }
    }

    #[test]
    fn bars_match_the_fixture_sequence_and_durations() {
        let song = sample_song();
        let expected = expected_tokens();
        let durations = [
            vec![8, 8, 8, 8, 8, 8, 8, 8],
            vec![2, 8, 8, 4],
            vec![4, 12, 12, 12, 4, 8, 8],
            vec![4, 4, 4, 8],
            vec![8, 8, 8, 8, 8, 8, 8, 8],
            vec![4, 2, 4],
            vec![8, 8, 8, 8, 8, 8, 8, 8],
            vec![1],
        ];
        for (index, bar) in song.tracks[0].bars.iter().enumerate() {
            let actual: Vec<Vec<String>> = tokens(bar);
            let expected: Vec<Vec<String>> = expected[index]
                .iter()
                .map(|beat| beat.iter().map(|token| token.to_string()).collect())
                .collect();
            assert_eq!(actual, expected, "bar {}", index + 1);
            let actual_durations: Vec<Duration> = bar.voices[0]
                .beats
                .iter()
                .map(|beat| beat.duration)
                .collect();
            let actual_lengths: Vec<Fraction> = actual_durations
                .iter()
                .map(|duration| duration.length())
                .collect();
            let expected_lengths: Vec<Fraction> = durations[index]
                .iter()
                .map(|&denominator| Fraction::new(1, denominator.into()))
                .collect();
            assert_eq!(actual_lengths, expected_lengths, "bar {}", index + 1);
            for beat in &bar.voices[0].beats {
                assert_eq!(beat.duration.dots, 0);
            }
        }
    }

    #[test]
    fn every_bar_fills_its_meter_except_bar_four() {
        let song = sample_song();
        let totals: Vec<Fraction> = song.tracks[0].bars.iter().map(bar_total).collect();
        assert_eq!(totals[0], Fraction::new(1, 1));
        assert_eq!(totals[1], Fraction::new(1, 1));
        assert_eq!(totals[2], Fraction::new(1, 1));
        assert_eq!(totals[3], Fraction::new(7, 8));
        assert_eq!(totals[4], Fraction::new(1, 1));
        assert_eq!(totals[5], Fraction::new(1, 1));
        assert_eq!(totals[6], Fraction::new(1, 1));
        assert_eq!(totals[7], Fraction::new(1, 1));
    }

    #[test]
    fn chords_use_distinct_strings_in_range() {
        let song = sample_song();
        for (bar_index, bar) in song.tracks[0].bars.iter().enumerate() {
            for (beat_index, beat) in bar.voices[0].beats.iter().enumerate() {
                assert!(
                    beat.content.notes().next().is_some(),
                    "bar {} beat {} is empty",
                    bar_index + 1,
                    beat_index + 1
                );
                let mut seen = HashSet::new();
                for note in beat.content.notes() {
                    assert!(
                        (1..=6).contains(&note.string),
                        "bar {} beat {} string {} out of range",
                        bar_index + 1,
                        beat_index + 1,
                        note.string
                    );
                    assert!(
                        seen.insert(note.string),
                        "bar {} beat {} repeats string {}",
                        bar_index + 1,
                        beat_index + 1,
                        note.string
                    );
                    if let Fret::Number(_) = note.fret {
                        assert!(
                            song.tracks[0].tuning.sounding_midi(note).is_some(),
                            "bar {} beat {} string {} fret out of range",
                            bar_index + 1,
                            beat_index + 1,
                            note.string
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn fifth_bar_mutes_the_fifth_string() {
        let song = sample_song();
        let bar = &song.tracks[0].bars[4];
        let muted: Vec<Note> = bar.voices[0]
            .beats
            .iter()
            .flat_map(|beat| beat.content.notes())
            .filter(|note| note.fret == Fret::Muted)
            .collect();
        assert_eq!(muted, vec![Note::new(5, Fret::Muted)]);
        // Only bar 5 has a mute.
        let count: usize = song.tracks[0]
            .bars
            .iter()
            .flat_map(|bar| &bar.voices[0].beats)
            .flat_map(|beat| beat.content.notes())
            .filter(|note| note.fret == Fret::Muted)
            .count();
        assert_eq!(count, 1);
    }

    #[test]
    fn long_song_has_exactly_requested_bars() {
        for bars in [0, 8, 9, 300] {
            let song = long_sample_song(bars);
            assert_eq!(song.tracks.len(), 1);
            assert_eq!(song.tracks[0].bars.len(), bars);
            assert_eq!(song.title, "Night Signal");
        }
        assert!(long_sample_song(0).tracks[0].bars.is_empty());
        let original = sample_song();
        let song = long_sample_song(9);
        for index in 0..8 {
            assert_eq!(song.tracks[0].bars[index], original.tracks[0].bars[index]);
        }
        assert_eq!(song.tracks[0].bars[8], original.tracks[0].bars[0]);
    }

    #[test]
    fn bar_300_equals_original_bar_4() {
        let original = sample_song();
        let long = long_sample_song(300);
        assert_eq!(long.tracks[0].bars[299], original.tracks[0].bars[3]);
        for (index, bar) in long.tracks[0].bars.iter().enumerate() {
            assert_eq!(
                *bar,
                original.tracks[0].bars[index % 8],
                "bar {}",
                index + 1
            );
        }
    }
}
