//! Short songs for schedule tests: one track, 4/4 at 120 bpm, so a whole note lasts 2 s.

#![expect(
    dead_code,
    reason = "each test binary uses its own part of the helpers"
)]

use tabslinger_core::{
    Bar, Beat, BeatContent, BeatMarks, Duration, Fret, MasterBar, Note, NoteMarks, Song, Tuplet,
    Voice, new_document_song,
};
use tabslinger_sound::{Event, EventKind, Pick, ScheduleOptions, TrackEvents, schedule};

/// Times are exact but for float arithmetic; a human player's small differences are the
/// instrument's.
pub const EXACT: f64 = 1e-9;

/// A rest, or the notes `(string, fret)`, of length 1/`denominator`.
pub fn beat(denominator: i64, notes: &[(u8, u8)]) -> Beat {
    let mut notes = notes
        .iter()
        .map(|&(string, fret)| Note::new(string, Fret::Number(fret)));
    let content = match notes.next() {
        None => BeatContent::Rest,
        Some(first) => BeatContent::Notes {
            first,
            others: notes.collect(),
        },
    };
    Beat {
        content,
        ..Beat::rest(Duration::plain(denominator))
    }
}

pub fn triplet(denominator: i64, notes: &[(u8, u8)]) -> Beat {
    let mut beat = beat(denominator, notes);
    beat.duration.tuplets = Tuplet::TRIPLET.into();
    beat
}

/// The beat with `mark` on every note.
pub fn with(mut beat: Beat, mark: impl Fn(&mut NoteMarks)) -> Beat {
    if let BeatContent::Notes { first, others } = &mut beat.content {
        mark(&mut first.marks);
        others.iter_mut().for_each(|note| mark(&mut note.marks));
    }
    beat
}

pub fn tied(mut beat: Beat) -> Beat {
    if let BeatContent::Notes { first, others } = &mut beat.content {
        first.tied = true;
        others.iter_mut().for_each(|note| note.tied = true);
    }
    beat
}

pub fn marked(mut beat: Beat, mark: impl FnOnce(&mut BeatMarks)) -> Beat {
    mark(&mut beat.marks);
    beat
}

/// Marks as the file and MCP write them, e.g. `{"slide_out":"shift"}`.
pub fn note_marks(beat: Beat, json: &str) -> Beat {
    let marks: NoteMarks = serde_json::from_str(json).expect("note marks");
    with(beat, |note| *note = marks)
}

pub fn beat_marks(beat: Beat, json: &str) -> Beat {
    let marks: BeatMarks = serde_json::from_str(json).expect("beat marks");
    marked(beat, |beat| *beat = marks)
}

/// A song with one voice whose bars hold `bars`.
pub fn song(bars: Vec<Vec<Beat>>) -> Song {
    let mut song = new_document_song();
    let master: MasterBar = song.bars[0].clone();
    song.bars = vec![master; bars.len()];
    song.tracks[0].bars = bars
        .into_iter()
        .map(|beats| Bar {
            voices: vec![Voice { beats }],
        })
        .collect();
    song
}

pub fn one_bar(beats: Vec<Beat>) -> Song {
    song(vec![beats])
}

pub fn play(song: &Song) -> TrackEvents {
    schedule(song, 0, &ScheduleOptions::default())
}

/// The events of one string, counted 1 to 6 as in the tab.
pub fn on_string(events: &TrackEvents, string: u8) -> Vec<Event> {
    events
        .events
        .iter()
        .filter(|event| event.string + 1 == usize::from(string))
        .copied()
        .collect()
}

pub fn picks(events: &TrackEvents) -> Vec<(f64, usize, Pick)> {
    events
        .events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Pick(pick) => Some((event.at, event.string + 1, pick)),
            _ => None,
        })
        .collect()
}

/// `(time, semitones, over)` of every bend event.
pub fn bends(events: &TrackEvents) -> Vec<(f64, f64, f64)> {
    events
        .events
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Bend { semitones, over } => Some((event.at, semitones, over)),
            _ => None,
        })
        .collect()
}

pub fn releases(events: &TrackEvents) -> Vec<(f64, usize)> {
    events
        .events
        .iter()
        .filter(|event| event.kind == EventKind::Release)
        .map(|event| (event.at, event.string + 1))
        .collect()
}

pub fn near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= EXACT,
        "{actual} is not near {expected}"
    );
}

/// One line per event, for snapshots.
pub fn describe(events: &TrackEvents) -> String {
    let mut text = String::new();
    for event in &events.events {
        let what = match event.kind {
            EventKind::Pick(pick) => {
                let mut what = format!("pick {:.2} vel {:.2}", pick.pitch, pick.velocity);
                if pick.mute > 0.0 {
                    what.push_str(&format!(" mute {:.2}", pick.mute));
                }
                if pick.dead {
                    what.push_str(" dead");
                }
                if pick.style != Default::default() {
                    what.push_str(&format!(" {:?}", pick.style));
                }
                if let Some(harmonic) = pick.harmonic {
                    what.push_str(&format!(" {harmonic:?}"));
                }
                what
            }
            EventKind::Hammer { pitch, velocity } => {
                format!("hammer {pitch:.2} vel {velocity:.2}")
            }
            EventKind::Slide { pitch, over } => format!("slide {pitch:.2} over {over:.4}"),
            EventKind::Bend { semitones, over } => format!("bend {semitones:.3} over {over:.4}"),
            EventKind::Mute { depth } => format!("mute {depth:.2}"),
            EventKind::Release => "release".into(),
            EventKind::Damp => "damp".into(),
            EventKind::Scrape {
                up, over, velocity, ..
            } => {
                format!("scrape up {up} over {over:.4} vel {velocity:.2}")
            }
        };
        text.push_str(&format!("{:8.4} s{} {what}\n", event.at, event.string + 1));
    }
    text.push_str(&format!("{:8.4} end\n", events.end));
    text
}
