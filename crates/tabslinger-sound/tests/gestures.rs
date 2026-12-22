//! Arpeggio, pick scrape, volume swell and wah: their timing, and by measurement their sound.

mod common;

use common::*;
use tabslinger_core::{Arpeggio, ArpeggioSpeed, Beat, Fraction, Fret, Song, Strum, Swell, Wah};
use tabslinger_sound::{
    AmpSound, EventKind, Guitar, GuitarOptions, ScheduleOptions, SongPos, TrackEvents, schedule,
};

const RATE: u32 = 44_100;

fn arpeggio(beat: Beat, direction: Strum, speed: ArpeggioSpeed) -> Beat {
    marked(beat, |marks| {
        marks.arpeggio = Some(Arpeggio { direction, speed })
    })
}

fn swelled(beat: Beat, shape: Swell) -> Beat {
    marked(beat, |marks| marks.swell = Some(shape))
}

fn pedal(beat: Beat, wah: Wah) -> Beat {
    marked(beat, |marks| marks.wah = Some(wah))
}

/// A beat of length 1/`denominator` scraping string 6.
fn scraped(denominator: i64, direction: Strum) -> Beat {
    let mut beat = note_marks(
        beat(denominator, &[(6, 0)]),
        &format!(
            r#"{{"pick_scrape":"{}"}}"#,
            match direction {
                Strum::Down => "down",
                Strum::Up => "up",
            }
        ),
    );
    if let tabslinger_core::BeatContent::Notes { first, .. } = &mut beat.content {
        first.fret = Fret::Muted;
    }
    beat
}

/// The dry guitar playing `events` for `seconds`, one side.
fn render(
    events: &TrackEvents,
    sound: AmpSound,
    rate: u32,
    seconds: f64,
    block: usize,
) -> Vec<f64> {
    let mut guitar = Guitar::new(sound, GuitarOptions::default(), rate);
    guitar.load(events);
    let mut out = vec![[0.0; 2]; (seconds * f64::from(rate)) as usize];
    out.chunks_mut(block).for_each(|block| guitar.render(block));
    out.iter().map(|frame| f64::from(frame[0])).collect()
}

fn heard(song: &Song, sound: AmpSound, seconds: f64) -> Vec<f64> {
    render(&play(song), sound, RATE, seconds, 512)
}

fn window(samples: &[f64], rate: u32, from: f64, to: f64) -> &[f64] {
    let at = |seconds: f64| ((seconds * f64::from(rate)) as usize).min(samples.len());
    &samples[at(from)..at(to)]
}

fn rms(samples: &[f64]) -> f64 {
    (samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64).sqrt()
}

