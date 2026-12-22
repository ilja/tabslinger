//! Errors from validating and running an editing command.

use crate::{Fraction, Sign, SignPlace, Strum};

/// A command that cannot run; Display text is the MCP `message`.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum CommandError {
    #[error("There is no track {track}.")]
    NoTrack { track: u32 },
    #[error("A song keeps at least one track.")]
    CannotDeleteLastTrack,
    #[error("A song has at most {max} tracks.")]
    TooManyTracks { max: usize },
    #[error("Voice {voice} is off: multiple voices are not enabled for this song.")]
    VoicesDisabled { voice: u32 },
    #[error("Track {track} bar {bar} has notes in voices 2 to 4; clear them first.")]
    VoicesInUse { track: u32, bar: u32 },
    #[error("There is no bar {bar}; the song has {bars} bars.")]
    NoBar { bar: u32, bars: usize },
    #[error("There is no voice {voice}; voices are 1 to 4.")]
    NoVoice { voice: u32 },
    #[error("Position {pos} is outside bar {bar}, which lasts {length}.")]
    PosOutsideBar {
        bar: u32,
        pos: Fraction,
        length: Fraction,
    },
    #[error("No note values add up to position {pos} in bar {bar}.")]
    InvalidPos { bar: u32, pos: Fraction },
    #[error("No beat at bar {bar} pos {pos} voice {voice}. Beats there: {}.", list(.starts))]
    NoBeatAt {
        bar: u32,
        pos: Fraction,
        voice: u32,
        starts: Vec<Fraction>,
    },
    #[error("No note on string {string} at bar {bar} pos {pos} voice {voice}.")]
    NoNoteAt {
        bar: u32,
        pos: Fraction,
        voice: u32,
        string: u8,
    },
    #[error("There is no string {string}; strings are 1 to 6.")]
    InvalidString { string: u8 },
    #[error("Fret {fret} is out of range; frets are 0 to 24.")]
    InvalidFret { fret: u8 },
    #[error("String {string} appears twice in one beat.")]
    DuplicateString { string: u8 },
    #[error("Length {length} is not a note value; use 1, 1/2, 1/4 ... 1/128.")]
    InvalidLength { length: Fraction },
    #[error("{dots} dots; a note takes at most 3.")]
    InvalidDots { dots: u8 },
    #[error("Tuplet {n}:{m} cannot be added here; tuplets nest three deep and must stay exact.")]
    InvalidTuplet { n: u8, m: u8 },
    #[error(
        "The range takes only part of the tuplet at bar {bar} pos {pos}; take the whole group or stay inside it."
    )]
    SplitsTuplet { bar: u32, pos: Fraction },
    #[error("The beat at bar {bar} pos {pos} is in no tuplet.")]
    NoTuplet { bar: u32, pos: Fraction },
    #[error(
        "The note on string {string} at bar {bar} pos {pos} is muted; it has no pitch for this."
    )]
    MutedNote { bar: u32, pos: Fraction, string: u8 },
    #[error("A pick scrape is on a wound string, 4, 5 or 6, not {string}.")]
    ScrapeString { string: u8 },
    #[error(
        "The note on string {string} at bar {bar} pos {pos} is fretted; a pick scrape takes a muted note (fret \"x\")."
    )]
    ScrapeNeedsDeadNote { bar: u32, pos: Fraction, string: u8 },
    #[error("The beat after bar {bar} pos {pos} has no note on string {string} in this voice.")]
    NoNextNote { bar: u32, pos: Fraction, string: u8 },
    #[error("This technique goes on one note; give its string.")]
    StringRequired,
    #[error("This technique belongs to the whole beat; leave the string out.")]
    StringNotAllowed,
    #[error("The beat at bar {bar} pos {pos} is a rest; it plays nothing.")]
    RestBeat { bar: u32, pos: Fraction },
    #[error(
        "No string lies beside the note at bar {bar} pos {pos} to rake {}.",
        match direction {
            Strum::Down => "down from",
            Strum::Up => "up from",
        }
    )]
    NoRakeString {
        bar: u32,
        pos: Fraction,
        direction: Strum,
    },
    #[error("This technique does not take a range of beats.")]
    RangeNotAllowed,
    #[error("Bar {bar} already has {held} at its {}; a bar takes one sign there. Clear it first.", .at.word())]
    SignTaken { bar: u32, held: Sign, at: SignPlace },
    #[error("The next note on string {string} is not at bar {bar} pos {pos}.")]
    NotNextNote { bar: u32, pos: Fraction, string: u8 },
    #[error("The range ends before it starts.")]
    InvalidRange,
    #[error("Length {length} is not a time to shift; use more than 0 and at most one bar.")]
    InvalidTime { length: Fraction },
    #[error("The beat crosses the end of bar {bar} and there is no next bar.")]
    NoNextBar { bar: u32 },
    #[error(
        "Nothing to tie from: the beat before bar {bar} pos {pos} voice {voice} has no fret {fret} on string {string}."
    )]
    NoTieSource {
        bar: u32,
        pos: Fraction,
        voice: u32,
        string: u8,
        fret: String,
    },
    #[error("Bars {first} to {last} do not exist; the song has {bars} bars.")]
    InvalidBarRange { first: u32, last: u32, bars: usize },
    #[error("A song keeps at least one bar.")]
    CannotDeleteAllBars,
    #[error("Tempo {bpm} is out of range; tempo is 20 to 400 bpm.")]
    InvalidTempo { bpm: u16 },
    #[error("Capo {capo} is out of range; a capo is on fret 0 to 12.")]
    InvalidCapo { capo: u8 },
    #[error("The tuning is too high for capo {capo}: the top fret would sound above G9.")]
    TuningTooHigh { capo: u8 },
    #[error("The {field} is longer than 200 characters.")]
    TextTooLong { field: &'static str },
}

