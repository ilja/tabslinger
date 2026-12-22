//! A looped or restarted range sounds as it is written from its first sample to its last.

mod player_songs;

use player_songs::{RATE, play, source};
use proptest::prelude::*;
use tabslinger_core::{
    Bar, Beat, BeatContent, BeatMarks, Duration, EndSign, Fraction, Fret, Note, NoteMarks,
    OpenDocument, Song, StartSign, Swing, TrackSound, Voice, long_sample_song, new_document_song,
    sample_song, technique_song,
};
use tabslinger_sound::{
    Command, Engine, EventKind, Playback, ScheduleOptions, SongPos, Speed, TimeMap, link,
    play_order, schedule,
};

/// How a range of bars is played.
#[derive(Clone, Copy)]
struct Run {
    /// The first and last bar, both from 0.
    bars: (usize, usize),
    speed: f64,
    rate: u32,
    block: usize,
    seed: u64,
}

/// Plays the bars of `run` once, or `passes` times round a loop, and returns the output with the
/// length of one pass in samples.
fn play_bars(open: &OpenDocument, run: Run, passes: usize) -> (Vec<[f32; 2]>, usize) {
    let Run {
        bars: (from_bar, to_bar),
        speed,
        rate,
        block,
        seed,
    } = run;
    let song = open.document().song();
    let mut source = source(open, song);
    source.seed = seed;
    source.speed = Speed::new(speed).expect("a speed");
    let at = |bar, pos| SongPos { bar, pos };
    source.range = Some((
        at(from_bar, Fraction::ZERO),
        Some(at(to_bar, Fraction::new(1024, 1))),
    ));
    let playback = Playback::new(source, rate);
    let map = TimeMap::new(song, Speed::new(speed).expect("a speed"));
    let first = map.first_played(from_bar).expect("played");
    let last = first
        + map.played()[first..]
            .iter()
            .position(|played| played.bar == to_bar)
            .expect("played");
    let start = map.seconds(first, Fraction::ZERO);
    let end = map.seconds(last, Fraction::new(1024, 1));
    let frame = |seconds: f64| (seconds * f64::from(rate)).round() as usize;
    let length = frame(end) - frame(start);

    let (mut remote, mut engine) = link(rate);
    remote.send(Command::Load(playback));
    remote.send(Command::Loop(passes > 1));
    remote.send(play(start));
    (render(&mut engine, length * passes, block), length)
}

fn render(engine: &mut Engine, frames: usize, block: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; frames];
    for chunk in out.chunks_mut(block) {
        engine.render(chunk);
    }
    out
}

fn loudest(out: &[[f32; 2]]) -> f32 {
    out.iter().flatten().fold(0.0, |max, x| x.abs().max(max))
}

fn quarter_notes(notes: [(u8, u8); 4]) -> Bar {
    let beats = notes.map(|(string, fret)| Beat {
        duration: Duration::plain(4.into()),
        content: BeatContent::Notes {
            first: Note {
                string,
                fret: Fret::Number(fret),
                tied: false,
                marks: NoteMarks::NONE,
            },
            others: Vec::new(),
        },
        marks: BeatMarks::default(),
    });
    Bar {
        voices: vec![Voice {
            beats: beats.into(),
        }],
    }
}

/// Two bars of a distorted lead at 112 BPM.
fn lead() -> Song {
    let mut song = new_document_song();
    song.bars.resize(2, song.bars[0].clone());
    song.bars.iter_mut().for_each(|bar| bar.tempo_bpm = 112);
    song.tracks[0].mix.sound = TrackSound::Distorted;
    song.tracks[0].bars = vec![
        quarter_notes([(1, 17), (1, 15), (1, 13), (1, 12)]),
        quarter_notes([(2, 17), (2, 12), (3, 14), (3, 12)]),
    ];
    song
}

#[test]
fn no_tenth_of_a_second_of_a_sounding_loop_is_silent() {
    // Every beat of the lead has a note. A bar before it keeps the range off the song start.
    let mut song = lead();
    song.bars.insert(0, song.bars[0].clone());
    let first = song.tracks[0].bars[0].clone();
    song.tracks[0].bars.insert(0, first);
    let open = OpenDocument::new(song);

    // The players' small differences come from the seed; 0x7ab5 is the app's.
    for seed in [0x7ab5, 1, 2, 3] {
        for (rate, block) in [(44_100, 64), (48_000, 512), (96_000, 1000)] {
            let run = Run {
                bars: (1, 2),
                speed: 1.0,
                rate,
                block,
                seed,
            };
            let (out, _) = play_bars(&open, run, 4);
            for (tenth, window) in out.chunks_exact(rate as usize / 10).enumerate() {
                assert!(
                    loudest(window) > 0.01,
                    "seed {seed} at {rate} Hz in blocks of {block}: silent {tenth} tenths in"
                );
            }
        }
    }
}

