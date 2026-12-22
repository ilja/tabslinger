//! Songs, and the files that the Rust crate makes of them.

use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, io};

use tabslinger_core::{
    Song, decode_song, encode_song, long_sample_song, sample_song, technique_song,
};
use tabslinger_pdf::{BundledFonts, Paper, score_pdf};

use crate::cases::TITLES;
use crate::check_files::{bundled, hex};
use crate::random_song::random_song;
use crate::sheets;

const RANDOM_SONGS: u64 = 60;
/// So many bars take three pages, and the next eleven.
const LONG_BARS: usize = 60;
const TEN_BARS: usize = 210;

/// The page breaks of a song as `x y|system x y space,...;...`: the corner of the header, and the
/// rows of each page. Places are the bits of floats.
fn breaks(song: &Song, paper: sheets::Paper) -> String {
    let sheets = sheets::Sheets::lay_out(song, 0, paper);
    let pages = sheets.pages.iter().map(|rows| {
        let rows = rows.iter().map(|row| {
            let [x, y, space] = [row.at.0, row.at.1, row.space].map(f32::to_bits);
            format!("{} {x} {y} {space}", row.system)
        });
        rows.collect::<Vec<_>>().join(",")
    });
    let (x, y) = sheets.header_at;
    let pages = pages.collect::<Vec<_>>().join(";");
    format!("{} {}|{pages}", x.to_bits(), y.to_bits())
}

/// The page breaks of songs without bars, with a few and with many, on both papers.
pub fn all_breaks() -> Vec<String> {
    let mut empty = sample_song();
    empty.bars.clear();
    empty.tracks.iter_mut().for_each(|track| track.bars.clear());
    let songs = [
        empty,
        sample_song(),
        technique_song(),
        long_sample_song(120),
    ];
    let of_song = |song: &Song| sheets::Paper::ALL.map(|paper| breaks(song, paper));
    songs.iter().flat_map(of_song).collect()
}

fn fonts() -> BundledFonts {
    let fonts = bundled();
    BundledFonts {
        music: fonts.music,
        mono: fonts.mono,
        sans: fonts.sans,
        sans_bold: fonts.sans_bold,
    }
}

/// The songs, their files' names, the names of the documents and the papers.
fn cases() -> Vec<(String, Song, String, Paper)> {
    let mut cases = Vec::new();
    for paper in Paper::ALL {
        for (name, song) in [
            ("sample", sample_song()),
            ("techniques", technique_song()),
            ("long", long_sample_song(LONG_BARS)),
            ("ten", long_sample_song(TEN_BARS)),
        ] {
            let file = format!("{name}-{}", paper.label());
            cases.push((file, song, name.to_owned(), paper));
        }
    }
    // Every title in every place that takes what people write.
    for (index, title) in TITLES.into_iter().enumerate() {
        let mut song = long_sample_song(LONG_BARS);
        song.title = title.to_owned();
        song.subtitle = title.to_owned();
        song.artist = title.to_owned();
        song.tracks[0].name = title.to_owned();
        song.bars[0].section = Some(title.to_owned());
        cases.push((format!("title-{index}"), song, title.to_owned(), Paper::A4));
    }
    for seed in 0..RANDOM_SONGS {
        let text = random_song(seed).to_string();
        let song = decode_song(&text).unwrap_or_else(|error| panic!("song {seed}: {error}"));
        let paper = Paper::ALL[usize::from(seed % 2 == 1)];
        cases.push((
            format!("random-{seed}"),
            song,
            format!("Song {seed}"),
            paper,
        ));
    }
    cases
}

/// Writes NAME.json and NAME-rust.pdf for every song, and `scores.txt` that lists them as
/// `file|track|paper|name`.
pub fn write(directory: &Path) -> io::Result<()> {
    let mut list = String::new();
    for (file, song, name, paper) in cases() {
        let track = song.tracks.len() - 1;
        fs::write(directory.join(format!("{file}.json")), encode_song(&song))?;
        let pdf = score_pdf(&song, track, &name, paper, fonts()).map_err(io::Error::other)?;
        fs::write(directory.join(format!("{file}-rust.pdf")), pdf)?;
        let line = format!("{file}|{track}|{}|{}\n", paper.label(), hex(&name));
        list.push_str(&line);
    }
    fs::write(directory.join("scores.txt"), list)
}

/// Times a song of eleven pages, from the song to the bytes. The crate reads its fonts each time.
pub fn measure() {
    let song = long_sample_song(TEN_BARS);
    let mut times: Vec<Duration> = (0..60)
        .map(|_| {
            let start = Instant::now();
            drop(score_pdf(&song, 0, "ten", Paper::A4, fonts()));
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    println!("eleven pages: {:?}", times[times.len() / 2]);
}
