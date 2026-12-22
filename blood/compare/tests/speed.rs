//! How fast the Rust and the Blood guitar render full mixes, on one core at 48 kHz: the cases
//! of `crates/tabslinger-sound/tests/render_speed.rs`.

use std::time::Instant;

use blood_compare::BloodMixer;
use tabslinger_sound::{
    AmpSound, ControlPoint, Event, EventKind, MixTrack, Mixer, Pick, PickStyle, STRINGS,
    SoundChange, TrackEvents,
};

const RATE: u32 = 48_000;
const BLOCK: usize = 512;
const TRIES: usize = 10;

struct Case {
    name: &'static str,
    tracks: usize,
    sound: AmpSound,
    double_take: bool,
    mute: bool,
    pedals: bool,
    /// Seconds of sound per second that the app needs.
    floor: f64,
}

/// All six strings picked every eighth of a second.
fn chords(pedals: bool) -> TrackEvents {
    let moving = |step: f64| {
        let point = |i: u32| ControlPoint {
            at: f64::from(i) * step,
            value: Some(f64::from(i % 2)),
        };
        (0..48).filter(|_| pedals).map(point).collect()
    };
    let pick = |string: usize| {
        EventKind::Pick(Pick {
            pitch: [67.0, 62.0, 58.0, 53.0, 48.0, 43.0][string],
            velocity: 0.75,
            mute: 0.0,
            style: PickStyle::Pick,
            dead: false,
            harmonic: None,
        })
    };
    let chord = |beat: u32| {
        (0..STRINGS).map(move |string| Event {
            at: f64::from(beat) * 0.125,
            string,
            kind: pick(string),
        })
    };
    let change = |i: usize| SoundChange {
        at: i as f64 * 0.25,
        sound: [AmpSound::Clean, AmpSound::Distorted][i % 2],
    };
    TrackEvents {
        events: (0..24).flat_map(chord).collect(),
        volume: moving(0.5),
        wah: moving(0.25),
        end: 3.0,
        sounds: (1..4).map(change).collect(),
    }
}

/// Seconds of sound per second over the first second.
fn speed(mut render: impl FnMut(&mut [[f32; 2]])) -> f64 {
    let mut block = [[0.0; 2]; BLOCK];
    let blocks = RATE as usize / BLOCK;
    let started = Instant::now();
    (0..blocks).for_each(|_| render(&mut block));
    (blocks * BLOCK) as f64 / f64::from(RATE) / started.elapsed().as_secs_f64()
}

#[test]
fn full_mixes_render_faster_than_real_time() {
    use AmpSound::{Clean, Distorted};
    let case = |name, tracks, sound, floor| Case {
        name,
        tracks,
        sound,
        double_take: false,
        mute: false,
        pedals: false,
        floor,
    };
    let cases = [
        Case {
            double_take: true,
            ..case("4 double take distorted", 4, Distorted, 3.0)
        },
        case("8 clean", 8, Clean, 3.5),
        case("8 distorted", 8, Distorted, 3.0),
        Case {
            double_take: true,
            ..case("8 double take distorted", 8, Distorted, 1.5)
        },
        Case {
            double_take: true,
            mute: true,
            ..case("32 muted", 32, Distorted, 30.0)
        },
        Case {
            pedals: true,
            ..case("8 distorted, wah and swells", 8, Distorted, 3.0)
        },
    ];
    let mut slow = Vec::new();
    for case in cases {
        let events = chords(case.pedals);
        let track = MixTrack {
            events: &events,
            sound: case.sound,
            double_take: case.double_take,
            volume: 80,
            mute: case.mute,
            solo: false,
        };
        let tracks = vec![track; case.tracks];
        let (mut rust, mut blood) = (0.0, 0.0);
        // In turns, so that another job on the machine slows both.
        for _ in 0..TRIES {
            let mut mixer = Mixer::new(&tracks, 1, RATE);
            rust = f64::max(rust, speed(|block| mixer.render(block)));
            let mut mixer = BloodMixer::new(&tracks, 1, RATE);
            blood = f64::max(blood, speed(|block| mixer.render(block)));
        }
        println!(
            "{}: Rust {rust:.2}, Blood {blood:.2} times real time, {:.0}% of Rust",
            case.name,
            blood / rust * 100.0
        );
        if blood < case.floor {
            slow.push(case.name);
        }
    }
    assert!(slow.is_empty(), "too slow in Blood: {slow:?}");
}
