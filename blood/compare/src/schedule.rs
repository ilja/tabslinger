//! The schedule ported to Blood: songs go over as files, and events come back as rows of numbers.

use tabslinger_core::{Song, encode_song};
use tabslinger_sound::{ScheduleOptions, SongPos, TrackEvents};

use crate::{Rows, check_trap, untrapped};

mod ffi {
    unsafe extern "C" {
        pub fn tsc_song_new(text: *const u8, len: usize) -> u64;
        pub safe fn tsc_song_free(h: u64) -> bool;
        pub fn tsc_schedule(
            song: u64,
            track: u64,
            from: *const i64,
            from_len: usize,
            to: *const i64,
            to_len: usize,
            speed: f64,
        ) -> u64;
        pub safe fn tsc_schedule_count(song: u64, track: u64) -> u64;
        pub safe fn tsc_events_free(h: u64) -> bool;
        pub fn tsc_events_counts(h: u64, out: *mut u64, len: usize);
        pub fn tsc_events_rows(h: u64, out: *mut f64, len: usize);
    }
}

/// A song on the Blood side.
pub struct BloodSong(pub(crate) u64);

impl BloodSong {
    pub fn new(song: &Song) -> Self {
        let text = encode_song(song);
        // SAFETY: the pointer and the length are those of `text`.
        let handle = untrapped(unsafe { ffi::tsc_song_new(text.as_ptr(), text.len()) });
        assert_ne!(handle, 0, "Blood cannot read the song");
        Self(handle)
    }

    /// The events of a track as [`event_rows`] gives them.
    pub fn schedule(&self, track: usize, options: ScheduleOptions, speed: f64) -> EventRows {
        let from = place_row(options.from);
        let to = options.to.map(place_row);
        let to = to.as_ref().map_or(&[][..], |to| to);
        // SAFETY: every pointer comes with its own length.
        let handle = untrapped(unsafe {
            ffi::tsc_schedule(
                self.0,
                track as u64,
                from.as_ptr(),
                from.len(),
                to.as_ptr(),
                to.len(),
                speed,
            )
        });
        assert_ne!(handle, 0, "no handle left");
        let mut counts = [0; 4];
        // SAFETY: as above.
        unsafe { ffi::tsc_events_counts(handle, counts.as_mut_ptr(), counts.len()) };
        check_trap();
        let [events, sounds, volume, wah] = counts.map(|count| count as usize);
        let mut rows = vec![f64::NAN; 1 + 10 * events + 2 * sounds + 3 * (volume + wah)];
        // SAFETY: as above.
        unsafe { ffi::tsc_events_rows(handle, rows.as_mut_ptr(), rows.len()) };
        check_trap();
        ffi::tsc_events_free(handle);
        EventRows { counts, rows }
    }
}

impl BloodSong {
    /// Schedules a track and returns only how many events it has.
    pub fn count_events(&self, track: usize) -> usize {
        untrapped(ffi::tsc_schedule_count(self.0, track as u64)) as usize
    }
}

impl Drop for BloodSong {
    fn drop(&mut self) {
        ffi::tsc_song_free(self.0);
    }
}

pub(crate) fn place_row(place: SongPos) -> [i64; 3] {
    let part = |part: i128| i64::try_from(part).expect("a place of a song");
    [
        place.bar as i64,
        part(place.pos.numer()),
        part(place.pos.denom()),
    ]
}

/// How many events, sound changes, volume and wah points there are, and all their numbers.
#[derive(Debug, PartialEq)]
pub struct EventRows {
    pub counts: [u64; 4],
    pub rows: Vec<f64>,
}

pub fn event_rows(track: &TrackEvents) -> EventRows {
    let mut parts = Rows::default();
    parts.add(track);
    let counts = [
        track.events.len(),
        track.sounds.len(),
        track.volume.len(),
        track.wah.len(),
    ];
    let mut rows = vec![track.end];
    for part in [parts.events, parts.sounds, parts.volume, parts.wah] {
        rows.extend(part);
    }
    EventRows {
        counts: counts.map(|count| count as u64),
        rows,
    }
}
