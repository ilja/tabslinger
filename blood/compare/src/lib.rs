//! The guitar ported to Blood, behind the interface of the Rust one it is compared with.

mod player;
mod schedule;

pub use player::{BloodExport, BloodPlayer, Range, Simple, blood_wav};
pub use schedule::{BloodSong, EventRows, event_rows};

use std::ffi::{CStr, c_char};

use tabslinger_sound::{
    AmpSound, Carried, ControlPoint, Event, EventKind, GuitarOptions, Harmonic, MixTrack,
    PickStyle, Take, TrackEvents,
};

mod ffi {
    use super::c_char;

    unsafe extern "C" {
        pub fn ts_mixer_new(
            tracks: *const f64,
            tracks_len: usize,
            events: *const f64,
            events_len: usize,
            sounds: *const f64,
            sounds_len: usize,
            volume: *const f64,
            volume_len: usize,
            wah: *const f64,
            wah_len: usize,
            seed: u64,
            sample_rate: u32,
        ) -> u64;
        pub safe fn ts_mixer_free(h: u64) -> bool;
        pub fn ts_mixer_render(h: u64, out: *mut f32, len: usize);
        pub safe fn ts_mixer_set_volume(h: u64, track: u64, volume: u32);
        pub safe fn ts_mixer_set_mute(h: u64, track: u64, mute: bool);
        pub safe fn ts_mixer_set_solo(h: u64, track: u64, solo: bool);
        pub safe fn ts_mixer_set_listening(h: u64, sound: i32);
        pub fn ts_mixer_play(h: u64, track: u64, event: *const f64, len: usize);
        pub safe fn ts_mixer_seek(h: u64, seconds: f64);
        pub safe fn ts_mixer_restart(h: u64, seconds: f64);
        pub safe fn ts_mixer_frame(h: u64) -> u64;
        pub safe fn ts_mixer_is_finished(h: u64) -> bool;
        pub fn ts_mixer_is_seamless_after(
            h: u64,
            old: u64,
            carried: *const i32,
            len: usize,
        ) -> bool;
        pub fn ts_mixer_take_over(h: u64, old: u64, carried: *const i32, len: usize, seconds: f64);
        pub safe fn ts_guitar_new(sound: i32, seed: u64, take: u32, spread: f64, rate: u32) -> u64;
        pub safe fn ts_guitar_free(h: u64) -> bool;
        pub fn ts_guitar_load(
            h: u64,
            events: *const f64,
            events_len: usize,
            sounds: *const f64,
            sounds_len: usize,
            volume: *const f64,
            volume_len: usize,
            wah: *const f64,
            wah_len: usize,
            end: f64,
        );
        pub fn ts_guitar_play(h: u64, event: *const f64, len: usize);
        pub safe fn ts_guitar_listen(h: u64, sound: i32);
        pub safe fn ts_guitar_seek(h: u64, seconds: f64);
        pub fn ts_guitar_render(h: u64, out: *mut f32, len: usize);
        pub safe fn ts_heap_allocs() -> u64;
        pub safe fn blood_last_trap_code() -> i32;
        pub safe fn blood_last_trap_msg() -> *const c_char;
        pub safe fn sound_check_last_trap_code() -> i32;
        pub safe fn sound_check_last_trap_msg() -> *const c_char;
    }
}

/// A trap in Blood does not stop the process: the call returns 0 and leaves a record.
pub(crate) fn untrapped<T>(result: T) -> T {
    check_trap();
    result
}

pub(crate) fn check_trap() {
    let traps = [
        (ffi::blood_last_trap_code(), ffi::blood_last_trap_msg()),
        (
            ffi::sound_check_last_trap_code(),
            ffi::sound_check_last_trap_msg(),
        ),
    ];
    for (code, message) in traps {
        if code != 0 {
            // SAFETY: the message is a C string of its library that lives until the next trap.
            let message = unsafe { CStr::from_ptr(message) };
            panic!("Blood trapped: {}", message.to_string_lossy());
        }
    }
}

/// Heap allocations the Blood code has made on this thread.
pub fn heap_allocations() -> u64 {
    untrapped(ffi::ts_heap_allocs())
}

fn sound_code(sound: AmpSound) -> i32 {
    sound as i32
}

fn listening_code(sound: Option<AmpSound>) -> i32 {
    sound.map_or(-1, sound_code)
}

fn flag(on: bool) -> f64 {
    f64::from(u8::from(on))
}

