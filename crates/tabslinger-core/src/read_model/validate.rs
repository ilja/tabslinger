//! What `validate` reports: short and long bars, and marks that lost their target.

use serde::Serialize;

use crate::{FillWarning, Fraction, Song, Touched, fill_warnings, next_note};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ValidateView {
    /// Structural problems; commands and the file decoder keep the model valid.
    pub errors: Vec<String>,
    pub warnings: Vec<Warning>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Warning {
    Fill(FillWarning),
    Dangling(DanglingTechnique),
}

/// A hammer-on or slide with no note on its string in the following beat; it stays in the song and is not drawn.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DanglingTechnique {
    pub code: &'static str,
    pub track: u32,
    pub bar: u32,
    pub voice: u32,
    pub pos: Fraction,
    pub string: u8,
}

pub fn validate(song: &Song) -> ValidateView {
    let fill = fill_warnings(song, &Touched::AllBars)
        .into_iter()
        .map(Warning::Fill);
    ValidateView {
        errors: Vec::new(),
        warnings: fill.chain(dangling(song).map(Warning::Dangling)).collect(),
    }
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
                                        .map(move |note| DanglingTechnique {
                                            code: "dangling_technique",
                                            track: number(track),
                                            bar: number(bar),
                                            voice: number(voice),
                                            pos,
                                            string: note.string,
                                        })
                                })
                        })
                })
        })
}