#[test]
fn every_picked_place_sounds_when_play_starts_there() {
    let songs = [
        sample_song(),
        technique_song(),
        long_sample_song(12),
        lead(),
    ];
    for (number, song) in songs.into_iter().enumerate() {
        let open = OpenDocument::new(song);
        let song = open.document().song();
        let picks: Vec<f64> = (0..song.tracks.len())
            .flat_map(|track| schedule(song, track, &ScheduleOptions::default()).events)
            .filter_map(|event| match event.kind {
                EventKind::Pick(pick) if !pick.dead => Some(event.at),
                _ => None,
            })
            .collect();
        for rate in [RATE, 48_000] {
            let (mut remote, mut engine) = link(rate);
            remote.send(Command::Load(Playback::new(source(&open, song), rate)));
            for &at in &picks {
                // From a standing start, as the jump of a loop clears the strings.
                remote.send(Command::Stop);
                render(&mut engine, rate as usize / 20, 512);
                remote.send(play(at));
                let out = render(&mut engine, rate as usize / 10, 512);
                assert!(
                    loudest(&out) > 0.001,
                    "song {number} at {rate} Hz: silent from {at} s"
                );
            }
        }
    }
}

/// The level of each 50 ms window in decibels, at least -60.
fn levels(out: &[[f32; 2]], rate: u32) -> Vec<f32> {
    out.chunks_exact(rate as usize / 20)
        .map(|window| 20.0 * loudest(window).max(0.001).log10())
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn each_pass_of_a_loop_sounds_like_the_same_bars_played_once(
        which in 0..3usize,
        from in any::<prop::sample::Index>(),
        bars in 0..3usize,
        distorted in any::<bool>(),
        double_take in any::<bool>(),
        speed in prop::sample::select(vec![0.5, 1.0, 1.6]),
        rate in prop::sample::select(vec![RATE, 48_000]),
        block in prop::sample::select(vec![64, 512, 1000]),
    ) {
        let mut song = [sample_song(), technique_song(), long_sample_song(24)][which].clone();
        for track in &mut song.tracks {
            track.mix.sound = if distorted { TrackSound::Distorted } else { TrackSound::Clean };
            track.mix.double_take = double_take;
        }
        let open = OpenDocument::new(song);
        let order = play_order(open.document().song());
        let first = from.index(order.len());
        let range = (order[first].bar, order[(first + bars).min(order.len() - 1)].bar);
        // A repeat can put the later bar before the first one plays.
        prop_assume!(range.0 <= range.1);

        let run = Run { bars: range, speed, rate, block, seed: 7 };
        let (once, length) = play_bars(&open, run, 1);
        let (looped, _) = play_bars(&open, run, 3);

        let once = levels(&once, rate);
        for (pass, out) in looped.chunks(length).enumerate() {
            // The first and last window hold the fade of a jump.
            let pass_levels = levels(out, rate);
            let inner = 1..pass_levels.len().saturating_sub(1);
            for window in inner {
                let (heard, expected) = (pass_levels[window], once[window]);
                prop_assert!(
                    (heard - expected).abs() < 1.0,
                    "pass {pass}, window {window}: {heard} dB, not {expected} dB"
                );
            }
        }
    }
}

#[test]
fn a_loop_over_bars_with_a_jump_between_them_plays_the_jump_every_time() {
    let mut song = long_sample_song(4);
    song.bars[0].start_sign = Some(StartSign::Segno);
    song.bars[1].end_sign = Some(EndSign::Ds);
    song.bars
        .iter_mut()
        .for_each(|bar| bar.swing = Swing::Eighths);
    let open = OpenDocument::new(song);
    // Bars 1 to 3, played as 1 2 1 2 3.
    let run = Run {
        bars: (0, 2),
        speed: 1.0,
        rate: RATE,
        block: 512,
        seed: 3,
    };
    let (once, length) = play_bars(&open, run, 1);
    let map = TimeMap::new(open.document().song(), Speed::default());
    assert_eq!(
        length,
        (map.seconds(5, Fraction::ZERO) * f64::from(RATE)) as usize
    );
    let (looped, _) = play_bars(&open, run, 2);
    let once = levels(&once, RATE);
    for out in looped.chunks(length) {
        let heard = levels(out, RATE);
        for window in 1..heard.len() - 1 {
            assert!(
                (heard[window] - once[window]).abs() < 1.0,
                "window {window}"
            );
        }
    }
}
