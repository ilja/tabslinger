//! Rendering must be safe on an audio thread: no memory is taken or given back.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use tabslinger_sound::{
    AmpSound, Event, EventKind, Guitar, GuitarOptions, Harmonic, MixTrack, Mixer, Pick, PickStyle,
    TrackEvents,
};

struct Counting;

static CALLS: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CALLS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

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
    ];
    let events = (0..600)
        .map(|i| Event {
            at: f64::from(i) * 0.01,
            string: i as usize % 6,
            kind: kinds[i as usize / 6 % kinds.len()],
        })
        .collect();
    TrackEvents { events, end: 6.0 }
}

/// One test in this binary, so no other test allocates meanwhile.
#[test]
fn rendering_jumping_and_live_notes_do_not_allocate() {
    let events = events();
    let track = MixTrack {
        events: &events,
        sound: AmpSound::Distorted,
        double_take: true,
        volume: 80,
        mute: false,
        solo: false,
    };
    let mut mixer = Mixer::new(&[track; 4], 1, 48_000);
    let mut guitar = Guitar::new(AmpSound::Clean, GuitarOptions::default(), 96_000);
    guitar.load(&events);
    let mut block = vec![[0.0; 2]; 480];

    let before = CALLS.load(Ordering::Relaxed);
    for i in 0..300 {
        mixer.render(&mut block);
        guitar.render(&mut block);
        if i == 100 {
            mixer.seek(1.0);
            guitar.seek(1.0);
        }
        if i == 200 {
            mixer.set_solo(1, true);
            mixer.set_volume(1, 100);
            mixer.play(1, 2, events.events[0].kind);
            guitar.play(2, events.events[0].kind);
        }
    }
    assert_eq!(CALLS.load(Ordering::Relaxed), before);
}
