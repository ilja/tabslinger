//! Which bars hold new content after an edit, for fill warnings. Inserting and deleting bars
//! moves bars without changing them, so each bar remembers where it came from.

use crate::{BarRef, Command, Song, Touched};

/// For every bar of a song, its index in the song it was edited from; None for a new bar.
#[derive(Clone, Debug)]
pub(crate) struct BarOrigins(Vec<Option<usize>>);

impl BarOrigins {
    pub(crate) fn unmoved(bars: usize) -> Self {
        Self((0..bars).map(Some).collect())
    }

    /// Follow `command`, which ran without error.
    pub(crate) fn follow(&mut self, command: &Command) {
        let index = |bar: u32| usize::try_from(bar - 1).expect("bar index fits usize");
        let size = |count: u32| usize::try_from(count).expect("count fits usize");
        match command {
            Command::InsertBars(command) => {
                let at = index(command.bar);
                self.0
                    .splice(at..at, std::iter::repeat_n(None, size(command.count)));
            }
            Command::DeleteBars(command) => {
                let at = index(command.bar);
                self.0.drain(at..at + size(command.count));
            }
            _ => {}
        }
    }

    /// The way back: origins of the `bars` bars of the song that was edited.
    pub(crate) fn inverted(&self, bars: usize) -> Self {
        let mut inverted = vec![None; bars];
        for (now, origin) in self.0.iter().enumerate() {
            if let Some(origin) = origin {
                inverted[*origin] = Some(now);
            }
        }
        Self(inverted)
    }

    /// The bars of `after` that are new, or differ in content or meter from their origin.
    pub(crate) fn changed(&self, before: &Song, after: &Song) -> Touched {
        let mut changed = Vec::new();
        for (track, data) in after.tracks.iter().enumerate() {
            for (bar, content) in data.bars.iter().enumerate() {
                let same = self.0[bar].is_some_and(|origin| {
                    let old = before.tracks.get(track).map(|track| &track.bars[origin]);
                    old == Some(content) && before.bars[origin].meter == after.bars[bar].meter
                });
                if !same {
                    changed.push(BarRef { track, bar });
                }
            }
        }
        Touched::Bars(changed)
    }
}
