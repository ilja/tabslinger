//! What `validate` reports: short and long bars, and marks that lost their target.

use serde::Serialize;

mod signs;

pub use signs::SignWarning;
use signs::sign_warnings;

use crate::{
    BarRef, Beat, CommandError, FillWarning, Fraction, PlayabilityWarning, Song, Strum, Touched,
    fill_warnings, next_note, playability_warnings,
};

/// Most entries `validate` lists, over all groups.
const MAX_ENTRIES: usize = 200;

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ValidateView {
    /// Structural problems; commands and the file decoder keep the model valid.
    pub errors: Vec<String>,
    pub fill_warnings: Vec<FillWarning>,
    pub dangling_techniques: Vec<DanglingTechnique>,
    pub playability: Vec<PlayabilityWarning>,
    /// Jumps without their target and signs nothing uses.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub signs: Vec<SignWarning>,
    /// Entries left out to stay within the limit.
    pub truncated: usize,
}

/// A hammer-on or slide with no note on its string in the following beat, or a rake with no
/// string beside its note; it stays in the song and is neither drawn nor played.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DanglingTechnique {
    pub code: &'static str,
    pub track: u32,
    pub bar: u32,
    pub voice: u32,
    pub pos: Fraction,
    pub string: u8,
}

/// Every warning for bars `first_bar..=last_bar` (1-based; the whole song by default).
pub fn validate(
    song: &Song,
    first_bar: Option<u32>,
    last_bar: Option<u32>,
) -> Result<ValidateView, CommandError> {
    let bar_count = u32::try_from(song.bars.len()).expect("bar count fits u32");
    let first = first_bar.unwrap_or(1);
    let last = last_bar.unwrap_or(bar_count);
    if first == 0 || first > last || last > bar_count {
        return Err(CommandError::InvalidBarRange {
            first,
            last,
            bars: song.bars.len(),
        });
    }
    let index = |number: u32| usize::try_from(number).expect("bar index fits usize");
    let touched = Touched::Bars(
        (0..song.tracks.len())
            .flat_map(|track| (index(first) - 1..index(last)).map(move |bar| BarRef { track, bar }))
            .collect(),
    );
    let mut view = ValidateView {
        errors: Vec::new(),
        fill_warnings: fill_warnings(song, &touched),
        dangling_techniques: dangling(song)
            .filter(|entry| (first..=last).contains(&entry.bar))
            .collect(),
        playability: playability_warnings(song, &touched),
        signs: sign_warnings(&song.bars)
            .into_iter()
            .filter(|entry| (first..=last).contains(&entry.bar))
            .collect(),
        truncated: 0,
    };
    view.truncate(MAX_ENTRIES);
    Ok(view)
}

impl ValidateView {
    /// Keep the first `limit` entries, fill warnings first and playability last.
    fn truncate(&mut self, limit: usize) {
        let total = self.fill_warnings.len()
            + self.signs.len()
            + self.dangling_techniques.len()
            + self.playability.len();
        self.fill_warnings.truncate(limit);
        let mut left = limit - self.fill_warnings.len();
        self.signs.truncate(left);
        left -= self.signs.len();
        self.dangling_techniques.truncate(left);
        self.playability
            .truncate(left - self.dangling_techniques.len());
        self.truncated = total.saturating_sub(limit);
    }
}

/// The string a rake should start beside, when the beat's rake finds none to cross.
fn lost_rake(beat: &Beat) -> Option<u8> {
    let rake = beat.marks.rake?;
    let strings = beat.content.notes().map(|note| note.string);
    let outermost = match rake.direction {
        Strum::Down => strings.max(),
        Strum::Up => strings.min(),
    };
    outermost.filter(|_| beat.rake_room(rake.direction) == 0)
}

fn dangling(song: &Song) -> impl Iterator<Item = DanglingTechnique> + '_ {
    let number = |index: usize| u32::try_from(index).expect("index fits u32") + 1;
    song.tracks
        .iter()
        .enumerate()
        .flat_map(move |(track, data)| {
            data.bars
                .iter()
                .enumerate()
                .flat_map(move |(bar, content)| {
                    content
                        .voices
                        .iter()
                        .enumerate()
                        .flat_map(move |(voice, line)| {
                            line.starts()
                                .into_iter()
                                .zip(&line.beats)
                                .enumerate()
                                .flat_map(move |(index, (pos, beat))| {
                                    beat.content
                                        .notes()
                                        .filter(move |note| {
                                            note.marks.needs_next_note()
                                                && next_note(
                                                    &data.bars,
                                                    bar,
                                                    voice,
                                                    index,
                                                    note.string,
                                                )
                                                .is_none()
                                        })
                                        .map(|note| note.string)
                                        .chain(lost_rake(beat))
                                        .map(move |string| DanglingTechnique {
                                            code: "dangling_technique",
                                            track: number(track),
                                            bar: number(bar),
                                            voice: number(voice),
                                            pos,
                                            string,
                                        })
                                })
                        })
                })
        })
}
