//! The Blood guitar gives the samples of the Rust one.

use blood_compare::{BloodGuitar, BloodMixer};
use tabslinger_core::sample_song;
use tabslinger_sound::EventKind::{Bend, Damp, Hammer, Mute, Release, Scrape, Slide};
use tabslinger_sound::{
    AmpSound, Carried, ControlPoint, Event, EventKind, Guitar, GuitarOptions, Harmonic, MAX_TRACKS,
    MixTrack, Mixer, Pick, PickStyle, ScheduleOptions, SongPos, SoundChange, Speed, Take,
    TrackEvents, schedule,
};

const RATE: u32 = 44_100;
/// 120 dB under full scale, 24 dB under the last bit of a 16 bit file. The two languages have
/// their own `sin`, `exp` and `pow`, which differ in the last bit.
const TOLERANCE: f32 = 1e-6;

const OPEN: [f64; 6] = [64.0, 59.0, 55.0, 50.0, 45.0, 40.0];

fn note(string: usize, fret: f64) -> Pick {
    Pick {
        pitch: OPEN[string] + fret,
        velocity: 0.75,
        mute: 0.0,
        style: PickStyle::Pick,
        dead: false,
        harmonic: None,
    }
}

fn at(at: f64, string: usize, kind: EventKind) -> Event {
    Event { at, string, kind }
}

fn track(events: Vec<Event>) -> TrackEvents {
    TrackEvents {
        end: events.last().map_or(0.0, |event| event.at + 0.5),
        events,
        ..TrackEvents::default()
    }
}

fn mixed(events: &TrackEvents, sound: AmpSound) -> MixTrack<'_> {
    MixTrack {
        events,
        sound,
        double_take: false,
        volume: 80,
        mute: false,
        solo: false,
    }
}

/// The two mixers side by side: everything done to one is done to the other.
struct Both {
    rust: Mixer,
    blood: BloodMixer,
    rate: u32,
    loudest: f32,
    worst: f32,
}

