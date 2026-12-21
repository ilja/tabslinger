use super::measure::{RATE, at, harmonic, largest_step, pick, track};
use crate::events::{Event, EventKind, Harmonic, Pick, PickStyle, STRINGS, TrackEvents};
use crate::instrument::amp::AmpSound;
use crate::instrument::guitar::Guitar;
use crate::instrument::mixer::{MAX_TRACKS, MixTrack, Mixer};
use crate::instrument::voice::GuitarOptions;

/// Every kind of event on every string, a note each 70 ms for `seconds`.
fn busy(seconds: f64) -> TrackEvents {
    let mut events: Vec<Event> = Vec::new();
    for i in 0.. {
        let t = f64::from(i) * 0.07;
        if t >= seconds {
            break;
        }
        let string = i as usize % STRINGS;
        let pitch = 40.0 + f64::from(i % 29);
        let hit = Pick {
            velocity: 1.0,
            mute: if i % 5 == 0 { 0.75 } else { 0.0 },
            style: [
                PickStyle::Pick,
                PickStyle::Slap,
                PickStyle::Pop,
                PickStyle::Tap,
            ][i as usize % 4],
            dead: i % 11 == 0,
            harmonic: [
                None,
                None,
                Some(Harmonic::Pinch),
                None,
                Some(Harmonic::Feedback),
                Some(Harmonic::Semi),
                Some(Harmonic::Touched { node: 0.5 }),
            ][i as usize % 7],
            ..pick(pitch)
        };
        events.push(at(t, string, EventKind::Pick(hit)));
        let change = match i % 4 {
            0 => EventKind::Hammer {
                pitch: pitch + 2.0,
                velocity: 0.8,
            },
            1 => EventKind::Slide {
                pitch: pitch + 5.0,
                over: 0.1,
            },
            2 => EventKind::Bend {
                semitones: 2.0,
                over: 0.1,
            },
            _ => EventKind::Mute { depth: 1.0 },
        };
        events.push(at(t + 0.03, string, change));
        if i % 3 == 0 {
            events.push(at(t + 0.2, string, EventKind::Release));
        }
    }
    events.extend((0..STRINGS).map(|string| at(seconds + 0.3, string, EventKind::Release)));
    events.sort_by(|a, b| a.at.total_cmp(&b.at));
    track(events)
}

pub(super) fn part(events: &TrackEvents, sound: AmpSound) -> MixTrack<'_> {
    MixTrack {
        events,
        sound,
        double_take: false,
        volume: 80,
        mute: false,
        solo: false,
    }
}

/// Renders in blocks of the given sizes, over and over.
pub(super) fn render(mixer: &mut Mixer, len: usize, blocks: &[usize]) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; len];
    let mut rest = out.as_mut_slice();
    for &block in blocks.iter().cycle() {
        if rest.is_empty() {
            break;
        }
        let (now, later) = rest.split_at_mut(block.min(rest.len()));
        mixer.render(now);
        rest = later;
    }
    out
}

fn mono(frames: &[[f32; 2]]) -> Vec<f64> {
    frames
        .iter()
        .map(|f| f64::from(f[0] + f[1]) / 2.0)
        .collect()
}

pub(super) fn peak(frames: &[[f32; 2]]) -> f32 {
    frames
        .iter()
        .flatten()
        .fold(0.0, |peak, x| peak.max(x.abs()))
}

#[test]
fn block_sizes_and_jumps_do_not_change_the_samples() {
    let events = busy(1.0);
    let mut doubled = part(&events, AmpSound::Distorted);
    doubled.double_take = true;
    let tracks = [part(&events, AmpSound::Clean), doubled];
    let run = |blocks: &[usize]| {
        let mut mixer = Mixer::new(&tracks, 7, RATE);
        let mut out = render(&mut mixer, 20_000, blocks);
        mixer.seek(0.25);
        mixer.set_mute(0, true);
        out.extend(render(&mut mixer, 20_000, blocks));
        out
    };
    let whole = run(&[20_000]);
    assert!(whole == run(&[1, 7, 255, 256, 257, 1000]));
    assert!(whole == run(&[64]));
}

#[test]
fn the_seed_decides_the_samples() {
    let events = busy(0.5);
    let tracks = [part(&events, AmpSound::Clean)];
    let run = |seed| render(&mut Mixer::new(&tracks, seed, RATE), 20_000, &[512]);
    assert!(run(1) == run(1));
    assert!(run(1) != run(2));
}

