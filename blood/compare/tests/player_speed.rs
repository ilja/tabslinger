//! How fast the Blood engine and export are in use. Run by hand with `cargo test --release --test
//! player_speed -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use blood_compare::{BloodExport, BloodPlayer, BloodSong, Range, Simple};
use tabslinger_core::{Song, TrackSound, sample_song};
use tabslinger_sound::{Export, ExportSource};

const RATE: u32 = 48_000;
const BLOCK: usize = 512;
const SECONDS: usize = 600;

/// Four tracks of the sample song, two of them distorted and one of those doubled.
fn band() -> Song {
    let mut song = sample_song();
    song.tracks = vec![song.tracks[0].clone(); 4];
    for track in &mut song.tracks[2..] {
        track.mix.sound = TrackSound::Distorted;
    }
    song.tracks[3].mix.double_take = true;
    song
}

/// A linear congruential step: the same edits on every run.
fn next(state: &mut u64) -> usize {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1);
    (*state >> 33) as usize
}

fn edit(song: &mut Song, random: &mut u64) {
    let track = next(random) % song.tracks.len();
    let bar = next(random) % song.bars.len();
    match next(random) % 4 {
        0 => song.bars[bar].tempo_bpm = 70 + (next(random) % 80) as u16,
        1 => song.tracks[track].bars[bar] = song.tracks[track].bars[0].clone(),
        2 => song.tracks[track].mix.muted = !song.tracks[track].mix.muted,
        _ => song.tracks[track].bars[bar] = sample_song().tracks[0].bars[bar % 8].clone(),
    }
}

#[test]
#[ignore = "takes a minute and measures the machine; run by hand"]
fn ten_minutes_of_play_with_an_edit_every_second_never_underruns() {
    let mut song = band();
    let mut player = BloodPlayer::new(RATE);
    player.send(Simple::Loop(true));
    player.send(Simple::Metronome(true));
    let ids: Vec<u64> = (0..8).collect();
    let load = |player: &mut BloodPlayer, song: &Song| {
        let song = BloodSong::new(song);
        let started = Instant::now();
        player.load(&song, 1, &ids[..4], &ids, 1.0, None, 7);
        started.elapsed()
    };
    load(&mut player, &song);
    player.send(Simple::Play {
        from: 0.0,
        count_in: false,
    });
    let budget = Duration::from_secs_f64(BLOCK as f64 / f64::from(RATE));
    let mut block = vec![[0.0; 2]; BLOCK];
    let mut random = 11;
    let (mut slowest, mut rendering, mut preparing, mut late) =
        (Duration::ZERO, Duration::ZERO, Duration::ZERO, 0);
    for _ in 0..SECONDS {
        edit(&mut song, &mut random);
        preparing = preparing.max(load(&mut player, &song));
        for _ in 0..RATE as usize / BLOCK {
            let started = Instant::now();
            assert_eq!(player.render(&mut block), 0, "rendering took memory");
            let took = started.elapsed();
            slowest = slowest.max(took);
            rendering += took;
            late += usize::from(took >= budget);
            assert!(block.as_flattened().iter().all(|x| x.abs() <= 1.0));
        }
        assert_eq!(player.status()[0], 3, "it plays on");
    }
    println!(
        "played {SECONDS} s in {rendering:?}; slowest block {slowest:?} of {budget:?}; \
         {late} late; slowest prepare {preparing:?}"
    );
    assert_eq!(late, 0);
}

#[test]
#[ignore = "measures the machine; run by hand"]
fn tracks_side_by_side_export_faster() {
    let mut song = band();
    song.tracks.extend(song.tracks.clone());
    let started = Instant::now();
    let mut export = Export::new(ExportSource {
        song: &song,
        tracks: None,
        from: Default::default(),
        to: None,
        seed: 1,
        sample_rate: RATE,
    });
    let mut block = [[0.0; 2]; 1024];
    while export.render(&mut block) > 0 {}
    println!("Rust {:?}", started.elapsed());
    let copy = BloodSong::new(&song);
    for (side_by_side, frames) in [(false, 1024), (true, 8192), (true, 65_536)] {
        let started = Instant::now();
        let mut export = BloodExport::new(&copy, None, Range::default(), 1, RATE);
        let mut block = vec![[0.0; 2]; frames];
        while export.render(side_by_side, &mut block) == frames {}
        let took = started.elapsed();
        println!("Blood, side by side {side_by_side}, blocks of {frames}: {took:?}");
    }
}