impl Both {
    fn new(tracks: &[MixTrack<'_>], seed: u64, rate: u32) -> Self {
        Self {
            rust: Mixer::new(tracks, seed, rate),
            blood: BloodMixer::new(tracks, seed, rate),
            rate,
            loudest: 0.0,
            worst: 0.0,
        }
    }

    /// Plays on, in blocks of an odd size so that they fall anywhere in a control period.
    fn play(&mut self, seconds: f64) {
        let mut left = (seconds * f64::from(self.rate)) as usize;
        while left > 0 {
            let len = left.min(441);
            let mut expected = vec![[0.0; 2]; len];
            let mut actual = vec![[0.0; 2]; len];
            self.rust.render(&mut expected);
            self.blood.render(&mut actual);
            self.hear(&expected, &actual);
            left -= len;
        }
        assert_eq!(self.blood.frame(), self.rust.frame());
        assert_eq!(self.blood.is_finished(), self.rust.is_finished());
    }

    fn hear(&mut self, expected: &[[f32; 2]], actual: &[[f32; 2]]) {
        let (loudest, worst) = difference(expected, actual);
        self.loudest = self.loudest.max(loudest);
        self.worst = self.worst.max(worst);
    }

    #[track_caller]
    fn assert_same(&self, name: &str) {
        assert_same(name, self.loudest, self.worst);
    }
}

fn difference(expected: &[[f32; 2]], actual: &[[f32; 2]]) -> (f32, f32) {
    let pairs = expected.as_flattened().iter().zip(actual.as_flattened());
    pairs.fold((0.0, 0.0), |(loudest, worst), (&a, &b)| {
        assert!(b.is_finite(), "{b}");
        (f32::max(loudest, a.abs()), f32::max(worst, (a - b).abs()))
    })
}

#[track_caller]
fn assert_same(name: &str, loudest: f32, worst: f32) {
    println!("{name}: loudest {loudest:.3}, worst difference {worst:e}");
    assert!(loudest > 0.01, "{name} is silent");
    assert!(worst <= TOLERANCE, "{name} is {worst} away");
}

/// Every way to sound a string, by name.
fn gestures() -> Vec<(&'static str, Vec<Event>)> {
    let pick = |string, fret| EventKind::Pick(note(string, fret));
    let harmonic = |string, harmonic| {
        EventKind::Pick(Pick {
            harmonic: Some(harmonic),
            ..note(string, 3.0)
        })
    };
    let style = |style| {
        EventKind::Pick(Pick {
            style,
            ..note(4, 2.0)
        })
    };
    let muted = |mute| {
        EventKind::Pick(Pick {
            mute,
            ..note(5, 0.0)
        })
    };
    let scrape = |up| Scrape {
        up,
        over: 0.6,
        velocity: 0.8,
        pitch: OPEN[5],
    };
    vec![
        (
            "open strings",
            (0..6)
                .map(|s| at(s as f64 * 0.1, s, pick(s, 0.0)))
                .collect(),
        ),
        (
            "tap, slap and pop",
            vec![
                at(0.0, 4, style(PickStyle::Tap)),
                at(0.4, 4, style(PickStyle::Slap)),
                at(0.8, 4, style(PickStyle::Pop)),
            ],
        ),
        (
            "palm mutes",
            vec![
                at(0.0, 5, muted(0.3)),
                at(0.3, 5, muted(0.75)),
                at(0.6, 5, muted(1.0)),
                at(0.9, 5, pick(5, 0.0)),
                at(1.0, 5, Mute { depth: 0.8 }),
            ],
        ),
        (
            "dead notes",
            vec![at(
                0.0,
                3,
                EventKind::Pick(Pick {
                    dead: true,
                    ..note(3, 5.0)
                }),
            )],
        ),
        (
            "hammer-on, slide and release",
            vec![
                at(0.0, 2, pick(2, 5.0)),
                at(
                    0.2,
                    2,
                    Hammer {
                        pitch: OPEN[2] + 7.0,
                        velocity: 0.6,
                    },
                ),
                at(
                    0.4,
                    2,
                    Slide {
                        pitch: OPEN[2] + 12.0,
                        over: 0.2,
                    },
                ),
                at(0.8, 2, Release),
            ],
        ),
        (
            "bend, vibrato and damp",
            vec![
                at(0.0, 1, pick(1, 8.0)),
                at(
                    0.1,
                    1,
                    Bend {
                        semitones: 2.0,
                        over: 0.2,
                    },
                ),
                at(
                    0.4,
                    1,
                    Bend {
                        semitones: 1.5,
                        over: 0.1,
                    },
                ),
                at(
                    0.5,
                    1,
                    Bend {
                        semitones: 2.0,
                        over: 0.1,
                    },
                ),
                at(1.0, 1, Damp),
            ],
        ),
        (
            "touched harmonics",
            vec![
                at(0.0, 4, harmonic(4, Harmonic::Touched { node: 0.5 })),
                at(0.4, 3, harmonic(3, Harmonic::Touched { node: 0.749 })),
                at(0.8, 2, harmonic(2, Harmonic::Touched { node: 0.21 })),
            ],
        ),
        (
            "pinch and semi harmonics",
            vec![
                at(0.0, 3, harmonic(3, Harmonic::Pinch)),
                at(0.6, 3, harmonic(3, Harmonic::Semi)),
            ],
        ),
        (
            "feedback",
            vec![at(0.0, 2, harmonic(2, Harmonic::Feedback))],
        ),
        (
            "scrapes",
            vec![
                at(0.0, 5, scrape(false)),
                at(0.7, 4, scrape(true)),
                at(1.0, 4, Release),
            ],
        ),
    ]
}

fn moving(step: f64, off: bool) -> Vec<ControlPoint> {
    (0..12)
        .map(|i| ControlPoint {
            at: f64::from(i) * step,
            value: (!off || i % 5 != 4).then_some(f64::from(i % 3) / 2.0),
        })
        .collect()
}

/// A riff that uses the knob, the pedal and both amps.
fn riff() -> TrackEvents {
    let events = (0..24)
        .map(|i| {
            let string = [5, 4, 3, 2][i % 4];
            let mute = if i % 3 == 0 { 0.7 } else { 0.0 };
            let pick = Pick {
                mute,
                velocity: 0.5 + 0.02 * i as f64,
                ..note(string, (i % 5) as f64)
            };
            at(i as f64 * 0.0833, string, EventKind::Pick(pick))
        })
        .collect();
    let change = |at, sound| SoundChange { at, sound };
    TrackEvents {
        volume: moving(0.21, false),
        wah: moving(0.17, true),
        sounds: vec![
            change(0.5, AmpSound::Distorted),
            change(1.0, AmpSound::Clean),
            change(1.02, AmpSound::Distorted),
        ],
        ..track(events)
    }
}

#[test]
fn every_gesture_sounds_the_same_through_both_amps() {
    for (name, events) in gestures() {
        let events = track(events);
        for sound in [AmpSound::Clean, AmpSound::Distorted] {
            let mut both = Both::new(&[mixed(&events, sound)], 7, RATE);
            both.play(events.end + 1.5);
            both.assert_same(&format!("{name}, {sound:?}"));
        }
    }
}

#[test]
fn a_mix_with_double_takes_and_pedals_sounds_the_same() {
    let riff = riff();
    let chords = track(gestures().remove(0).1);
    let doubled = MixTrack {
        double_take: true,
        volume: 90,
        ..mixed(&riff, AmpSound::Distorted)
    };
    let muted = MixTrack {
        mute: true,
        ..mixed(&chords, AmpSound::Clean)
    };
    let tracks = [doubled, mixed(&riff, AmpSound::Clean), muted];
    let mut both = Both::new(&tracks, u64::MAX, RATE);
    both.play(4.0);
    both.assert_same("mix");
}

#[test]
fn every_sample_rate_sounds_the_same() {
    let riff = riff();
    for rate in [22_050, 48_000, 88_200, 192_000] {
        let mut both = Both::new(&[mixed(&riff, AmpSound::Clean)], 3, rate);
        both.play(2.0);
        both.assert_same(&format!("{rate} Hz"));
    }
}

#[test]
fn the_sample_song_sounds_the_same() {
    let song = sample_song();
    let options = ScheduleOptions {
        from: SongPos::default(),
        to: None,
        speed: Speed::default(),
    };
    let events = schedule(&song, 0, &options);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        let mut both = Both::new(&[mixed(&events, sound)], 0, RATE);
        both.play(events.end + 3.0);
        both.assert_same(&format!("sample song, {sound:?}"));
    }
}

