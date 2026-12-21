//! Songs for the tests: 4/4 bars in E minor at 96 bpm.

use tabslinger_core::{Bar, Key, MasterBar, Song, TimeSignature, Track, Tuning};

pub(crate) fn masters(count: usize) -> Vec<MasterBar> {
    let master = MasterBar {
        meter: TimeSignature::COMMON,
        key: Key::E_MINOR,
        tempo_bpm: 96,
        section: None,
        repeat_start: false,
        repeat_end: None,
        ending: Default::default(),
    };
    vec![master; count]
}

/// One standard-tuned track with these bars.
pub(crate) fn song(bars: Vec<Bar>) -> Song {
    Song {
        voices_enabled: false,
        title: "Test".to_string(),
        subtitle: String::new(),
        artist: String::new(),
        bars: masters(bars.len()),
        tracks: vec![Track {
            name: "Guitar".to_string(),
            instrument: String::new(),
            tuning: Tuning::STANDARD,
            capo: 0,
            bars,
        }],
    }
}
