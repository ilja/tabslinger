//! Which bars hold new content after an edit, for fill warnings. Inserting and deleting bars
//! moves bars without changing them, so each bar remembers where it came from.

use crate::{Bar, BarRef, Command, Song, Touched};

/// For every bar and track of a song, its index in the song it was edited from; None for a new
/// one.
#[derive(Clone, Debug)]
pub(crate) struct BarOrigins {
    bars: Vec<Option<usize>>,
    tracks: Vec<Option<usize>>,
}

impl BarOrigins {
    pub(crate) fn unmoved(song: &Song) -> Self {
        Self {
            bars: (0..song.bars.len()).map(Some).collect(),
            tracks: (0..song.tracks.len()).map(Some).collect(),
        }
    }

    /// Follow `command`, which ran without error.
    pub(crate) fn follow(&mut self, command: &Command) {
        let index = |number: u32| usize::try_from(number - 1).expect("index fits usize");
        let size = |count: u32| usize::try_from(count).expect("count fits usize");
        match command {
            Command::InsertBars(command) => {
                let at = index(command.bar);
                self.bars
                    .splice(at..at, std::iter::repeat_n(None, size(command.count)));
            }
            Command::DeleteBars(command) => {
                let at = index(command.bar);
                self.bars.drain(at..at + size(command.count));
            }
            Command::AddTrack(command) => {
                let at = command.at.map_or(self.tracks.len(), index);
                self.tracks.insert(at, None);
            }
            Command::DeleteTrack(command) => {
                self.tracks.remove(index(command.track));
            }
            Command::DuplicateTrack(command) => {
                self.tracks.insert(index(command.track) + 1, None);
            }
            Command::MoveTrack(command) => {
                let track = self.tracks.remove(index(command.track));
                self.tracks.insert(index(command.to), track);
            }
            _ => {}
        }
    }

    /// The way back: origins of the parts of `edited_from`, the song that was edited.
    pub(crate) fn inverted(&self, edited_from: &Song) -> Self {
        let invert = |origins: &[Option<usize>], len: usize| {
            let mut inverted = vec![None; len];
            for (now, origin) in origins.iter().enumerate() {
                if let Some(origin) = origin {
                    inverted[*origin] = Some(now);
                }
            }
            inverted
        };
        Self {
            bars: invert(&self.bars, edited_from.bars.len()),
            tracks: invert(&self.tracks, edited_from.tracks.len()),
        }
    }

    /// Each bar's index in the song that was edited, in the new order.
    pub(crate) fn bars(&self) -> &[Option<usize>] {
        &self.bars
    }

    /// Each track's index in the song that was edited, in the new order.
    pub(crate) fn tracks(&self) -> &[Option<usize>] {
        &self.tracks
    }

    /// Tracks were added, removed or reordered since a song with `before` tracks.
    pub(crate) fn tracks_moved(&self, before: usize) -> bool {
        !self.tracks.iter().copied().eq((0..before).map(Some))
    }

    /// The bars of `after` that are new, or differ in content or meter from their origin. A new
    /// track counts only where it holds something.
    pub(crate) fn changed(&self, before: &Song, after: &Song) -> Touched {
        let mut changed = Vec::new();
        for (track, (data, origin_track)) in after.tracks.iter().zip(&self.tracks).enumerate() {
            for (bar, content) in data.bars.iter().enumerate() {
                let same = match origin_track {
                    None => *content == Bar::empty(),
                    Some(origin_track) => self.bars[bar].is_some_and(|origin| {
                        before.tracks[*origin_track].bars[origin] == *content
                            && before.bars[origin].meter == after.bars[bar].meter
                    }),
                };
                if !same {
                    changed.push(BarRef { track, bar });
                }
            }
        }
        Touched::Bars(changed)
    }
}