#[test]
fn a_reset_guitar_plays_the_same_again_from_the_start() {
    let events = busy(0.5);
    let mut guitar = Guitar::new(AmpSound::Distorted, GuitarOptions::default(), RATE);
    guitar.load(&events);
    let mut first = vec![[0.0; 2]; 10_000];
    guitar.render(&mut first);
    guitar.reset();
    let mut fade = vec![[0.0; 2]; 221];
    guitar.render(&mut fade);
    let mut again = vec![[0.0; 2]; 10_000];
    guitar.render(&mut again);
    // The fade in of the jump covers its first 221 samples.
    assert!(first[500..] == again[500..]);
}

#[test]
fn a_note_starts_on_its_sample() {
    let events = track(vec![at(0.5, 0, EventKind::Pick(pick(64.0)))]);
    let options = GuitarOptions {
        timing_spread: 0.0,
        ..GuitarOptions::default()
    };
    let mut guitar = Guitar::new(AmpSound::Clean, options, RATE);
    guitar.load(&events);
    let mut out = vec![[0.0; 2]; 23_000];
    guitar.render(&mut out);
    let first = out.iter().position(|f| f[0] != 0.0);
    // The pick rests 4 ms on the string before the note; its click starts at once.
    assert!(matches!(first, Some(22_050..=22_052)), "{first:?}");
}

#[test]
fn a_jump_in_time_fades_instead_of_clicking() {
    let events = track(vec![
        at(0.0, 5, EventKind::Pick(pick(40.0))),
        at(1.0, 5, EventKind::Pick(pick(45.0))),
    ]);
    let tracks = [part(&events, AmpSound::Clean)];
    let mut mixer = Mixer::new(&tracks, 1, RATE);
    let before = mono(&render(&mut mixer, 20_000, &[512]));
    mixer.seek(0.5);
    let after = mono(&render(&mut mixer, 2_000, &[512]));
    let joined = [&before[18_000..], &after].concat();
    assert!(largest_step(&joined) <= largest_step(&before[18_000..]) * 1.25);
    assert_eq!(
        after[1_999], 0.0,
        "a note picked before the jump is not replayed"
    );
    // The old position fades out for 221 samples before the jump.
    assert!((mixer.position() - (0.5 + 1_779.0 / 44_100.0)).abs() < 1e-4);
}

#[test]
fn volume_mute_and_solo_change_without_clicks() {
    let events = track(vec![at(0.0, 5, EventKind::Pick(pick(40.0)))]);
    let tracks = [
        part(&events, AmpSound::Clean),
        part(&events, AmpSound::Clean),
    ];
    let mut mixer = Mixer::new(&tracks, 1, RATE);
    let full = mono(&render(&mut mixer, 10_000, &[512]));
    mixer.set_mute(0, true);
    mixer.set_solo(0, true);
    let gone = mono(&render(&mut mixer, 40_000, &[512]));
    mixer.set_mute(0, false);
    mixer.set_volume(0, 100);
    let back = mono(&render(&mut mixer, 10_000, &[512]));

    let steady = largest_step(&full[5_000..]) * 1.6;
    assert!(largest_step(&[&full[9_000..], &gone[..1_000]].concat()) <= steady);
    assert!(largest_step(&[&gone[39_000..], &back[..1_000]].concat()) <= steady);
    // Only the room is left once the muted solo track has faded.
    let level = |x: &[f64]| super::measure::decibels(x);
    assert!(level(&gone[30_000..]) < level(&full[5_000..]) - 15.0);
    assert!(level(&back[5_000..]) > level(&gone[30_000..]) + 10.0);
}

#[test]
fn a_long_loud_run_stays_finite_and_under_full_scale() {
    let events = busy(20.0);
    let mut tracks = vec![part(&events, AmpSound::Distorted); 6];
    tracks.extend(vec![part(&events, AmpSound::Clean); 2]);
    tracks.iter_mut().for_each(|t| t.volume = 100);
    let mut mixer = Mixer::new(&tracks, 3, RATE);
    let mut block = vec![[0.0; 2]; 4_410];
    let mut loudest = 0.0f32;
    for _ in 0..220 {
        mixer.render(&mut block);
        assert!(block.iter().flatten().all(|x| x.is_finite()));
        loudest = loudest.max(peak(&block));
    }
    assert!((0.5..1.0).contains(&loudest), "peak {loudest}");
    for _ in 0..100 {
        mixer.render(&mut block);
    }
    assert!(mixer.is_finished());
    assert!(peak(&block) < 1e-6);
}

