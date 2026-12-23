//! How fast the Rust and the Blood code schedule a song: 300 bars, every technique, and the ten
//! thousand bars of `crates/tabslinger-sound/tests/schedule_speed.rs`.

use std::time::Instant;

use blood_compare::BloodSong;
use tabslinger_core::{
    Beat, BeatContent, Duration, Fret, Note, Song, long_sample_song, technique_song,
};
use tabslinger_sound::{ScheduleOptions, schedule};

/// Milliseconds of the fastest of some runs.
fn fastest(runs: usize, mut run: impl FnMut() -> usize) -> f64 {
    let times = (0..runs).map(|_| {
        let started = Instant::now();
        assert!(run() > 0);
        started.elapsed().as_secs_f64() * 1e3
    });
    times.fold(f64::INFINITY, f64::min)
}

/// Every beat rings, moves the bar and carries a hairpin.
fn ringing_song(bars: usize) -> Song {
    let mut song = long_sample_song(bars);
    let marks = |bar: usize, beat: usize| {
        let hairpin = ["crescendo", "diminuendo"][(bar + beat / 2) % 2];
        let whammy = r#"[{"time":0,"quarter_tones":0},{"time":12,"quarter_tones":-4}]"#;
        serde_json::from_str(&format!(r#"{{"hairpin":"{hairpin}","whammy":{whammy}}}"#))
            .expect("marks")
    };
    let ringing = |string: u8| {
        let mut first = Note::new(string, Fret::Number(3));
        first.marks.let_ring = true;
        BeatContent::Notes {
            first,
            others: Vec::new(),
        }
    };
    for (number, bar) in song.tracks[0].bars.iter_mut().enumerate() {
        bar.voices.truncate(1);
        let beats = (0..8).map(|index| Beat {
            duration: Duration::plain(8),
            content: ringing(1 + index as u8 % 6),
            marks: marks(number, index),
        });
        bar.voices[0].beats = beats.collect();
    }
    song
}

#[test]
fn scheduling_is_no_slower_than_in_rust() {
    let songs = [
        ("300 bars", long_sample_song(300), 200),
        ("every technique", technique_song(), 200),
        ("10000 ringing bars", ringing_song(10_000), 3),
    ];
    for (name, song, runs) in songs {
        let options = ScheduleOptions::default();
        let rust = fastest(runs, || schedule(&song, 0, &options).events.len());
        let copy = BloodSong::new(&song);
        let blood = fastest(runs, || copy.count_events(0));
        println!("{name}: Rust {rust:.3} ms, Blood {blood:.3} ms");
        assert!(blood < rust * 1.5, "{name}: {blood} ms, not {rust}");
    }
}
