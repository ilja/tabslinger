//! A song as plain text lines that hold all of it, for hashes and for songs a test starts from.

use serde::Serialize;
use tabslinger_core::{Bar, Beat, BeatMarks, MasterBar, Song, Track};

pub fn json(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("a value that can be written")
}

/// "1/8 0 3:2|2 7 ~ {}|{}": the duration, each note as it is stored, and the marks of the beat.
fn beat_line(beat: &Beat) -> String {
    let duration = beat.duration;
    let mut line = format!("{} {} {}", duration.base, duration.dots, duration.tuplets);
    for note in beat.content.notes() {
        let tied = if note.tied { "~" } else { "-" };
        line += &format!(
            "|{} {} {tied} {}",
            note.string,
            note.fret,
            json(&note.marks)
        );
    }
    let plain = beat.marks == BeatMarks::default();
    line += &format!(
        "|{}",
        if plain {
            "{}".into()
        } else {
            json(&beat.marks)
        }
    );
    line
}

pub fn bar_lines(bar: &Bar, lines: &mut Vec<String>) {
    for voice in &bar.voices {
        lines.push("voice".into());
        lines.extend(voice.beats.iter().map(beat_line));
    }
}

fn master_line(bar: &MasterBar) -> String {
    [
        json(&bar.meter),
        json(&bar.key),
        bar.tempo_bpm.to_string(),
        json(&bar.section),
        bar.repeat_start.to_string(),
        json(&bar.repeat_end),
        json(&bar.ending),
        json(&bar.swing),
        json(&bar.start_sign),
        json(&bar.end_sign),
    ]
    .join("|")
}

fn track_line(track: &Track) -> String {
    let (name, instrument) = (json(&track.name), json(&track.instrument));
    let (tuning, mix) = (json(&track.tuning), json(&track.mix));
    format!("{name}|{instrument}|{tuning}|{}|{mix}", track.capo)
}

pub fn song_lines(song: &Song) -> Vec<String> {
    let (title, subtitle, artist) = (json(&song.title), json(&song.subtitle), json(&song.artist));
    let mut lines = vec![format!(
        "{title}|{subtitle}|{artist}|{}",
        song.voices_enabled
    )];
    lines.extend(song.bars.iter().map(master_line));
    for track in &song.tracks {
        lines.push(track_line(track));
        for bar in &track.bars {
            lines.push("bar".into());
            bar_lines(bar, &mut lines);
        }
    }
    lines
}

/// 64-bit FNV-1a of the lines, each closed by a line end.
pub fn hash(lines: &[String]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let bytes = lines
        .iter()
        .flat_map(|line| line.bytes().chain(std::iter::once(b'\n')));
    for byte in bytes {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}
