//! What the engine tests share.

use tabslinger_core::{OpenDocument, Song};
use tabslinger_sound::{Command, PlaybackSource, SongPos, Speed};

pub const RATE: u32 = 44_100;

/// What a playback is built from: `song` with the ids of `open`'s bars and tracks.
pub fn source<'a>(open: &OpenDocument, song: &'a Song) -> PlaybackSource<'a> {
    let document = open.document();
    PlaybackSource {
        song,
        document: 1,
        tracks: (0..song.tracks.len())
            .filter_map(|track| document.track_id(track))
            .collect(),
        bars: (0..song.bars.len())
            .filter_map(|bar| document.bar_id(bar))
            .collect(),
        speed: Speed::default(),
        range: None::<(SongPos, Option<SongPos>)>,
        seed: 7,
    }
}

pub fn play(from: f64) -> Command {
    Command::Play {
        from,
        count_in: false,
    }
}