#[test]
fn a_mix_changed_while_it_plays_sounds_the_same() {
    let riff = riff();
    let tracks = [
        mixed(&riff, AmpSound::Clean),
        mixed(&riff, AmpSound::Distorted),
    ];
    let mut both = Both::new(&tracks, 1, RATE);
    macro_rules! then {
        ($method:ident($($argument:expr),*)) => {
            both.rust.$method($($argument),*);
            both.blood.$method($($argument),*);
            both.play(0.3);
        };
    }
    both.play(0.3);
    then!(set_volume(0, 40));
    then!(set_mute(1, true));
    then!(set_mute(1, false));
    then!(set_solo(0, true));
    then!(set_listening(Some(AmpSound::Clean)));
    then!(play(0, 2, EventKind::Pick(note(2, 9.0))));
    then!(seek(0.7));
    then!(set_listening(None));
    then!(set_solo(0, false));
    then!(restart(1.2));
    both.play(3.0);
    both.assert_same("changed mix");
}

#[test]
fn an_edited_song_takes_over_the_same_way() {
    let before = riff();
    let mut after = riff();
    after.events.retain(|event| event.string != 4);
    after.sounds.clear();
    let old = [
        mixed(&before, AmpSound::Clean),
        mixed(&before, AmpSound::Distorted),
    ];
    let new = [
        mixed(&after, AmpSound::Distorted),
        mixed(&after, AmpSound::Clean),
        mixed(&before, AmpSound::Clean),
    ];
    let mut carried: Carried = [None; MAX_TRACKS];
    carried[0] = Some(1);
    carried[1] = Some(0);

    let mut both = Both::new(&old, 5, RATE);
    both.play(0.6);
    let mut next = Both::new(&new, 5, RATE);
    assert!(next.rust.is_seamless_after(&both.rust, &carried));
    assert!(next.blood.is_seamless_after(&both.blood, &carried));
    let unrelated: Carried = [None; MAX_TRACKS];
    assert!(!next.blood.is_seamless_after(&both.blood, &unrelated));

    next.rust.take_over(&mut both.rust, &carried, 0.65);
    next.blood.take_over(&mut both.blood, &carried, 0.65);
    drop(both);
    next.play(3.0);
    next.assert_same("taken over");
}