fn loudest(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// The largest step from one sample to the next.
fn steepest(samples: &[f64]) -> f64 {
    loudest(&samples.windows(2).map(|w| w[1] - w[0]).collect::<Vec<_>>())
}

/// The spectral centroid in hertz, from 60 Hz to 8 kHz.
fn centroid(samples: &[f64], rate: u32) -> f64 {
    let n = samples.len();
    let bin = f64::from(rate) / n as f64;
    let (mut weighted, mut total) = (0.0, 0.0);
    for k in (60.0 / bin) as usize..(8000.0 / bin) as usize {
        // Goertzel: the power of one bin.
        let coefficient = 2.0 * (std::f64::consts::TAU * k as f64 / n as f64).cos();
        let (mut a, mut b) = (0.0, 0.0);
        for (i, x) in samples.iter().enumerate() {
            let hann = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
            (a, b) = (x * hann + coefficient * a - b, a);
        }
        let magnitude = (a * a + b * b - coefficient * a * b).max(0.0).sqrt();
        weighted += magnitude * k as f64 * bin;
        total += magnitude;
    }
    weighted / total
}

/// The strongest repetition within the period of 100 Hz to 2 kHz, 0 to 1.
fn periodicity(samples: &[f64], rate: u32) -> f64 {
    let energy: f64 = samples.iter().map(|x| x * x).sum();
    let (short, long) = (rate as usize / 2000, rate as usize / 100);
    (short..long)
        .map(|lag| {
            let product: f64 = samples[lag..].iter().zip(samples).map(|(a, b)| a * b).sum();
            product / energy
        })
        .fold(0.0, f64::max)
}

const SIX: [(u8, u8); 6] = [(1, 0), (2, 0), (3, 1), (4, 2), (5, 2), (6, 0)];

/// `(time, string)` of the picks of a chord with `direction` and `speed` in a quarter.
fn rolled(direction: Strum, speed: ArpeggioSpeed) -> Vec<(f64, usize)> {
    let song = one_bar(vec![arpeggio(beat(4, &SIX), direction, speed)]);
    picks(&play(&song))
        .into_iter()
        .map(|(at, string, _)| (at, string))
        .collect()
}

#[test]
fn an_arpeggio_rolls_evenly_from_the_beat_and_ends_within_it() {
    let down = rolled(Strum::Down, ArpeggioSpeed::ThirtySecond);
    let strings: Vec<usize> = down.iter().map(|hit| hit.1).collect();
    assert_eq!(strings, [6, 5, 4, 3, 2, 1]);
    for (index, &(at, _)) in down.iter().enumerate() {
        near(at, 0.0625 * index as f64);
    }
    let up = rolled(Strum::Up, ArpeggioSpeed::ThirtySecond);
    assert_eq!(
        up.iter().map(|hit| hit.1).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6]
    );
    // 1/16 would run past the quarter: the last string still starts three quarters in.
    let slow = rolled(Strum::Down, ArpeggioSpeed::Sixteenth);
    near(slow[5].0, 0.375);
    // The fastest is still much slower than a strum.
    let fast = rolled(Strum::Down, ArpeggioSpeed::SixtyFourth);
    near(fast[1].0, 2.0 / 64.0);
}

#[test]
fn a_scrape_runs_for_its_beat_instead_of_a_pick() {
    let events = play(&one_bar(vec![scraped(2, Strum::Down)]));
    let first = events.events[0];
    assert!(
        matches!(first.kind, EventKind::Scrape { up: false, over, .. } if (over - 1.0).abs() < EXACT),
        "{first:?}"
    );
    assert!(picks(&events).is_empty());
}

#[test]
fn a_scrape_buzzes_and_falls_or_rises_with_its_direction() {
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        for (direction, falls) in [(Strum::Down, true), (Strum::Up, false)] {
            let samples = heard(&one_bar(vec![scraped(2, direction)]), sound, 1.0);
            let at = |from: f64| window(&samples, RATE, from, from + 0.15);
            let (early, late) = (centroid(at(0.05), RATE), centroid(at(0.75), RATE));
            let ratio = if falls { early / late } else { late / early };
            assert!(
                ratio > 1.3,
                "{sound:?} {direction:?}: {early:.0} then {late:.0}"
            );
            // Ridge after ridge: far from plain noise.
            let slow = if falls { 0.8 } else { 0.05 };
            let buzz = periodicity(window(&samples, RATE, slow, slow + 0.05), RATE);
            assert!(buzz > 0.2, "{sound:?} {direction:?}: {buzz}");
        }
        // About as loud as a picked note.
        let scrape = heard(&one_bar(vec![scraped(2, Strum::Down)]), sound, 1.0);
        let note = heard(&one_bar(vec![beat(2, &[(6, 0)])]), sound, 1.0);
        let ratio = rms(&scrape) / rms(&note);
        assert!((0.3..3.0).contains(&ratio), "{sound:?}: {ratio}");
    }
}

/// The level of each tenth of a second of a whole note with `shape`.
fn envelope(shape: Swell, sound: AmpSound) -> Vec<f64> {
    let song = one_bar(vec![swelled(beat(1, &[(3, 5), (4, 7)]), shape)]);
    let samples = heard(&song, sound, 2.0);
    (0..20)
        .map(|i| {
            rms(window(
                &samples,
                RATE,
                f64::from(i) * 0.1,
                f64::from(i + 1) * 0.1,
            ))
        })
        .collect()
}