fn harmonic_codes(harmonic: Option<Harmonic>) -> [f64; 2] {
    match harmonic {
        None => [0.0, 0.0],
        Some(Harmonic::Touched { node }) => [1.0, node],
        Some(Harmonic::Pinch) => [2.0, 0.0],
        Some(Harmonic::Semi) => [3.0, 0.0],
        Some(Harmonic::Feedback) => [4.0, 0.0],
    }
}

fn event_row(event: &Event) -> [f64; 10] {
    let [a, b, c, d, e, f, g, h] = match event.kind {
        EventKind::Pick(pick) => {
            let style = match pick.style {
                PickStyle::Pick => 0.0,
                PickStyle::Tap => 1.0,
                PickStyle::Slap => 2.0,
                PickStyle::Pop => 3.0,
            };
            let [harmonic, node] = harmonic_codes(pick.harmonic);
            let dead = flag(pick.dead);
            [
                0.0,
                pick.pitch,
                pick.velocity,
                pick.mute,
                style,
                dead,
                harmonic,
                node,
            ]
        }
        EventKind::Hammer { pitch, velocity } => [1.0, pitch, velocity, 0.0, 0.0, 0.0, 0.0, 0.0],
        EventKind::Slide { pitch, over } => [2.0, pitch, over, 0.0, 0.0, 0.0, 0.0, 0.0],
        EventKind::Bend { semitones, over } => [3.0, semitones, over, 0.0, 0.0, 0.0, 0.0, 0.0],
        EventKind::Mute { depth } => [4.0, depth, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        EventKind::Release => [5.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        EventKind::Damp => [6.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        EventKind::Scrape {
            up,
            over,
            velocity,
            pitch,
        } => [7.0, flag(up), over, velocity, pitch, 0.0, 0.0, 0.0],
    };
    [event.at, event.string as f64, a, b, c, d, e, f, g, h]
}

/// The rows of one or more tracks, one after the other.
#[derive(Default)]
pub(crate) struct Rows {
    pub(crate) events: Vec<f64>,
    pub(crate) sounds: Vec<f64>,
    pub(crate) volume: Vec<f64>,
    pub(crate) wah: Vec<f64>,
}

impl Rows {
    pub(crate) fn add(&mut self, track: &TrackEvents) {
        self.events.extend(track.events.iter().flat_map(event_row));
        let sounds = track.sounds.iter();
        self.sounds
            .extend(sounds.flat_map(|c| [c.at, f64::from(sound_code(c.sound))]));
        let control = |p: &ControlPoint| [p.at, flag(p.value.is_some()), p.value.unwrap_or(0.0)];
        self.volume.extend(track.volume.iter().flat_map(control));
        self.wah.extend(track.wah.iter().flat_map(control));
    }
}

fn carried_codes(carried: &Carried) -> Vec<i32> {
    let code = |from: &Option<usize>| from.map_or(-1, |from| from as i32);
    carried.iter().map(code).collect()
}

pub struct BloodMixer(u64);

impl BloodMixer {
    pub fn new(tracks: &[MixTrack<'_>], seed: u64, sample_rate: u32) -> Self {
        let mut rows = Rows::default();
        let mut mix = Vec::new();
        for track in tracks {
            let events = track.events;
            rows.add(events);
            mix.extend([
                f64::from(sound_code(track.sound)),
                flag(track.double_take),
                f64::from(track.volume),
                flag(track.mute),
                flag(track.solo),
                events.end,
                events.events.len() as f64,
                events.sounds.len() as f64,
                events.volume.len() as f64,
                events.wah.len() as f64,
            ]);
        }
        // SAFETY: every pointer comes with the length of its own live vector.
        let handle = unsafe {
            ffi::ts_mixer_new(
                mix.as_ptr(),
                mix.len(),
                rows.events.as_ptr(),
                rows.events.len(),
                rows.sounds.as_ptr(),
                rows.sounds.len(),
                rows.volume.as_ptr(),
                rows.volume.len(),
                rows.wah.as_ptr(),
                rows.wah.len(),
                seed,
                sample_rate,
            )
        };
        assert_ne!(untrapped(handle), 0, "no handle left");
        Self(handle)
    }

    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        let flat = out.as_flattened_mut();
        // SAFETY: the pointer and the length are those of `flat`, which nothing else uses.
        unsafe { ffi::ts_mixer_render(self.0, flat.as_mut_ptr(), flat.len()) };
        check_trap();
    }

    pub fn set_volume(&mut self, track: usize, volume: u8) {
        ffi::ts_mixer_set_volume(self.0, track as u64, volume.into());
        check_trap();
    }

    pub fn set_mute(&mut self, track: usize, mute: bool) {
        ffi::ts_mixer_set_mute(self.0, track as u64, mute);
        check_trap();
    }

    pub fn set_solo(&mut self, track: usize, solo: bool) {
        ffi::ts_mixer_set_solo(self.0, track as u64, solo);
        check_trap();
    }

    pub fn set_listening(&mut self, sound: Option<AmpSound>) {
        ffi::ts_mixer_set_listening(self.0, listening_code(sound));
        check_trap();
    }

    pub fn play(&mut self, track: usize, string: usize, kind: EventKind) {
        let row = event_row(&Event {
            at: 0.0,
            string,
            kind,
        });
        // SAFETY: the pointer and the length are those of `row`.
        unsafe { ffi::ts_mixer_play(self.0, track as u64, row.as_ptr(), row.len()) };
        check_trap();
    }

    pub fn seek(&mut self, seconds: f64) {
        ffi::ts_mixer_seek(self.0, seconds);
        check_trap();
    }

    pub fn restart(&mut self, seconds: f64) {
        ffi::ts_mixer_restart(self.0, seconds);
        check_trap();
    }

    pub fn frame(&self) -> u64 {
        untrapped(ffi::ts_mixer_frame(self.0))
    }

    pub fn is_finished(&self) -> bool {
        untrapped(ffi::ts_mixer_is_finished(self.0))
    }

    pub fn is_seamless_after(&self, old: &Self, carried: &Carried) -> bool {
        let carried = carried_codes(carried);
        // SAFETY: the pointer and the length are those of `carried`.
        untrapped(unsafe {
            ffi::ts_mixer_is_seamless_after(self.0, old.0, carried.as_ptr(), carried.len())
        })
    }

    pub fn take_over(&mut self, old: &mut Self, carried: &Carried, seconds: f64) {
        let carried = carried_codes(carried);
        // SAFETY: the pointer and the length are those of `carried`.
        unsafe {
            ffi::ts_mixer_take_over(self.0, old.0, carried.as_ptr(), carried.len(), seconds);
        }
        check_trap();
    }
}

impl Drop for BloodMixer {
    fn drop(&mut self) {
        ffi::ts_mixer_free(self.0);
    }
}

pub struct BloodGuitar(u64);

impl BloodGuitar {
    pub fn new(sound: AmpSound, options: GuitarOptions, sample_rate: u32) -> Self {
        let take = match options.take {
            Take::Only => 0,
            Take::FirstOfTwo => 1,
            Take::SecondOfTwo => 2,
        };
        let (seed, spread) = (options.seed, options.timing_spread);
        let handle = ffi::ts_guitar_new(sound_code(sound), seed, take, spread, sample_rate);
        assert_ne!(untrapped(handle), 0, "no handle left");
        Self(handle)
    }

    pub fn load(&mut self, track: &TrackEvents) {
        let mut rows = Rows::default();
        rows.add(track);
        // SAFETY: every pointer comes with the length of its own live vector.
        unsafe {
            ffi::ts_guitar_load(
                self.0,
                rows.events.as_ptr(),
                rows.events.len(),
                rows.sounds.as_ptr(),
                rows.sounds.len(),
                rows.volume.as_ptr(),
                rows.volume.len(),
                rows.wah.as_ptr(),
                rows.wah.len(),
                track.end,
            );
        }
        check_trap();
    }

    pub fn play(&mut self, string: usize, kind: EventKind) {
        let row = event_row(&Event {
            at: 0.0,
            string,
            kind,
        });
        // SAFETY: the pointer and the length are those of `row`.
        unsafe { ffi::ts_guitar_play(self.0, row.as_ptr(), row.len()) };
        check_trap();
    }

    pub fn listen(&mut self, sound: Option<AmpSound>) {
        ffi::ts_guitar_listen(self.0, listening_code(sound));
        check_trap();
    }

    pub fn seek(&mut self, seconds: f64) {
        ffi::ts_guitar_seek(self.0, seconds);
        check_trap();
    }

    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        let flat = out.as_flattened_mut();
        // SAFETY: the pointer and the length are those of `flat`, which nothing else uses.
        unsafe { ffi::ts_guitar_render(self.0, flat.as_mut_ptr(), flat.len()) };
        check_trap();
    }
}

impl Drop for BloodGuitar {
    fn drop(&mut self) {
        ffi::ts_guitar_free(self.0);
    }
}
