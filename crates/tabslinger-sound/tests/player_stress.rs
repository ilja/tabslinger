//! Ten minutes of play with an edit every second: every block must be rendered faster than it
//! sounds. Run with `cargo test --release -p tabslinger-sound --test player_stress -- --ignored
//! --nocapture`.

mod player_songs;

use std::time::{Duration, Instant};

use player_songs::{RATE, play, source};
use tabslinger_core::{OpenDocument, Song, TrackSound, sample_song};
use tabslinger_sound::{Command, PlayState, Playback, link};

const BLOCK: usize = 512;
const SECONDS: usize = 600;
const TRACKS: usize = 4;

/// A linear congruential step: the same edits on every run.
fn next(state: &mut u64) -> usize {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    (*state >> 33) as usize
}

/// Four tracks of the sample song, two of them distorted and one of those doubled.
fn band() -> Song {
    let mut song = sample_song();
    let lead = song.tracks[0].clone();
    song.tracks = vec![lead; TRACKS];
    for track in &mut song.tracks[2..] {
        track.mix.sound = TrackSound::Distorted;
    }
    song.tracks[3].mix.double_take = true;
    song
}

fn edit(song: &mut Song, random: &mut u64) {
    let track = next(random) % song.tracks.len();
    let bar = next(random) % song.bars.len();
    match next(random) % 5 {
        0 => song.bars[bar].tempo_bpm = 70 + (next(random) % 80) as u16,
        1 => song.tracks[track].bars[bar] = song.tracks[track].bars[0].clone(),
        2 => {
            for voice in &mut song.tracks[track].bars[bar].voices {
                voice.beats.clear();
            }
        }
        3 => {
            let mix = &mut song.tracks[track].mix;
            mix.muted = !mix.muted;
        }
        _ => song.tracks[track].bars[bar] = sample_song().tracks[0].bars[bar % 8].clone(),
    }
}

#[test]
#[ignore = "takes minutes; run by hand"]
fn ten_minutes_of_play_with_an_edit_every_second_never_underruns() {
    let mut song = band();
    let open = OpenDocument::new(song.clone());
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Loop(true));
    remote.send(Command::Metronome(true));
    remote.send(Command::Load(Playback::new(source(&open, &song), RATE)));
    remote.send(play(0.0));

    let budget = Duration::from_secs_f64(BLOCK as f64 / f64::from(RATE));
    let blocks_per_second = RATE as usize / BLOCK;
    let mut block = vec![[0.0; 2]; BLOCK];
    let mut random = 11;
    let (mut slowest, mut rendering, mut preparing) =
        (Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut late = 0;
    for _ in 0..SECONDS {
        edit(&mut song, &mut random);
        let started = Instant::now();
        let next = Playback::new(source(&open, &song), RATE);
        preparing = preparing.max(started.elapsed());
        remote.send(Command::Load(next));
        for _ in 0..blocks_per_second {
            let started = Instant::now();
            engine.render(&mut block);
            let took = started.elapsed();
            slowest = slowest.max(took);
            rendering += took;
            late += usize::from(took >= budget);
            assert!(block.iter().flatten().all(|x| x.abs() <= 1.0));
        }
        remote.collect();
        assert_eq!(remote.status().state, PlayState::Playing);
    }
    let played = budget * (SECONDS * blocks_per_second) as u32;
    println!(
        "played {played:?} in {rendering:?}; slowest block {slowest:?} of {budget:?}; \
         {late} late; slowest prepare {preparing:?}"
    );
    assert_eq!(late, 0);
}