#[test]
fn a_swell_turns_the_note_up_and_down_and_a_fade_in_has_no_attack() {
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        let plain = heard(&one_bar(vec![beat(1, &[(3, 5), (4, 7)])]), sound, 2.0);
        let attack = loudest(window(&plain, RATE, 0.0, 0.05));
        let fade = one_bar(vec![swelled(beat(1, &[(3, 5), (4, 7)]), Swell::In)]);
        let faded = heard(&fade, sound, 2.0);
        let start = loudest(window(&faded, RATE, 0.0, 0.05));
        assert!(start < attack * 0.02, "{sound:?}: {start} of {attack}");

        let rising = envelope(Swell::In, sound);
        assert!(
            rising[2] < rising[6] && rising[6] < rising[12],
            "{sound:?} {rising:?}"
        );
        let falling = envelope(Swell::Out, sound);
        assert!(falling[19] < falling[1] * 0.05, "{sound:?} {falling:?}");
        let both = envelope(Swell::Both, sound);
        assert!(
            both[9] > both[1] * 3.0 && both[9] > both[18] * 4.0,
            "{sound:?} {both:?}"
        );
    }
}

#[test]
fn a_fade_out_stays_down_until_the_next_pick_and_no_change_clicks() {
    let song = one_bar(vec![
        swelled(beat(4, &[(3, 5)]), Swell::Out),
        beat(4, &[]),
        beat(4, &[(3, 5)]),
        swelled(beat(4, &[(1, 3)]), Swell::In),
    ]);
    let events = play(&song);
    let back = events
        .volume
        .iter()
        .find(|point| point.at > 0.6 && point.value == Some(1.0))
        .expect("the knob comes back");
    near(back.at, 1.0 - 0.012);
    let samples = heard(&song, AmpSound::Clean, 2.0);
    // In the rest only the room is heard: the string was never stopped by hand.
    let rest = |samples: &[f64]| rms(window(samples, RATE, 0.75, 0.98));
    let unfaded = one_bar(vec![beat(4, &[(3, 5)]), beat(4, &[])]);
    let (faded, ringing) = (rest(&samples), rest(&heard(&unfaded, AmpSound::Clean, 1.0)));
    assert!(faded < ringing * 0.5, "{faded} of {ringing}");
    let plain = one_bar(vec![
        beat(4, &[(3, 5)]),
        beat(4, &[]),
        beat(4, &[(3, 5)]),
        beat(4, &[(1, 3)]),
    ]);
    let most = steepest(&heard(&plain, AmpSound::Clean, 2.0));
    assert!(steepest(&samples) < most * 1.1);
}

/// Eighths of the same chord with these marks on them.
fn wah_bar(marks: [Option<Wah>; 8]) -> Song {
    one_bar(
        marks
            .into_iter()
            .map(|mark| {
                let beat = beat(8, &[(2, 5), (3, 5), (4, 7)]);
                mark.map_or(beat.clone(), |wah| pedal(beat, wah))
            })
            .collect(),
    )
}

