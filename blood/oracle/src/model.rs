//! The values of the song model as JSON, and exact time.

use std::collections::BTreeSet;
use std::io;

use serde::Serialize;
use tabslinger_core::{Fraction, sample_song, technique_song, tuplet_groups};

use crate::writer::Golden;

fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("a value that can be written")
}

pub fn write() -> io::Result<()> {
    let songs = [sample_song(), technique_song()];
    let voices = || {
        let tracks = songs.iter().flat_map(|song| &song.tracks);
        tracks
            .flat_map(|track| &track.bars)
            .flat_map(|bar| &bar.voices)
    };
    let beats = || voices().flat_map(|voice| &voice.beats);

    let note_marks: BTreeSet<String> = beats()
        .flat_map(|beat| beat.content.notes())
        .map(|note| json(&note.marks))
        .collect();
    let beat_marks: BTreeSet<String> = beats().map(|beat| json(&beat.marks)).collect();

    // base, dots, tuplets, then the length.
    let durations: BTreeSet<String> = beats()
        .map(|beat| beat.duration)
        .map(|d| format!("{}|{}|{}|{}", d.base, d.dots, d.tuplets, d.length()))
        .collect();

    // Tuplets of each beat, then "level first last n m" for each group.
    let groups: BTreeSet<String> = voices()
        .map(|voice| {
            let beats = voice.beats.iter().map(|beat| {
                let d = beat.duration;
                format!("{} {} {}", d.base, d.dots, d.tuplets)
            });
            let groups = tuplet_groups(voice);
            let groups = groups.iter().map(|g| {
                format!(
                    "{} {} {} {} {}",
                    g.level, g.first_beat, g.last_beat, g.n, g.m
                )
            });
            let (beats, groups): (Vec<_>, Vec<_>) = (beats.collect(), groups.collect());
            format!("{}|{}", beats.join(","), groups.join(","))
        })
        .collect();

    // a, b, a+b, a-b, a*b, a/b and how a compares to b.
    let terms = [
        (0, 1),
        (1, 3),
        (-3, 8),
        (5, 7),
        (31, 32),
        (7, 28_385_280),
        (-32, 1),
    ];
    let terms = terms.map(|(n, d)| Fraction::new(n, d));
    let arithmetic: Vec<String> = terms
        .iter()
        .flat_map(|&a| terms.iter().map(move |&b| (a, b)))
        .filter(|(_, b)| *b != Fraction::ZERO)
        .map(|(a, b)| {
            let results = [a, b, a + b, a - b, a * b, a / b].map(|f| f.to_string());
            format!("{}|{:?}", results.join("|"), a.cmp(&b))
        })
        .collect();

    let mut golden = Golden::new("core", "Values of the song model.");
    golden.strings("GOLDEN_NOTE_MARKS", &Vec::from_iter(note_marks));
    golden.strings("GOLDEN_BEAT_MARKS", &Vec::from_iter(beat_marks));
    golden.strings("GOLDEN_DURATIONS", &Vec::from_iter(durations));
    golden.strings("GOLDEN_TUPLET_GROUPS", &Vec::from_iter(groups));
    golden.strings("GOLDEN_ARITHMETIC", &arithmetic);
    golden.save("core/golden/model_golden_tests.blood")
}