#[test]
fn values_a_string_cannot_play_are_made_harmless() {
    let events = track(vec![
        at(0.0, 9, EventKind::Pick(pick(60.0))),
        at(
            0.0,
            0,
            EventKind::Pick(Pick {
                velocity: f64::NAN,
                mute: f64::INFINITY,
                ..harmonic(1e9, Harmonic::Touched { node: f64::NAN })
            }),
        ),
        at(
            f64::NAN,
            1,
            EventKind::Bend {
                semitones: f64::NAN,
                over: -1.0,
            },
        ),
        at(0.1, 1, EventKind::Pick(pick(-500.0))),
    ]);
    let tracks = vec![part(&events, AmpSound::Distorted); MAX_TRACKS + 3];
    let mut mixer = Mixer::new(&tracks, 1, RATE);
    mixer.set_volume(MAX_TRACKS + 1, 50);
    mixer.play(0, 17, EventKind::Release);
    mixer.seek(f64::INFINITY);
    mixer.seek(f64::NAN);
    let out = render(&mut mixer, 10_000, &[512]);
    assert!(out.iter().flatten().all(|x| x.is_finite() && x.abs() < 1.0));
}

#[test]
fn second_takes_beyond_the_voice_limit_are_left_out_quietest_first() {
    let events = busy(0.2);
    let doubled: Vec<MixTrack> = (0..MAX_TRACKS)
        .map(|index| MixTrack {
            double_take: true,
            // The first half are the quiet ones.
            volume: if index < MAX_TRACKS / 2 { 40 } else { 80 },
            ..part(&events, AmpSound::Clean)
        })
        .collect();
    let single: Vec<MixTrack> = doubled
        .iter()
        .map(|&track| MixTrack {
            double_take: track.volume == 80,
            ..track
        })
        .collect();
    let run = |tracks: &[MixTrack]| render(&mut Mixer::new(tracks, 3, RATE), 4_000, &[512]);

    assert!(run(&doubled) == run(&single));
}

#[test]
fn a_live_feedback_note_dies_like_a_plain_one() {
    let hit = Pick {
        harmonic: Some(Harmonic::Feedback),
        ..pick(52.0)
    };
    let events = track(Vec::new());
    let mut mixer = Mixer::new(&[part(&events, AmpSound::Distorted)], 1, RATE);
    mixer.play(0, 2, EventKind::Pick(hit));
    let out = render(&mut mixer, 30 * RATE as usize, &[512]);

    assert!(peak(&out[29 * RATE as usize..]) < 1e-3);
}

#[test]
fn a_muted_track_comes_back_in_time_without_what_it_missed() {
    let events = track(vec![
        at(0.1, 0, EventKind::Pick(pick(64.0))),
        at(1.0, 1, EventKind::Pick(pick(59.0))),
    ]);
    let muted = MixTrack {
        mute: true,
        ..part(&events, AmpSound::Clean)
    };
    let mut mixer = Mixer::new(&[muted], 1, RATE);
    render(&mut mixer, RATE as usize / 2, &[512]);
    mixer.set_mute(0, false);
    let out = render(&mut mixer, RATE as usize, &[512]);

    // The note of 0.1 s is gone; the one at 1 s starts on time.
    let half = RATE as usize / 2;
    assert!(peak(&out[..half - 200]) == 0.0);
    assert!(peak(&out[half - 200..half + 2_000]) > 0.01);
}

#[test]
fn seeking_does_not_walk_through_the_song() {
    let events = track(
        (0..1_000_000)
            .map(|i| at(f64::from(i) * 1e-3, 0, EventKind::Mute { depth: 0.5 }))
            .collect(),
    );
    let mut guitar = Guitar::new(AmpSound::Clean, GuitarOptions::default(), RATE);
    guitar.load(&events);

    let started = std::time::Instant::now();
    for _ in 0..1_000 {
        guitar.seek(999.0);
    }
    let took = started.elapsed().as_secs_f64();

    assert!(took < 0.5, "{took} s");
}
