//! Layout dumps of the sample songs and of seeded random ones.

use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, io};

use tabslinger_core::{
    BeatContent, Fret, Song, decode_song, encode_song, long_sample_song, sample_song,
    technique_song,
};
use tabslinger_engrave::{Engraver, LayoutOptions, dump_layout};

use crate::random_song::random_song;
use crate::writer::Golden;

/// The Blood tests hold those of the first random songs that are no longer than this.
const KEPT_SEEDS: u64 = 60;
const KEPT_BYTES: usize = 12_000;

/// What the test `two_voices_match_their_snapshot` of the Rust engraver compares with.
const VOICES_SNAPSHOT: &str =
    include_str!("../../../crates/tabslinger-engrave/tests/snapshots/voices__voices.snap");

/// The page width of the window, in staff spaces.
const WINDOW_WIDTH: f64 = 142.5;

/// The page width for the random song of `seed`: a narrow page has more ends of systems.
fn page_width(seed: u64) -> f64 {
    [WINDOW_WIDTH, 60.0, WINDOW_WIDTH, 25.0, 90.0][(seed / 3 % 5) as usize]
}

/// The dump of the last track.
fn dump(song: &Song, page_width: f64) -> String {
    let track = song.tracks.len() - 1;
    let options = LayoutOptions {
        page_width,
        ..LayoutOptions::default()
    };
    dump_layout(&Engraver::default().engrave(song, track, options, Vec::new()))
}

/// FNV-1a, 64 bits.
fn checksum(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    })
}

/// The page line of a dump, then one text for each system.
fn parts(dump: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for line in dump.lines() {
        if parts.is_empty() || line.starts_with("system ") {
            parts.push(String::new());
        }
        let part = parts.last_mut().expect("a part");
        part.push_str(line);
        part.push('\n');
    }
    parts
}

/// The page line, then the checksum of each system.
fn summary(dump: &str) -> String {
    let parts = parts(dump);
    let sums = parts[1..].iter().map(|part| checksum(part).to_string());
    let sums: Vec<String> = sums.collect();
    format!("{}|{}", parts[0].trim_end(), sums.join(" "))
}

pub fn write() -> io::Result<()> {
    let samples = [sample_song(), long_sample_song(300), technique_song()];
    let mut golden = Golden::new(
        "engrave",
        "Layout dumps: checksums of systems, and some in full.",
    );
    let mut sums: Vec<String> = samples
        .iter()
        .map(|song| summary(&dump(song, WINDOW_WIDTH)))
        .collect();
    // Its header, up to the second "---", belongs to the snapshot tool.
    let voices = VOICES_SNAPSHOT
        .splitn(3, "---\n")
        .last()
        .expect("a snapshot");
    sums.push(summary(voices));
    golden.strings("GOLDEN_SAMPLE_SUMS", &sums);
    let shown =
        |song: &Song, system: usize| parts(&dump(song, WINDOW_WIDTH)).swap_remove(system + 1);
    let systems = [
        shown(&samples[0], 1),
        shown(&samples[2], 0),
        shown(&samples[2], 1),
        shown(&samples[2], 3),
    ];
    golden.strings("GOLDEN_SYSTEMS", &systems);
    golden.save("engrave/golden/samples_golden_tests.blood")?;

    let texts = (0..KEPT_SEEDS).map(|seed| (seed, random_song(seed).to_string()));
    let kept = texts.filter(|(_, text)| text.len() <= KEPT_BYTES);
    let songs = kept.map(|(seed, text)| {
        let song = decode_song(&text).unwrap_or_else(|error| panic!("song {seed}: {error}"));
        (text, summary(&dump(&song, page_width(seed))))
    });
    let (texts, sums): (Vec<String>, Vec<String>) = songs.unzip();
    let mut golden = Golden::new(
        "engrave",
        "Random songs, and the checksums of their systems.",
    );
    golden.strings("GOLDEN_RANDOM_SONGS", &texts);
    golden.strings("GOLDEN_RANDOM_SUMS", &sums);
    golden.save("engrave/golden/random_golden_tests.blood")
}

/// Writes NAME.json and NAME.dump into `directory` for the sample songs and `count` random ones,
/// for `blood run engrave_dump.main`.
pub fn write_dumps(directory: &Path, count: u64) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let save = |name: &str, text: &str, width: f64| {
        let song = decode_song(text).unwrap_or_else(|error| panic!("{name}: {error}"));
        fs::write(directory.join(format!("{name}.json")), text)?;
        fs::write(directory.join(format!("{name}.dump")), dump(&song, width))
    };
    save("sample", &encode_song(&sample_song()), WINDOW_WIDTH)?;
    save("long", &encode_song(&long_sample_song(300)), WINDOW_WIDTH)?;
    save("technique", &encode_song(&technique_song()), WINDOW_WIDTH)?;
    for seed in 0..count {
        save(
            &format!("random-{seed}"),
            &random_song(seed).to_string(),
            page_width(seed),
        )?;
    }
    Ok(())
}

/// The middle of the times in microseconds.
fn median(mut times: Vec<Duration>) -> f64 {
    times.sort_unstable();
    times[times.len() / 2].as_secs_f64() * 1e6
}

/// Times opening a song and changing one fret in its middle.
pub fn measure() {
    const BARS: usize = 300;
    const ROUNDS: u8 = 200;
    let mut song = long_sample_song(BARS);
    let options = LayoutOptions::default();
    let mut opened = Vec::new();
    for _ in 0..ROUNDS {
        let start = Instant::now();
        let layout = Engraver::default().engrave(&song, 0, options, Vec::new());
        opened.push(start.elapsed());
        black_box(layout);
    }
    let mut engraver = Engraver::default();
    let mut layout = engraver.engrave(&song, 0, options, Vec::new());
    let mut edited = Vec::new();
    for round in 0..ROUNDS {
        let beat = &mut song.tracks[0].bars[BARS / 2].voices[0].beats[0];
        if let BeatContent::Notes { first, .. } = &mut beat.content {
            first.fret = Fret::Number(5 + round % 2);
        }
        let start = Instant::now();
        layout = engraver.engrave(&song, 0, options, layout.systems);
        edited.push(start.elapsed());
    }
    println!("open {BARS} bars: {:.1} us", median(opened));
    println!("edit one note of them: {:.1} us", median(edited));
}
