//! Ids that stay with a track or a bar while others are added, removed or reordered, so that
//! an open lens or dialog can follow what it was opened on.

/// A track of one open document.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct TrackId(u64);

/// A bar of one open document, on every track.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct BarId(u64);

/// One id per track or bar, in song order.
#[derive(Clone, Debug)]
pub(super) struct PartIds {
    ids: Vec<u64>,
    next: u64,
}

impl PartIds {
    pub(super) fn new(count: usize) -> Self {
        let next = count as u64;
        Self {
            ids: (0..next).collect(),
            next,
        }
    }

    pub(super) fn all(&self) -> &[u64] {
        &self.ids
    }

    /// `origins` gives each part's index before an edit; None is a new part.
    pub(super) fn follow(&mut self, origins: &[Option<usize>]) {
        let ids = origins.iter().map(|origin| match origin {
            Some(origin) => self.ids[*origin],
            None => {
                self.next += 1;
                self.next - 1
            }
        });
        self.ids = ids.collect();
    }
}

impl super::Document {
    /// The id of the track at zero-based `index`.
    pub fn track_id(&self, index: usize) -> Option<TrackId> {
        self.track_ids.all().get(index).copied().map(TrackId)
    }

    /// Where the track is now; None when it is gone.
    pub fn track_index(&self, id: TrackId) -> Option<usize> {
        self.track_ids.all().iter().position(|&known| known == id.0)
    }

    /// The id of the bar at zero-based `index`.
    pub fn bar_id(&self, index: usize) -> Option<BarId> {
        self.bar_ids.all().get(index).copied().map(BarId)
    }

    /// Where the bar is now; None when it is gone.
    pub fn bar_index(&self, id: BarId) -> Option<usize> {
        self.bar_ids.all().iter().position(|&known| known == id.0)
    }
}
