//! Turning a bar's beats into spaced columns.

use tabslinger_core::{Bar, Beat, Fraction, Fret};

/// Smallest horizontal gap between two neighbouring note centres.
pub(crate) const MIN_STEP: f64 = 3.25;
/// Smallest width of one bar, from its leading gap to its closing barline.
pub(crate) const MIN_BAR: f64 = 10.0;
/// Fixed gap before each bar's first column.
pub(crate) const LEAD: f64 = 2.5;
/// Base width of a fret mask.
const MASK_PADDING: f64 = 0.8;
/// Extra mask width per digit or letter.
const MASK_PER_CHAR: f64 = 0.9;

/// One time column of a bar: a beat or the silent fill after the last beat.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Column {
    pub(crate) beat: Option<usize>,
    pub(crate) duration: Fraction,
    pub(crate) mask: f64,
    pub(crate) step: f64,
}

/// The spaced columns of one bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BarSpacing {
    pub(crate) columns: Vec<Column>,
}

impl BarSpacing {
    /// Width of the bar at an unstretched rhythm step.
    pub(crate) fn natural(&self) -> f64 {
        LEAD + self.step_sum()
    }

    /// Sum of the column steps, without the leading gap.
    pub(crate) fn step_sum(&self) -> f64 {
        self.columns.iter().map(|column| column.step).sum()
    }
}

/// The drawn form of a fret: decimal without leading zeros, or `x` for a mute.
pub(crate) fn fret_token(fret: Fret) -> String {
    match fret {
        Fret::Number(number) => number.to_string(),
        Fret::Muted => "x".to_string(),
    }
}

/// Width of the paper mask behind one fret token.
pub(crate) fn mask_width(fret: Fret) -> f64 {
    MASK_PADDING + MASK_PER_CHAR * fret_token(fret).len() as f64
}