#[test]
fn the_wah_is_dark_closed_bright_open_and_glides_between() {
    use Wah::{Closed, Open};
    let closed = wah_bar([Some(Closed), None, None, None, None, None, None, None]);
    let open = wah_bar([Some(Open), None, None, None, None, None, None, None]);
    // Closed, then moving over the second quarter to open.
    let moving = wah_bar([Some(Closed), None, None, None, Some(Open), None, None, None]);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        for rate in [22_050, 44_100, 48_000, 96_000, 192_000] {
            let at = |song: &Song, from: f64| {
                let samples = render(&play(song), sound, rate, 1.5, 512);
                assert!(samples.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
                centroid(window(&samples, rate, from, from + 0.1), rate)
            };
            let (dark, bright) = (at(&closed, 0.05), at(&open, 0.05));
            // The amp that distorts adds highs of its own, to the closed pedal as to the open.
            let by = match sound {
                AmpSound::Clean => 2.0,
                AmpSound::Distorted => 1.12,
            };
            assert!(
                bright > dark * by,
                "{sound:?} {rate}: {dark:.0} {bright:.0}"
            );
            let glide = [0.45, 0.65, 0.85].map(|from| at(&moving, from));
            assert!(
                glide.windows(2).all(|pair| pair[1] > pair[0]),
                "{sound:?} {rate}: {glide:?}"
            );
        }
    }
}

#[test]
fn switching_and_moving_the_wah_does_not_click() {
    use Wah::{Closed, Off, Open};
    let busy = wah_bar([
        Some(Open),
        Some(Closed),
        Some(Off),
        Some(Open),
        Some(Off),
        Some(Closed),
        Some(Open),
        Some(Off),
    ]);
    let plain = wah_bar([None; 8]);
    let dark = wah_bar([Some(Closed), None, None, None, None, None, None, None]);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        let most = |song: &Song| steepest(&heard(song, sound, 2.0));
        let limit = most(&plain).max(most(&dark)) * 1.3;
        assert!(
            most(&busy) < limit,
            "{sound:?}: {} over {limit}",
            most(&busy)
        );
    }
}

#[test]
fn the_same_seed_gives_the_same_samples_at_any_block_size() {
    let song = one_bar(vec![
        pedal(scraped(4, Strum::Up), Wah::Closed),
        pedal(swelled(beat(4, &[(3, 5)]), Swell::Both), Wah::Open),
        arpeggio(beat(4, &SIX), Strum::Up, ArpeggioSpeed::SixtyFourth),
        pedal(beat(4, &[(1, 3)]), Wah::Off),
    ]);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        let events = play(&song);
        let whole = render(&events, sound, RATE, 2.0, 4096);
        for block in [1, 63, 512] {
            // Small blocks differ in the last bits, with or without these marks.
            let other = render(&events, sound, RATE, 2.0, block);
            let apart = whole.iter().zip(&other).map(|(a, b)| (a - b).abs());
            assert!(apart.fold(0.0, f64::max) < 1e-6, "{sound:?} {block}");
        }
    }
}

#[test]
fn the_pedal_and_the_knob_follow_the_written_place_over_repeats_and_from_the_middle() {
    let mut song = song(vec![vec![
        beat(4, &[(1, 0)]),
        pedal(beat(4, &[(1, 0)]), Wah::Open),
        swelled(beat(4, &[(1, 0)]), Swell::In),
        pedal(beat(4, &[(1, 0)]), Wah::Off),
    ]]);
    song.bars[0].repeat_start = true;
    song.bars[0].repeat_end = tabslinger_core::PlayCount::new(2);
    let whole = play(&song);
    let openings = |events: &TrackEvents| {
        let mut times: Vec<f64> = events
            .wah
            .windows(2)
            .filter(|pair| pair[0].value.is_none() && pair[1].value == Some(1.0))
            .map(|pair| pair[1].at)
            .collect();
        times.dedup();
        times
    };
    let times = openings(&whole);
    assert_eq!(times.len(), 2);
    near(times[0], 0.5 - 0.012);
    near(times[1], 2.5 - 0.012);
    // Starting inside the swell and the open pedal.
    let middle = schedule(
        &song,
        0,
        &ScheduleOptions {
            from: SongPos {
                bar: 0,
                pos: Fraction::new(5, 8),
            },
            ..ScheduleOptions::default()
        },
    );
    assert_eq!((middle.wah[0].at, middle.wah[0].value), (0.0, Some(1.0)));
    assert_eq!(
        (middle.volume[0].at, middle.volume[0].value),
        (0.0, Some(0.5))
    );
}

