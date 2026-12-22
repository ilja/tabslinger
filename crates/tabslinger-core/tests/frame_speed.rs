//! What a redraw reads of a long song must not grow with the square of its length, nor be
//! rebuilt while nothing changed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tabslinger_core::{Document, EditorKey, EditorSession, Song, sample_song};

fn long_song(bars: usize) -> Song {
    let mut song = sample_song();
    song.bars = song.bars.iter().cycle().take(bars).cloned().collect();
    let track = &mut song.tracks[0];
    track.bars = track.bars.iter().cycle().take(bars).cloned().collect();
    song
}

#[test]
fn a_redraw_of_a_long_selection_reads_the_targets_it_has() {
    let mut session = EditorSession::new(Document::new(long_song(1000)));
    session.press(EditorKey::SelectAll).expect("select all");

    let start = Instant::now();
    let first = session.targets();
    // Far above the linear cost in a debug build, far below the quadratic one.
    assert!(start.elapsed() < Duration::from_secs(3));
    assert!(Arc::ptr_eq(&first, &session.targets()));

    session.press(EditorKey::Right).expect("a key");
    let moved = session.targets();
    assert!(!Arc::ptr_eq(&first, &moved));
    assert!(!moved.selection);
}
