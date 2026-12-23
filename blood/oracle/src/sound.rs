//! The events of the sample songs and of seeded random ones.

use std::io;

use tabslinger_core::{Song, decode_song, long_sample_song, sample_song, technique_song};
use tabslinger_sound::{EventKind, Harmonic, ScheduleOptions, TrackEvents, schedule};

use crate::random_song::random_song;
use crate::writer::Golden;

/// The Blood tests hold those of the first random songs that are no longer than this.
const KEPT_SEEDS: u64 = 60;
const KEPT_BYTES: usize = 6_000;

/// What the test `the_sample_song_events` of the Rust schedule compares with.
const SAMPLE_SNAPSHOT: &str = include_str!(
    "../../../crates/tabslinger-sound/tests/snapshots/sample__the_sample_song_events.snap"
);

/// FNV-1a over whole words.
struct Sum(u64);

impl Sum {
    fn add(&mut self, value: f64) {
        self.0 = (self.0 ^ value.to_bits()).wrapping_mul(0x100_0000_01b3);
    }
}

/// The kind counted from 0, then its fields in order; a switch is 0 or 1 and none is -1.
fn numbers(kind: EventKind) -> Vec<f64> {
    let flag = |on: bool| f64::from(u8::from(on));
    match kind {
        EventKind::Pick(pick) => {
            let harmonic = match pick.harmonic {
                None => -1.0,
                Some(Harmonic::Touched { node }) => node,
                Some(Harmonic::Pinch) => 1.0,
                Some(Harmonic::Semi) => 2.0,
                Some(Harmonic::Feedback) => 3.0,
            };
            let style = f64::from(pick.style as u8);
            let (pitch, velocity) = (pick.pitch, pick.velocity);
            vec![
                0.0,
                pitch,
                velocity,
                pick.mute,
                style,
                flag(pick.dead),
                harmonic,
            ]
        }
        EventKind::Hammer { pitch, velocity } => vec![1.0, pitch, velocity],
        EventKind::Slide { pitch, over } => vec![2.0, pitch, over],
        EventKind::Bend { semitones, over } => vec![3.0, semitones, over],
        EventKind::Mute { depth } => vec![4.0, depth],
        EventKind::Release => vec![5.0],
        EventKind::Damp => vec![6.0],
        EventKind::Scrape {
            up,
            over,
            velocity,
            pitch,
        } => vec![7.0, flag(up), over, velocity, pitch],
    }
}

fn add_events(sum: &mut Sum, track: &TrackEvents) {
    for event in &track.events {
        sum.add(event.at);
        sum.add(event.string as f64);
        numbers(event.kind).into_iter().for_each(|n| sum.add(n));
    }
    for change in &track.sounds {
        sum.add(change.at);
        sum.add(f64::from(change.sound as u8));
    }
    for point in track.volume.iter().chain(&track.wah) {
        sum.add(point.at);
        sum.add(point.value.unwrap_or(-1.0));
    }
    sum.add(track.end);
}

/// How many events all tracks have, and the sum of all their numbers.
fn summary(song: &Song) -> String {
    let mut sum = Sum(0xcbf2_9ce4_8422_2325);
    let mut count = 0;
    for track in 0..song.tracks.len() {
        let events = schedule(song, track, &ScheduleOptions::default());
        count += events.events.len();
        add_events(&mut sum, &events);
    }
    format!("{count} {}", sum.0)
}

pub fn write() -> io::Result<()> {
    let mut golden = Golden::new("sound", "Events of songs: one in full, and sums.");
    // Its header, up to the second "---", belongs to the snapshot tool.
    let sample = SAMPLE_SNAPSHOT.splitn(3, "---\n").last();
    golden.strings(
        "GOLDEN_SAMPLE_EVENTS",
        &[sample.expect("a snapshot").into()],
    );
    let songs = [sample_song(), long_sample_song(300), technique_song()];
    let sums: Vec<String> = songs.iter().map(summary).collect();
    golden.strings("GOLDEN_SONG_SUMS", &sums);

    let texts = (0..KEPT_SEEDS).map(|seed| random_song(seed).to_string());
    let kept = texts.filter(|text| text.len() <= KEPT_BYTES);
    let songs = kept.map(|text| {
        let sum = summary(&decode_song(&text).expect("a song"));
        (text, sum)
    });
    let (texts, sums): (Vec<String>, Vec<String>) = songs.unzip();
    golden.strings("GOLDEN_RANDOM_SONGS", &texts);
    golden.strings("GOLDEN_RANDOM_SUMS", &sums);
    golden.save("sound/golden/events_golden_tests.blood")
}