#[test]
fn a_song_without_marks_moves_no_control() {
    let events = play(&one_bar(vec![beat(4, &SIX)]));
    assert!(events.volume.is_empty() && events.wah.is_empty());
}

#[test]
fn a_fade_in_set_on_each_beat_has_no_attack_on_any_of_them() {
    let faded = |fret| swelled(beat(2, &[(3, fret)]), Swell::In);
    let onset = |second: Beat| {
        let song = one_bar(vec![faded(5), second]);
        loudest(window(
            &heard(&song, AmpSound::Distorted, 2.0),
            RATE,
            1.0,
            1.02,
        ))
    };
    // A faded rest leaves only the room of the note before; a second note adds no attack.
    let (note, room) = (onset(faded(7)), onset(swelled(beat(2, &[]), Swell::In)));
    assert!(note < room * 1.3, "{note} over {room}");
}

#[test]
fn a_faded_note_never_comes_back() {
    let rest = || beat(4, &[]);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        for let_ring in [false, true] {
            let note = with(beat(4, &[(6, 3)]), |marks| marks.let_ring = let_ring);
            let faded = swelled(note, Swell::Out);
            // Over rests the knob stays down: all that is left is the room, dying away.
            let rests = one_bar(vec![faded.clone(), rest(), rest(), rest()]);
            let held = heard(&rests, sound, 1.5);
            let loud = loudest(window(&held, RATE, 0.0, 0.5));
            let tail = |from: f64| loudest(window(&held, RATE, from, from + 0.3)) / loud;
            assert!(
                tail(1.2) < tail(0.6),
                "{sound:?} {} {}",
                tail(0.6),
                tail(1.2)
            );
            assert!(tail(1.2) < 0.05, "{sound:?} {} {}", tail(0.6), tail(1.2));
            // Turned up again, by the next pick or a fade in, nothing more is heard than that.
            let again = |second: Beat| {
                let mut events = play(&one_bar(vec![faded.clone(), second]));
                events
                    .events
                    .retain(|event| event.at < 0.4 || !matches!(event.kind, EventKind::Pick(_)));
                let samples = render(&events, sound, RATE, 1.5, 512);
                let apart: Vec<f64> = samples.iter().zip(&held).map(|(a, b)| a - b).collect();
                // The fade itself ends 12 ms sooner with something after it, so compare past it.
                loudest(window(&apart, RATE, 0.52, 1.5)) / loud
            };
            for second in [beat(4, &[(1, 0)]), swelled(rest(), Swell::In)] {
                let back = again(second);
                assert!(back < 0.01, "{sound:?} {let_ring}: {back}");
            }
        }
    }
}

#[test]
fn a_fade_out_stops_the_strings_before_the_knob_returns_at_each_repeat() {
    let mut song = one_bar(vec![
        beat(4, &[(1, 0)]),
        swelled(beat(4, &[(6, 3)]), Swell::Out),
    ]);
    song.bars[0].repeat_start = true;
    song.bars[0].repeat_end = tabslinger_core::PlayCount::new(2);
    let events = play(&song);
    let damped: Vec<f64> = events
        .events
        .iter()
        .filter(|event| event.kind == EventKind::Damp && event.string == 5)
        .map(|event| event.at)
        .collect();
    assert_eq!(damped.len(), 2, "{damped:?}");
    assert!(damped[0] < 1.0 - 0.012 && damped[1] < 3.0 - 0.012);
}

