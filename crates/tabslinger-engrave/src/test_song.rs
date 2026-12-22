//! Songs for the tests: 4/4 bars in E minor at 96 bpm.

use tabslinger_core::{
    Bar, BeatContent, Key, MasterBar, NoteMarks, Song, TimeSignature, Track, Tuning,
};

pub(crate) fn masters(count: usize) -> Vec<MasterBar> {
    let master = MasterBar {
        meter: TimeSignature::COMMON,
        key: Key::E_MINOR,
        tempo_bpm: 96,
        section: None,
        repeat_start: false,
        repeat_end: None,
        ending: Default::default(),
        swing: Default::default(),
        start_sign: None,
        end_sign: None,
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
            mix: Default::default(),
            bars,
        }],
    }
}

/// The sample with every technique taken off, for tests of spacing and notation.
pub(crate) fn plain_sample() -> Song {
    let mut song = tabslinger_core::sample_song();
    let beats = song.tracks[0]
        .bars
        .iter_mut()
        .flat_map(|bar| &mut bar.voices)
        .flat_map(|voice| &mut voice.beats);
    for beat in beats {
        beat.marks = Default::default();
        if let BeatContent::Notes { first, others } = &mut beat.content {
            for note in std::iter::once(first).chain(others) {
                note.marks = NoteMarks::NONE;
            }
        }
    }
    song
}
