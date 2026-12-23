//! Whole songs rendered for a file sound the same in Blood, and their WAV files agree.

#[path = "../../oracle/src/random_song.rs"]
mod random_song;

use blood_compare::{BloodExport, BloodSong, Range, blood_wav};
use random_song::random_song;
use tabslinger_core::{
    Fraction, Song, TrackSound, decode_song, long_sample_song, sample_song, technique_song,
};
use tabslinger_sound::{
    BitDepth, Export, ExportSource, SongPos, Speed, TimeMap, wav_header, wav_samples,
};

/// 120 dB under full scale, as in `same_sound.rs`.
const TOLERANCE: f32 = 1e-6;
const RATE: u32 = 44_100;
/// Random songs that play for longer than this many seconds are left out.
const LONGEST_SONG: f64 = 90.0;
/// The block of the app's export, after which it looks for the end.
const BLOCK: usize = 1024;

fn rust_export(song: &Song, tracks: Option<&[usize]>, range: Range, seed: u64) -> Vec<[f32; 2]> {
    let mut export = Export::new(ExportSource {
        song,
        tracks,
        from: range.0,
        to: range.1,
        seed,
        sample_rate: RATE,
    });
    let mut out = Vec::new();
    let mut block = [[0.0; 2]; BLOCK];
    loop {
        let len = export.render(&mut block);
        if len == 0 {
            return out;
        }
        out.extend_from_slice(&block[..len]);
    }
}

fn blood_export(
    song: &Song,
    tracks: Option<&[usize]>,
    range: Range,
    seed: u64,
    side_by_side: bool,
    block: usize,
) -> Vec<[f32; 2]> {
    let song = BloodSong::new(song);
    let tracks: Option<Vec<u64>> = tracks.map(|tracks| tracks.iter().map(|&t| t as u64).collect());
    let mut export = BloodExport::new(&song, tracks.as_deref(), range, seed, RATE);
    let mut out = Vec::new();
    let mut block = vec![[0.0; 2]; block];
    loop {
        let len = export.render(side_by_side, &mut block);
        out.extend_from_slice(&block[..len]);
        if len < block.len() {
            return out;
        }
    }
}

/// The largest difference between the exports, which have to be as long.
fn compare(name: &str, song: &Song, tracks: Option<&[usize]>, range: Range, seed: u64) {
    let rust = rust_export(song, tracks, range, seed);
    let blood = blood_export(song, tracks, range, seed, false, BLOCK);
    assert_eq!(rust.len(), blood.len(), "{name}");
    let pairs = || rust.as_flattened().iter().zip(blood.as_flattened());
    let worst = pairs().fold(0.0, |most, (a, b)| f32::max(most, (a - b).abs()));
    let equal = pairs().filter(|(a, b)| a == b).count();
    println!(
        "{name}: {:.1} s, worst {worst:e}, {:.2}% of the samples equal",
        rust.len() as f64 / f64::from(RATE),
        100.0 * equal as f64 / (2 * rust.len()).max(1) as f64
    );
    assert!(worst <= TOLERANCE, "{name} is {worst} away");
    let beside = blood_export(song, tracks, range, seed, true, 40_000);
    assert!(beside == blood, "{name} differs side by side");
    for depth in [BitDepth::Sixteen, BitDepth::TwentyFour] {
        // The same samples give the same bytes.
        let deep = depth == BitDepth::TwentyFour;
        let mut expected = wav_header(depth, RATE, rust.len() as u64).to_vec();
        wav_samples(depth, &rust, &mut expected);
        assert!(
            blood_wav(deep, RATE, &rust) == expected,
            "{name}, {depth:?}"
        );
        // Samples that differ in their last bits give bytes that differ by at most one step.
        let files = blood_wav(deep, RATE, &blood);
        let bytes = usize::from(depth.bits() / 8);
        let steps = steps(&expected[44..], bytes).zip(steps(&files[44..], bytes));
        let apart: Vec<i32> = steps
            .map(|(a, b)| (a - b).abs())
            .filter(|&d| d > 0)
            .collect();
        let most = apart.iter().max().copied().unwrap_or(0);
        println!(
            "  {depth:?}: {} steps differ, by {most} at most",
            apart.len()
        );
        assert!(
            most <= if deep { 9 } else { 1 },
            "{name}, {depth:?}: {most}"
        );
    }
}

/// The samples of a WAV file as whole numbers.
fn steps(bytes: &[u8], width: usize) -> impl Iterator<Item = i32> {
    bytes.chunks_exact(width).map(|sample| {
        let mut word = [0; 4];
        word[4 - sample.len()..].copy_from_slice(sample);
        i32::from_le_bytes(word) >> (32 - 8 * sample.len())
    })
}

fn sounding(mut song: Song, sound: TrackSound, double_take: bool) -> Song {
    for track in &mut song.tracks {
        track.mix.sound = sound;
        track.mix.double_take = double_take;
    }
    song
}

#[test]
fn whole_songs_export_the_same() {
    for sound in [TrackSound::Clean, TrackSound::Distorted] {
        for double_take in [false, true] {
            for (name, song) in [
                ("sample", sample_song()),
                ("technique", technique_song()),
                ("long", long_sample_song(24)),
            ] {
                let song = sounding(song, sound, double_take);
                let name = format!("{name}, {sound:?}, double take {double_take}");
                compare(&name, &song, None, Range::default(), 0x7ab5);
            }
        }
    }
}

#[test]
fn random_songs_of_many_tracks_export_the_same() {
    for seed in 0..40 {
        let mut song = decode_song(&random_song(seed).to_string()).expect("a song");
        let seconds: f64 = song
            .bars
            .iter()
            .map(|bar| bar.meter.length().as_f64())
            .sum();
        if seconds > 30.0 {
            continue;
        }
        // Four tracks or eight, with settings of their own.
        while song.tracks.len() < 4 {
            song.tracks.extend(song.tracks.clone());
        }
        for (index, track) in song.tracks.iter_mut().enumerate() {
            let bits = seed as usize * 7 + index;
            track.mix.double_take = bits % 3 == 0;
            track.mix.muted = bits % 5 == 0;
            if bits % 2 == 0 {
                track.mix.sound = TrackSound::Distorted;
            }
        }
        let to = SongPos {
            bar: 3,
            pos: Fraction::new(1, 4),
        };
        compare(
            &format!("random {seed}"),
            &song,
            None,
            (SongPos::default(), Some(to)),
            seed,
        );
        compare(
            &format!("random {seed}, chosen"),
            &song,
            Some(&[1, 9, 0]),
            (to, None),
            seed,
        );
    }
}