impl CommandError {
    /// MCP code: no_track, no_bar, no_voice, pos_outside_bar, invalid_pos, no_beat_at,
    /// no_note_at,
    /// invalid_string, invalid_fret, duplicate_string, invalid_length, invalid_dots,
    /// invalid_tuplet, no_tuplet, invalid_range, invalid_time, no_next_bar, no_tie_source,
    /// invalid_bar_range, cannot_delete_all_bars, muted_note, no_next_note, string_required,
    /// string_not_allowed, rest_beat, range_not_allowed,
    /// invalid_tempo, invalid_capo, tuning_too_high, text_too_long,
    /// cannot_delete_last_track, too_many_tracks, voices_disabled, voices_in_use.
    pub fn code(&self) -> &'static str {
        match self {
            CommandError::NoTrack { .. } => "no_track",
            CommandError::NoBar { .. } => "no_bar",
            CommandError::CannotDeleteLastTrack => "cannot_delete_last_track",
            CommandError::TooManyTracks { .. } => "too_many_tracks",
            CommandError::VoicesDisabled { .. } => "voices_disabled",
            CommandError::VoicesInUse { .. } => "voices_in_use",
            CommandError::NoVoice { .. } => "no_voice",
            CommandError::PosOutsideBar { .. } => "pos_outside_bar",
            CommandError::InvalidPos { .. } => "invalid_pos",
            CommandError::NoBeatAt { .. } => "no_beat_at",
            CommandError::NoNoteAt { .. } => "no_note_at",
            CommandError::InvalidString { .. } => "invalid_string",
            CommandError::InvalidFret { .. } => "invalid_fret",
            CommandError::DuplicateString { .. } => "duplicate_string",
            CommandError::InvalidLength { .. } => "invalid_length",
            CommandError::InvalidDots { .. } => "invalid_dots",
            CommandError::InvalidTuplet { .. } => "invalid_tuplet",
            CommandError::NoTuplet { .. } => "no_tuplet",
            CommandError::MutedNote { .. } => "muted_note",
            CommandError::ScrapeString { .. } => "scrape_string",
            CommandError::ScrapeNeedsDeadNote { .. } => "scrape_needs_dead_note",
            CommandError::NoNextNote { .. } => "no_next_note",
            CommandError::StringRequired => "string_required",
            CommandError::StringNotAllowed => "string_not_allowed",
            CommandError::RestBeat { .. } => "rest_beat",
            CommandError::NoRakeString { .. } => "no_rake_string",
            CommandError::RangeNotAllowed => "range_not_allowed",
            CommandError::SignTaken { .. } => "sign_taken",
            CommandError::NotNextNote { .. } => "not_next_note",
            CommandError::InvalidRange | CommandError::SplitsTuplet { .. } => "invalid_range",
            CommandError::InvalidTime { .. } => "invalid_time",
            CommandError::NoNextBar { .. } => "no_next_bar",
            CommandError::NoTieSource { .. } => "no_tie_source",
            CommandError::InvalidBarRange { .. } => "invalid_bar_range",
            CommandError::CannotDeleteAllBars => "cannot_delete_all_bars",
            CommandError::InvalidTempo { .. } => "invalid_tempo",
            CommandError::InvalidCapo { .. } => "invalid_capo",
            CommandError::TuningTooHigh { .. } => "tuning_too_high",
            CommandError::TextTooLong { .. } => "text_too_long",
        }
    }
}

