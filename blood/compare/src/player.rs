//! The engine, the export and the WAV bytes ported to Blood.

use tabslinger_sound::{AmpSound, SongPos};

use crate::schedule::place_row;
use crate::{BloodSong, check_trap, untrapped};

mod ffi {
    unsafe extern "C" {
        pub safe fn tsc_player_new(sample_rate: u32) -> u64;
        pub safe fn tsc_player_free(h: u64) -> bool;
        pub fn tsc_player_render(h: u64, out: *mut f32, len: usize) -> u64;
        pub fn tsc_player_status(h: u64, out: *mut u64, len: usize);
        pub safe fn tsc_player_command(h: u64, code: u32, value: f64, flag: bool);
        pub fn tsc_player_load(
            h: u64,
            song: u64,
            document: u64,
            tracks: *const u64,
            tracks_len: usize,
            bars: *const u64,
            bars_len: usize,
            speed: f64,
            ranged: bool,
            from: *const i64,
            from_len: usize,
            to: *const i64,
            to_len: usize,
            seed: u64,
            sample_rate: u32,
        );
        pub safe fn tsc_player_preview(
            h: u64,
            fresh: bool,
            distorted: bool,
            string: u64,
            pitch: f64,
            velocity: f64,
            sample_rate: u32,
        );
        pub fn tsc_export_new(
            song: u64,
            chosen: bool,
            tracks: *const u64,
            tracks_len: usize,
            from: *const i64,
            from_len: usize,
            to: *const i64,
            to_len: usize,
            seed: u64,
            sample_rate: u32,
        ) -> u64;
        pub safe fn tsc_export_free(h: u64) -> bool;
        pub fn tsc_export_render(h: u64, side_by_side: bool, out: *mut f32, len: usize) -> u64;
        pub fn tsc_wav(
            deep: bool,
            sample_rate: u32,
            samples: *const f32,
            samples_len: usize,
            out: *mut u8,
            out_len: usize,
        ) -> u64;
    }
}

/// A command without a song or a note.
#[derive(Clone, Copy, Debug)]
pub enum Simple {
    Play { from: f64, count_in: bool },
    Resume,
    Pause,
    Stop,
    Seek(f64),
    Loop(bool),
    Metronome(bool),
    Volume(u8),
    Listen(Option<AmpSound>),
}

/// A part of the song to play or export: from a place to another, or to the end.
pub type Range = (SongPos, Option<SongPos>);

fn range_rows(range: Option<Range>) -> (Vec<i64>, Vec<i64>) {
    let (from, to) = range.unwrap_or_default();
    let to = to.map(place_row).map_or(Vec::new(), |to| to.to_vec());
    (place_row(from).to_vec(), to)
}

/// An engine with its remote.
pub struct BloodPlayer {
    handle: u64,
    sample_rate: u32,
}

impl BloodPlayer {
    pub fn new(sample_rate: u32) -> Self {
        let handle = untrapped(ffi::tsc_player_new(sample_rate));
        assert_ne!(handle, 0, "no handle left");
        Self {
            handle,
            sample_rate,
        }
    }

    /// Renders and returns how many heap allocations that made.
    pub fn render(&mut self, out: &mut [[f32; 2]]) -> u64 {
        let flat = out.as_flattened_mut();
        // SAFETY: the pointer and the length are those of `flat`, which nothing else uses.
        untrapped(unsafe { ffi::tsc_player_render(self.handle, flat.as_mut_ptr(), flat.len()) })
    }

    /// The state in the order of `PlayState`, the last command taken and the frame.
    pub fn status(&self) -> [u64; 3] {
        let mut status = [0; 3];
        // SAFETY: the pointer and the length are those of `status`.
        unsafe { ffi::tsc_player_status(self.handle, status.as_mut_ptr(), status.len()) };
        check_trap();
        status
    }