#[test]
fn a_guitar_alone_sounds_the_same() {
    let riff = riff();
    for take in [Take::Only, Take::FirstOfTwo, Take::SecondOfTwo] {
        let options = GuitarOptions {
            seed: 11,
            take,
            timing_spread: 0.004,
        };
        let mut rust = Guitar::new(AmpSound::Clean, options, RATE);
        let mut blood = BloodGuitar::new(AmpSound::Clean, options, RATE);
        let mut expected = vec![[0.0; 2]; RATE as usize];
        let mut actual = expected.clone();
        let mut render = |rust: &mut Guitar, blood: &mut BloodGuitar| {
            rust.render(&mut expected);
            blood.render(&mut actual);
            difference(&expected, &actual)
        };
        rust.load(&riff);
        blood.load(&riff);
        let mut heard = vec![render(&mut rust, &mut blood)];
        rust.seek(0.25);
        blood.seek(0.25);
        rust.play(0, EventKind::Pick(note(0, 3.0)));
        blood.play(0, EventKind::Pick(note(0, 3.0)));
        heard.push(render(&mut rust, &mut blood));
        rust.listen(Some(AmpSound::Distorted));
        blood.listen(Some(AmpSound::Distorted));
        heard.push(render(&mut rust, &mut blood));
        for (loudest, worst) in heard {
            assert_same(&format!("guitar, {take:?}"), loudest, worst);
        }
    }
}

/// Values no song should hold, which the guitar brings into range.
#[test]
fn values_out_of_range_sound_the_same() {
    let wild = [f64::NAN, f64::INFINITY, -5.0, 1e9, 0.4];
    let events = (0..40)
        .map(|i| {
            let value = wild[i % 5];
            let other = wild[i / 5 % 5];
            let kind = match i % 6 {
                0..=2 => EventKind::Pick(Pick {
                    velocity: value,
                    mute: other,
                    harmonic: Some(Harmonic::Touched { node: value }),
                    ..note(i % 6, 2.0)
                }),
                3 => Bend {
                    semitones: value,
                    over: other,
                },
                4 => Slide {
                    pitch: value,
                    over: other,
                },
                _ => Scrape {
                    up: true,
                    over: value,
                    velocity: other,
                    pitch: value,
                },
            };
            at(i as f64 * 0.05, i % 7, kind)
        })
        .collect();
    let controls = |scale: f64| {
        let point = |(i, &value): (usize, &f64)| ControlPoint {
            at: if i == 0 { value } else { i as f64 * scale },
            value: Some(value),
        };
        wild.iter().enumerate().map(point).collect()
    };
    let events = TrackEvents {
        volume: controls(0.3),
        wah: controls(0.4),
        ..track(events)
    };
    let mut both = Both::new(&[mixed(&events, AmpSound::Distorted)], 2, RATE);
    both.play(3.0);
    both.assert_same("wild values");
}
