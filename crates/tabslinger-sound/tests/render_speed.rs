//! A full band of eight tracks, every string sounding, at 48 kHz, on the audio thread's one
//! core. The floors are for the app as released, at about 60% of what a virtual machine on a
//! laptop's Ryzen 7 reaches.

use std::iter;
use std::thread;
use std::time::{Duration, Instant};

use tabslinger_sound::{
    AmpSound, ControlPoint, Event, EventKind, MixTrack, Mixer, Pick, PickStyle, STRINGS,
    SoundChange, TrackEvents,
};

const RATE: u32 = 48_000;
const SECONDS: f64 = 1.0;
/// Tries before a case counts as slow. Another job on the machine can spoil a few; code that
/// got slower misses the floor in all of them.
const TRIES: usize = 10;

/// All six strings picked every eighth of a second.
fn chords(pedals: bool) -> TrackEvents {
    // A wah that sweeps every eighth and a swell every beat.
    let moving = |step: f64| {
        (0..48)
            .filter(|_| pedals)
            .map(|i| ControlPoint {
                at: f64::from(i) * step,
                value: Some(f64::from(i % 2)),
            })
            .collect()
    };
    let events = (0..24)
        .flat_map(|beat| {
            (0..STRINGS).map(move |string| Event {
                at: f64::from(beat) * 0.125,
                string,
                kind: EventKind::Pick(Pick {
                    pitch: [67.0, 62.0, 58.0, 53.0, 48.0, 43.0][string],
                    velocity: 0.75,
                    mute: 0.0,
                    style: PickStyle::Pick,
                    dead: false,
                    harmonic: None,
                }),
            })
        })
        .collect();
    TrackEvents {
        events,
        volume: moving(0.5),
        wah: moving(0.25),
        end: 3.0,
        // The amp changes four times a second, which runs both for a while.
        sounds: (1..4)
            .map(|i| SoundChange {
                at: f64::from(i) * 0.25,
                sound: [AmpSound::Clean, AmpSound::Distorted][i as usize % 2],
            })
            .collect(),
    }
}

/// Seconds of sound rendered per second, the best of the runs up to the first that reaches
/// `floor`.
fn speed(
    count: usize,
    sound: AmpSound,
    double_take: bool,
    mute: bool,
    pedals: bool,
    floor: f64,
) -> f64 {
    let events = chords(pedals);
    let track = MixTrack {
        events: &events,
        sound,
        double_take,
        volume: 80,
        mute,
        solo: false,
    };
    let tracks = vec![track; count];
    let mut best = 0.0;
    iter::repeat_with(|| {
        let mut mixer = Mixer::new(&tracks, 1, RATE);
        let mut block = [[0.0; 2]; 512];
        let started = Instant::now();
        for _ in 0..(f64::from(RATE) * SECONDS / 512.0) as usize {
            mixer.render(&mut block);
        }
        SECONDS / started.elapsed().as_secs_f64()
    })
    .take(TRIES)
    .find(|&speed| {
        best = f64::max(best, speed);
        // A pause lets a passing load pass.
        if speed < floor {
            thread::sleep(Duration::from_millis(100));
        }
        speed >= floor
    });
    best
}

/// One test in this binary, so no other test takes the core meanwhile.
#[test]
fn full_mixes_render_faster_than_real_time() {
    use AmpSound::{Clean, Distorted};
    let cases = [
        (
            "4 double take distorted",
            4,
            Distorted,
            true,
            false,
            false,
            3.0,
        ),
        ("8 clean", 8, Clean, false, false, false, 3.5),
        ("8 distorted", 8, Distorted, false, false, false, 3.0),
        (
            "8 double take distorted",
            8,
            Distorted,
            true,
            false,
            false,
            1.5,
        ),
        ("32 muted", 32, Distorted, true, true, false, 30.0),
        (
            "8 distorted, wah and swells",
            8,
            Distorted,
            false,
            false,
            true,
            3.0,
        ),
    ];
    let mut slow = Vec::new();
    for (name, count, sound, double_take, mute, pedals, floor) in cases {
        // Tests run with overflow checks and debug assertions, which cost about this much.
        let floor = if cfg!(debug_assertions) {
            floor * 0.6
        } else {
            floor
        };
        let speed = speed(count, sound, double_take, mute, pedals, floor);
        println!("{name}: {speed:.2} times real time");
        if speed < floor {
            slow.push(format!("{name}: {speed:.2}, not {floor}"));
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}