/// Space one bar's beats, appending the silent fill when the voice ends early.
pub(crate) fn space_bar(bar: &Bar) -> BarSpacing {
    let beats: &[Beat] = bar
        .voices
        .first()
        .map_or(&[][..], |voice| voice.beats.as_slice());
    let meter = bar.meter.length();
    let mut columns = Vec::new();
    let mut elapsed = Fraction::ZERO;
    for (index, beat) in beats.iter().enumerate() {
        let duration = beat.duration.length();
        elapsed = elapsed + duration;
        let mask = beat
            .content
            .notes()
            .map(|note| mask_width(note.fret))
            .fold(0.0_f64, f64::max);
        columns.push(Column {
            beat: Some(index),
            duration,
            mask,
            step: 0.0,
        });
    }
    if elapsed < meter {
        columns.push(Column {
            beat: None,
            duration: meter - elapsed,
            mask: 0.0,
            step: 0.0,
        });
    }
    for index in 0..columns.len() {
        let next_mask = columns.get(index + 1).map_or(0.0, |column| column.mask);
        let mask_floor = (columns[index].mask + next_mask) / 2.0 + 0.6;
        let floor = mask_floor.max(MIN_STEP);
        let rhythmic = 4.0 + 1.6 * (8.0 * columns[index].duration.as_f64()).log2();
        columns[index].step = floor.max(rhythmic);
    }
    let sum: f64 = columns.iter().map(|column| column.step).sum();
    if let Some(last) = columns.last_mut() {
        last.step += (MIN_BAR - LEAD - sum).max(0.0);
    }
    BarSpacing { columns }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{
        Bar, Beat, BeatContent, Duration, Fraction, Fret, Note, TimeSignature, Voice,
    };

    fn note(string: u8, fret: u8) -> Note {
        Note {
            string,
            fret: Fret::Number(fret),
        }
    }

    fn chord(notes: &[(u8, u8)]) -> BeatContent {
        let mut iter = notes.iter().map(|&(string, fret)| note(string, fret));
        let first = iter.next().unwrap();
        BeatContent::Notes {
            first,
            others: iter.collect(),
        }
    }

    fn beat(denominator: i64, content: BeatContent) -> Beat {
        Beat {
            duration: Duration::plain(denominator),
            content,
        }
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            meter: TimeSignature::COMMON,
            voices: vec![Voice { beats }],
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn eighth_step_is_four() {
        let beats = (0..8)
            .map(|i| beat(8, chord(&[(1 + (i % 6) as u8, 5)])))
            .collect();
        let spacing = space_bar(&bar(beats));
        assert_eq!(spacing.columns.len(), 8);
        for column in &spacing.columns {
            assert_close(column.step, 4.0);
        }
        assert_close(spacing.natural(), 2.5 + 32.0);
    }

    #[test]
    fn quarter_step_is_5_6() {
        let beats = vec![beat(4, chord(&[(1, 5)])); 4];
        let spacing = space_bar(&bar(beats));
        assert_eq!(spacing.columns.len(), 4);
        for column in &spacing.columns {
            assert_close(column.step, 5.6);
        }
        assert_close(spacing.natural(), 2.5 + 4.0 * 5.6);
    }

    #[test]
    fn half_step_is_7_2() {
        let beats = vec![beat(2, chord(&[(1, 5)])); 2];
        let spacing = space_bar(&bar(beats));
        assert_eq!(spacing.columns.len(), 2);
        for column in &spacing.columns {
            assert_close(column.step, 7.2);
        }
        assert_close(spacing.natural(), 2.5 + 2.0 * 7.2);
    }

    #[test]
    fn floor_keeps_room_for_masks_and_min_step() {
        // One-digit masks leave triplet eighths on the minimum step.
        let small = space_bar(&bar(vec![
            beat(12, chord(&[(1, 5)])),
            beat(12, chord(&[(1, 5)])),
            beat(12, chord(&[(1, 5)])),
        ]));
        for column in &small.columns[..3] {
            assert_close(column.step, 3.25);
        }

        // A wide token raises the floor for the step after it.
        let wide = space_bar(&bar(vec![
            beat(12, chord(&[(1, 100)])),
            beat(12, chord(&[(1, 100)])),
        ]));
        assert_close(wide.columns[0].step, (3.5 + 3.5) / 2.0 + 0.6);
    }

    #[test]
    fn silent_fill_closes_an_underfilled_bar() {
        let spacing = space_bar(&bar(vec![
            beat(4, chord(&[(1, 5)])),
            beat(4, chord(&[(1, 5)])),
            beat(4, chord(&[(1, 5)])),
        ]));
        assert_eq!(spacing.columns.len(), 4);
        let fill = &spacing.columns[3];
        assert_eq!(fill.beat, None);
        assert_eq!(fill.duration, Fraction::new(1, 4));
        assert_eq!(fill.mask, 0.0);

        let empty = space_bar(&bar(Vec::new()));
        assert_eq!(empty.columns.len(), 1);
        assert_eq!(empty.columns[0].beat, None);
        assert_eq!(empty.columns[0].duration, Fraction::new(1, 1));
        assert_eq!(empty.columns[0].mask, 0.0);
    }

    #[test]
    fn explicit_rest_occupies_time_with_no_mask() {
        let rest = Beat {
            duration: Duration::plain(4),
            content: BeatContent::Rest,
        };
        let spacing = space_bar(&bar(vec![
            rest,
            beat(4, chord(&[(1, 5)])),
            beat(2, chord(&[(1, 5)])),
        ]));
        assert_eq!(spacing.columns.len(), 3);
        assert_eq!(spacing.columns[0].beat, Some(0));
        assert_eq!(spacing.columns[0].mask, 0.0);
        let total = spacing
            .columns
            .iter()
            .fold(Fraction::ZERO, |sum, column| sum + column.duration);
        assert_eq!(total, Fraction::new(1, 1));
    }

    #[test]
    fn over_time_keeps_every_beat() {
        let spacing = space_bar(&bar(vec![beat(4, chord(&[(1, 5)])); 5]));
        assert_eq!(spacing.columns.len(), 5);
        for (index, column) in spacing.columns.iter().enumerate() {
            assert_eq!(column.beat, Some(index));
        }
        let total = spacing
            .columns
            .iter()
            .fold(Fraction::ZERO, |sum, column| sum + column.duration);
        assert_eq!(total, Fraction::new(5, 4));
    }
}
