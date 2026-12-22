//! Rendering in Blood takes no memory, so it is safe on an audio thread.

use blood_compare::{BloodMixer, heap_allocations};
use tabslinger_sound::{
    AmpSound, Carried, ControlPoint, Event, EventKind, Harmonic, MAX_TRACKS, MixTrack, Pick,
    PickStyle, SoundChange, TrackEvents,
};

fn events() -> TrackEvents {
    let pick = Pick {
        pitch: 52.0,
        velocity: 0.8,
        mute: 0.0,
        style: PickStyle::Slap,
        dead: false,
        harmonic: Some(Harmonic::Feedback),
    };
    let kinds = [
        EventKind::Pick(pick),
        EventKind::Hammer {
            pitch: 55.0,
            velocity: 0.6,
        },
        EventKind::Slide {
            pitch: 57.0,
            over: 0.1,
        },
        EventKind::Bend {
            semitones: 1.0,
            over: 0.1,
        },
        EventKind::Mute { depth: 0.8 },
        EventKind::Release,
        EventKind::Scrape {
            up: true,
            over: 0.05,
            velocity: 0.8,
            pitch: 45.0,
        },
        EventKind::Damp,
    ];
    let event = |i: usize| Event {
        at: i as f64 * 0.01,
        string: i % 6,
        kind: kinds[i / 6 % kinds.len()],
    };
    let point = |i: usize| ControlPoint {
        at: i as f64 * 0.02,
        value: (!i.is_multiple_of(7)).then_some((i % 5) as f64 / 4.0),
    };
    let change = |i: usize| SoundChange {
        at: i as f64 * 0.2,
        sound: [AmpSound::Clean, AmpSound::Distorted][i % 2],
    };
    TrackEvents {
        events: (0..200).map(event).collect(),
        end: 2.0,
        sounds: (0..10).map(change).collect(),
        volume: (0..100).map(point).collect(),
        wah: (0..100).map(point).collect(),
    }
}

#[test]
fn rendering_changing_and_taking_over_take_no_memory() {
    let events = events();
    let track = MixTrack {
        events: &events,
        sound: AmpSound::Clean,
        double_take: true,
        volume: 80,
        mute: false,
        solo: false,
    };
    let before = heap_allocations();
    let mut old = BloodMixer::new(&[track, track], 1, 48_000);
    let mut new = BloodMixer::new(&[track, track], 1, 48_000);
    let built = heap_allocations();
    assert!(built > before, "the counter does not count");

    let mut out = [[0.0; 2]; 480];
    let mut carried: Carried = [None; MAX_TRACKS];
    carried[0] = Some(0);
    (0..100).for_each(|_| old.render(&mut out));
    old.seek(0.5);
    old.set_mute(1, true);
    old.set_listening(Some(AmpSound::Distorted));
    (0..20).for_each(|_| old.render(&mut out));
    old.set_mute(1, false);
    old.play(0, 1, events.events[0].kind);
    (0..20).for_each(|_| old.render(&mut out));
    new.take_over(&mut old, &carried, 0.9);
    (0..200).for_each(|_| new.render(&mut out));
    assert_eq!(heap_allocations(), built);
}