    pub fn send(&mut self, command: Simple) {
        let (code, value, flag) = match command {
            Simple::Play { from, count_in } => (0, from, count_in),
            Simple::Resume => (1, 0.0, false),
            Simple::Pause => (2, 0.0, false),
            Simple::Stop => (3, 0.0, false),
            Simple::Seek(seconds) => (4, seconds, false),
            Simple::Loop(on) => (5, 0.0, on),
            Simple::Metronome(on) => (6, 0.0, on),
            Simple::Volume(volume) => (7, volume.into(), false),
            Simple::Listen(sound) => (8, sound.map_or(-1.0, |sound| sound as i32 as f64), false),
        };
        ffi::tsc_player_command(self.handle, code, value, flag);
        check_trap();
    }

    /// Loads `song`, whose tracks and bars go by these numbers.
    #[expect(clippy::too_many_arguments, reason = "the fields of a playback source")]
    pub fn load(
        &mut self,
        song: &BloodSong,
        document: u64,
        tracks: &[u64],
        bars: &[u64],
        speed: f64,
        range: Option<Range>,
        seed: u64,
    ) {
        let (from, to) = range_rows(range);
        // SAFETY: every pointer comes with the length of its own live slice.
        unsafe {
            ffi::tsc_player_load(
                self.handle,
                song.0,
                document,
                tracks.as_ptr(),
                tracks.len(),
                bars.as_ptr(),
                bars.len(),
                speed,
                range.is_some(),
                from.as_ptr(),
                from.len(),
                to.as_ptr(),
                to.len(),
                seed,
                self.sample_rate,
            );
        }
        check_trap();
    }

    pub fn preview(&mut self, fresh: bool, sound: AmpSound, string: u64, pitch: f64) {
        let distorted = sound == AmpSound::Distorted;
        ffi::tsc_player_preview(
            self.handle,
            fresh,
            distorted,
            string,
            pitch,
            0.75,
            self.sample_rate,
        );
        check_trap();
    }
}

impl Drop for BloodPlayer {
    fn drop(&mut self) {
        ffi::tsc_player_free(self.handle);
    }
}

pub struct BloodExport(u64);

impl BloodExport {
    /// `tracks` alone, or the mix of the song.
    pub fn new(
        song: &BloodSong,
        tracks: Option<&[u64]>,
        range: Range,
        seed: u64,
        sample_rate: u32,
    ) -> Self {
        let (from, to) = range_rows(Some(range));
        let chosen = tracks.unwrap_or(&[]);
        // SAFETY: every pointer comes with the length of its own live slice.
        let handle = untrapped(unsafe {
            ffi::tsc_export_new(
                song.0,
                tracks.is_some(),
                chosen.as_ptr(),
                chosen.len(),
                from.as_ptr(),
                from.len(),
                to.as_ptr(),
                to.len(),
                seed,
                sample_rate,
            )
        });
        assert_ne!(handle, 0, "no handle left");
        Self(handle)
    }

    pub fn render(&mut self, side_by_side: bool, block: &mut [[f32; 2]]) -> usize {
        let flat = block.as_flattened_mut();
        // SAFETY: the pointer and the length are those of `flat`, which nothing else uses.
        untrapped(unsafe {
            ffi::tsc_export_render(self.0, side_by_side, flat.as_mut_ptr(), flat.len())
        }) as usize
    }
}

impl Drop for BloodExport {
    fn drop(&mut self) {
        ffi::tsc_export_free(self.0);
    }
}

/// The bytes of a WAV file of 24 bits when `deep`, else of 16.
pub fn blood_wav(deep: bool, sample_rate: u32, samples: &[[f32; 2]]) -> Vec<u8> {
    let flat = samples.as_flattened();
    let mut bytes = vec![0; 64 + 3 * flat.len()];
    // SAFETY: every pointer comes with the length of its own live slice.
    let len = untrapped(unsafe {
        ffi::tsc_wav(
            deep,
            sample_rate,
            flat.as_ptr(),
            flat.len(),
            bytes.as_mut_ptr(),
            bytes.len(),
        )
    });
    bytes.truncate(len as usize);
    bytes
}