#[test]
fn a_faded_note_stays_gone_across_the_jump_of_a_repeat() {
    let note = with(beat(4, &[(6, 3)]), |marks| marks.let_ring = true);
    let rest = || beat(4, &[]);
    let mut song = one_bar(vec![rest(), rest(), rest(), swelled(note, Swell::Out)]);
    song.bars[0].repeat_start = true;
    song.bars[0].repeat_end = tabslinger_core::PlayCount::new(2);
    let events = play(&song);
    // The same, but with the knob left down after the first fade: only the room is heard.
    let mut shut = events.clone();
    let down = shut
        .volume
        .iter()
        .position(|point| point.value == Some(0.0));
    shut.volume.truncate(down.expect("a fade out") + 1);
    for sound in [AmpSound::Clean, AmpSound::Distorted] {
        let [samples, held] = [&events, &shut].map(|events| render(events, sound, RATE, 3.0, 512));
        let loud = loudest(window(&held, RATE, 1.5, 2.0));
        let apart: Vec<f64> = samples.iter().zip(&held).map(|(a, b)| a - b).collect();
        let back = loudest(window(&apart, RATE, 2.0, 3.0)) / loud;
        assert!(back < 0.01, "{sound:?}: {back}");
    }
}

#[test]
fn a_hammer_out_of_a_fade_out_still_sounds() {
    let from = note_marks(beat(4, &[(3, 5)]), r#"{"legato":true}"#);
    let song = one_bar(vec![swelled(from, Swell::Out), beat(4, &[(3, 7)])]);
    let samples = heard(&song, AmpSound::Clean, 1.0);
    assert!(rms(window(&samples, RATE, 0.52, 0.7)) > 0.01);
}

#[test]
fn a_scrape_rings_on_the_open_string_of_the_track() {
    let mut song = one_bar(vec![scraped(2, Strum::Down)]);
    let standard = heard(&song, AmpSound::Clean, 1.0);
    song.tracks[0].tuning = tabslinger_core::Tuning {
        open_midi: [64, 59, 55, 50, 45, 38],
    };
    let events = play(&song);
    assert!(matches!(
        events.events[0].kind,
        EventKind::Scrape { pitch, .. } if pitch == 38.0
    ));
    assert_ne!(standard, heard(&song, AmpSound::Clean, 1.0));
}

#[test]
fn a_tied_note_rings_on_from_a_fade_out_into_a_fade_in() {
    let note = || beat(2, &[(6, 3)]);
    let faded = || swelled(note(), Swell::Out);
    for shape in [Swell::In, Swell::Both] {
        let song = one_bar(vec![faded(), swelled(tied(note()), shape)]);
        for sound in [AmpSound::Clean, AmpSound::Distorted] {
            let samples = heard(&song, sound, 2.0);
            let loud = loudest(window(&samples, RATE, 0.0, 0.5));
            let turn = loudest(window(&samples, RATE, 0.995, 1.0)) / loud;
            let back = loudest(window(&samples, RATE, 1.3, 1.6)) / loud;
            assert!(
                turn < 0.1 && back > 0.04,
                "{shape:?} {sound:?}: {turn} {back}"
            );
        }
    }
    // Without a fade in the knob jumps back up, so the string is stopped first.
    for second in [tied(note()), swelled(tied(note()), Swell::Out)] {
        let events = play(&one_bar(vec![faded(), second]));
        let damped = events
            .events
            .iter()
            .any(|event| event.kind == EventKind::Damp);
        assert!(damped, "{events:?}");
    }
}

#[test]
fn a_fade_out_past_the_last_note_adds_no_event_after_the_end() {
    let rest = || beat(4, &[]);
    let note = || beat(4, &[(6, 3)]);
    let trailing_rests = one_bar(vec![note(), swelled(rest(), Swell::Out), rest()]);
    let cut_by_the_range = one_bar(vec![note(), swelled(note(), Swell::Out)]);
    let to_the_first_beat = ScheduleOptions {
        to: Some(SongPos {
            bar: 0,
            pos: Fraction::new(1, 16),
        }),
        ..ScheduleOptions::default()
    };
    for (events, end) in [
        (play(&trailing_rests), 0.5),
        (schedule(&cut_by_the_range, 0, &to_the_first_beat), 0.125),
    ] {
        near(events.end, end);
        assert!(
            events.events.iter().all(|event| event.at <= events.end),
            "{events:?}"
        );
    }
}
