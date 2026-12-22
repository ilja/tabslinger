//! Rendering must be safe on an audio thread: no memory is taken or given back.

mod player_songs;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use player_songs::{RATE, play, source};
use tabslinger_core::{OpenDocument, TrackSound, Volume, sample_song};
use tabslinger_sound::{
    AmpSound, Command, ControlPoint, Event, EventKind, Guitar, GuitarOptions, Harmonic, MixTrack,
    Mixer, Pick, PickStyle, Playback, PreviewGuitars, SoundChange, TrackEvents, link,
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
        EventKind::Scrape {
            up: true,
            over: 0.05,
            velocity: 0.8,
            pitch: 45.0,
        },
        EventKind::Damp,
    ];
    let events = (0..600)
        .map(|i| Event {
            at: f64::from(i) * 0.01,
            string: i as usize % 6,
            kind: kinds[i as usize / 6 % kinds.len()],
        })
        .collect();
    // The knob and the pedal move all the time, and the pedal switches off now and then.
    let moving = |off: bool| {
        (0..300)
            .map(|i| ControlPoint {
                at: f64::from(i) * 0.02,
                value: (!off || i % 7 != 0).then_some(f64::from(i % 5) / 4.0),
            })
            .collect()
    };
    TrackEvents {
        events,
        volume: moving(false),
        wah: moving(true),
        end: 6.0,
        sounds: (1..100)
            .map(|i| SoundChange {
                at: f64::from(i) * 0.06,
                sound: [AmpSound::Clean, AmpSound::Distorted][i as usize % 2],
            })
            .collect(),
    }
}

/// One test in this binary, so no other test allocates meanwhile.
#[test]
fn the_audio_thread_allocates_nothing() {
    rendering_jumping_and_live_notes_do_not_allocate();
    the_engine_takes_commands_without_allocating();
}

/// Memory calls while the engine renders `blocks` blocks of `block`.
fn calls_of(engine: &mut tabslinger_sound::Engine, block: &mut [[f32; 2]], blocks: usize) -> usize {
    let before = CALLS.load(Ordering::Relaxed);
    for _ in 0..blocks {
        engine.render(block);
    }
    CALLS.load(Ordering::Relaxed) - before
}

fn the_engine_takes_commands_without_allocating() {
    let open = OpenDocument::new(sample_song());
    let mut edited = sample_song();
    edited.tracks[0].bars[1] = edited.tracks[0].bars[0].clone();
    let mut distorted = sample_song();
    distorted.tracks[0].mix.sound = TrackSound::Distorted;
    let mut muted = edited.clone();
    muted.tracks[0].mix.muted = true;
    // More doubled tracks than get a second take, then one turns quietest.
    let mut band = sample_song();
    band.tracks = vec![band.tracks[0].clone(); 32];
    for track in &mut band.tracks {
        track.mix.double_take = true;
    }
    let mut quieter = band.clone();
    quieter.tracks[0].mix.volume = Volume::new(10).expect("in range");
    let many = OpenDocument::new(band);
    let playback = |open: &OpenDocument| Playback::new(source(open, open.document().song()), RATE);
    let guitars = || Some(Box::new(PreviewGuitars::new(RATE)));
    let preview = |guitars| Command::Preview {
        guitars,
        sound: AmpSound::Clean,
        string: 0,
        pick: Pick {
            pitch: 64.0,
            velocity: 0.75,
            mute: 0.0,
            style: PickStyle::Pick,
            dead: false,
            harmonic: None,
        },
    };

    // Everything is built before the counting starts; sending only moves it over.
    let commands = vec![
        vec![
            Command::Metronome(true),
            Command::Loop(true),
            Command::Load(playback(&open)),
            Command::Play {
                from: 0.0,
                count_in: true,
            },
            preview(guitars()),
        ],
        vec![Command::Load(Playback::new(source(&open, &edited), RATE))],
        vec![Command::Load(Playback::new(
            source(&open, &distorted),
            RATE,
        ))],
        vec![preview(guitars()), Command::Pause],
        vec![Command::Load(playback(&open)), Command::Resume],
        vec![Command::Seek(1.0), Command::Volume(40)],
        vec![Command::Listen(Some(AmpSound::Distorted))],
        vec![Command::Listen(None)],
        vec![Command::Load(Playback::new(source(&open, &muted), RATE))],
        vec![Command::Load(Playback::new(source(&open, &edited), RATE))],
        vec![Command::Stop, Command::Load(playback(&many)), play(0.0)],
        vec![Command::Load(Playback::new(source(&many, &quieter), RATE))],
        vec![Command::Stop, Command::Load(playback(&open)), play(19.0)],
    ];
    let (mut remote, mut engine) = link(RATE);
    let mut block = vec![[0.0; 2]; 512];
    for step in commands {
        for command in step {
            remote.send(command);
        }
        assert_eq!(calls_of(&mut engine, &mut block, 100), 0);
    }
}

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