fn list(values: &[Fraction]) -> String {
    values
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_and_no_beat_message_match_mcp() {
        let errors = [
            (CommandError::NoTrack { track: 2 }, "no_track"),
            (CommandError::NoBar { bar: 9, bars: 8 }, "no_bar"),
            (CommandError::NoVoice { voice: 5 }, "no_voice"),
            (
                CommandError::PosOutsideBar {
                    bar: 1,
                    pos: Fraction::new(1, 1),
                    length: Fraction::new(1, 1),
                },
                "pos_outside_bar",
            ),
            (
                CommandError::NoNoteAt {
                    bar: 1,
                    pos: Fraction::ZERO,
                    voice: 1,
                    string: 1,
                },
                "no_note_at",
            ),
            (CommandError::InvalidString { string: 7 }, "invalid_string"),
            (CommandError::InvalidFret { fret: 25 }, "invalid_fret"),
            (
                CommandError::DuplicateString { string: 1 },
                "duplicate_string",
            ),
            (
                CommandError::InvalidLength {
                    length: Fraction::new(3, 8),
                },
                "invalid_length",
            ),
            (CommandError::InvalidDots { dots: 4 }, "invalid_dots"),
            (CommandError::InvalidTuplet { n: 0, m: 2 }, "invalid_tuplet"),
            (CommandError::NoNextBar { bar: 8 }, "no_next_bar"),
            (
                CommandError::NoTieSource {
                    bar: 1,
                    pos: Fraction::new(1, 4),
                    voice: 1,
                    string: 4,
                    fret: "10".into(),
                },
                "no_tie_source",
            ),
            (
                CommandError::InvalidBarRange {
                    first: 10,
                    last: 10,
                    bars: 8,
                },
                "invalid_bar_range",
            ),
            (CommandError::CannotDeleteAllBars, "cannot_delete_all_bars"),
        ];
        for (error, code) in errors {
            assert_eq!(error.code(), code, "{error}");
        }
        let no_beat = CommandError::NoBeatAt {
            bar: 2,
            pos: Fraction::new(3, 8),
            voice: 1,
            starts: vec![
                Fraction::ZERO,
                Fraction::new(1, 2),
                Fraction::new(5, 8),
                Fraction::new(3, 4),
            ],
        };
        assert_eq!(no_beat.code(), "no_beat_at");
        assert_eq!(
            no_beat.to_string(),
            "No beat at bar 2 pos 3/8 voice 1. Beats there: 0, 1/2, 5/8, 3/4."
        );
    }
}
