//! Turning a bar's beats into spaced columns.

use tabslinger_core::{Bar, Fraction, Fret, MAX_VOICES, TimeSignature};

use crate::notation::PreparedBar;
use crate::techniques::{extra_room, sign_room};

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

/// One time column of a bar: the beats that start together, or silent fill.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Column {
    /// The beat of each voice that starts here.
    pub(crate) beats: [Option<usize>; MAX_VOICES as usize],
    pub(crate) duration: Fraction,
    pub(crate) mask: f64,
    /// Ink reaching left of the column centre, from prepared notation.
    pub(crate) left: f64,
    /// Ink reaching right of the column centre, from prepared notation.
    pub(crate) right: f64,
    /// Room of the grace notes or rake left of the column centre.
    pub(crate) lead: f64,
    pub(crate) step: f64,
}

/// The spaced columns of one bar, after its optional meter prefix.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BarSpacing {
    /// Width of the printed meter, or zero when it is suppressed.
    pub(crate) prefix: f64,
    /// Room of a repeat sign before the columns.
    pub(crate) repeat_start: f64,
    pub(crate) columns: Vec<Column>,
    /// Room of a repeat sign after them.
    pub(crate) repeat_end: f64,
}

impl BarSpacing {
    /// Width of the bar at an unstretched rhythm step.
    pub(crate) fn natural(&self) -> f64 {
        self.fixed() + self.step_sum()
    }

    /// Widen the last step until the bar is at least `width` wide.
    pub(crate) fn widen_to(&mut self, width: f64) {
        let short = width - self.natural();
        if let Some(last) = self.columns.last_mut() {
            last.step += short.max(0.0);
        }
    }

    /// Sum of the column steps, without the fixed prefix and leading gap.
    pub(crate) fn step_sum(&self) -> f64 {
        self.columns.iter().map(|column| column.step).sum()
    }

    /// The width that does not stretch: the meter prefix, repeat signs and the leading gap.
    pub(crate) fn fixed(&self) -> f64 {
        self.prefix + self.repeat_start + self.lead() + self.repeat_end
    }

    /// Gap before the first column, wide enough for its left ink.
    pub(crate) fn lead(&self) -> f64 {
        self.columns
            .first()
            .map_or(LEAD, |column| LEAD.max(column.left + 0.4))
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

/// Space the time columns of one bar.
pub(crate) fn space_bar(
    bar: &Bar,
    meter: TimeSignature,
    prefix: f64,
    prepared: &PreparedBar,
) -> BarSpacing {
    let meter = meter.length();
    let mut columns: Vec<Column> = prepared
        .times
        .iter()
        .enumerate()
        .map(|(index, &time)| Column {
            beats: Default::default(),
            duration: prepared
                .times
                .get(index + 1)
                .map_or(meter - time, |&next| next - time),
            mask: prepared.masks[index],
            left: 0.0,
            right: 0.0,
            lead: 0.0,
            step: 0.0,
        })
        .collect();
    let others = shared_signs(bar, prepared);
    for voice in &prepared.voices {
        let beats = bar.voices[voice.voice].beats.iter();
        let placed = voice.beats.iter().zip(&voice.columns);
        for (index, (beat, (prepared_beat, &at))) in beats.zip(placed).enumerate() {
            let column = &mut columns[at];
            column.beats[voice.voice] = Some(index);
            // Techniques stand beside the fret numbers and need their room past them.
            let (before, after) = extra_room(beat);
            // Another voice's sign may stand between the numbers and this room.
            let (other_before, other_after) = others[at];
            let past = |room: f64, sign: f64| {
                if room > 0.0 {
                    column.mask / 2.0 + room + sign
                } else {
                    0.0
                }
            };
            column.left = column
                .left
                .max(prepared_beat.left)
                .max(past(before, other_before))
                .max(prepared_beat.lead_left);
            column.lead = column.lead.max(prepared_beat.lead_left);
            column.right = column
                .right
                .max(prepared_beat.right)
                .max(past(after, other_after));
        }
    }
    // The last column lasts as long as its beats, also in an overfull bar.
    if let Some(last) = columns.last_mut() {
        let longest = prepared.voices.iter().filter_map(|voice| {
            let beat = last.beats[voice.voice]?;
            Some(bar.voices[voice.voice].beats[beat].duration.length())
        });
        if let Some(longest) = longest.max() {
            last.duration = longest;
        }
    }
    space_columns(&mut columns);
    let mut spacing = BarSpacing {
        prefix,
        repeat_start: 0.0,
        columns,
        repeat_end: 0.0,
    };
    let lead = spacing.lead();
    let sum = spacing.step_sum();
    if let Some(last) = spacing.columns.last_mut() {
        last.step += (MIN_BAR - lead - sum).max(0.0);
    }
    spacing
}

/// The widest signs beside the numbers of each column that voices share, left and right.
fn shared_signs(bar: &Bar, prepared: &PreparedBar) -> Vec<(f64, f64)> {
    let mut signs = vec![(0.0_f64, 0.0_f64); prepared.times.len()];
    if prepared.voices.len() < 2 {
        return signs;
    }
    for voice in &prepared.voices {
        let beats = bar.voices[voice.voice].beats.iter();
        for (beat, &at) in beats.zip(&voice.columns) {
            for note in beat.content.notes() {
                let (before, after) = sign_room(note);
                signs[at] = (signs[at].0.max(before), signs[at].1.max(after));
            }
        }
    }
    signs
}

/// Give every column its rhythm step.
fn space_columns(columns: &mut [Column]) {
    for index in 0..columns.len() {
        let next = columns.get(index + 1);
        let neighbour_mask = next.map_or(0.0, |column| column.mask);
        let mask_floor = (columns[index].mask + neighbour_mask) / 2.0 + 0.6;
        let ink_floor = columns[index].right + next.map_or(0.0, |column| column.left) + 0.4;
        // Numbers of two voices on one string reach further than the heads above them.
        let numbers = (columns[index].mask - MASK_PADDING) / 2.0;
        let lead_floor = next.map_or(0.0, |column| match column.lead {
            0.0 => 0.0,
            lead => numbers + lead,
        });
        let rhythmic = 4.0 + 1.6 * (8.0 * columns[index].duration.as_f64()).log2();
        columns[index].step = MIN_STEP
            .max(mask_floor)
            .max(ink_floor)
            .max(lead_floor)
            .max(rhythmic);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::prepare_bar;
    use tabslinger_core::{
        Bar, Beat, BeatContent, Duration, Fraction, Fret, Key, Note, TimeSignature, Tuning, Voice,
    };

    fn space(bar: &Bar, prefix: f64) -> BarSpacing {
        let prepared = prepare_bar(bar, TimeSignature::COMMON, Tuning::STANDARD, Key::E_MINOR);
        space_bar(bar, TimeSignature::COMMON, prefix, &prepared)
    }

    fn note(string: u8, fret: u8) -> Note {
        Note::new(string, Fret::Number(fret))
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
            marks: Default::default(),
        }
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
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
        let spacing = space(&bar(beats), 0.0);
        assert_eq!(spacing.columns.len(), 8);
        for (index, column) in spacing.columns.iter().enumerate() {
            assert_close(column.step, 4.0);
            // The first and sixth strings reach a ledger line here.
            let extent = if index % 6 == 0 || index % 6 == 5 {
                0.99
            } else {
                0.59
            };
            assert_close(column.left, extent);
            assert_close(column.right, extent);
        }
        assert_close(spacing.prefix, 0.0);
        assert_close(spacing.fixed(), 2.5);
        assert_close(spacing.natural(), 2.5 + 32.0);
    }

    #[test]
    fn quarter_step_is_5_6() {
        let beats = vec![beat(4, chord(&[(1, 5)])); 4];
        let spacing = space(&bar(beats), 0.0);
        assert_eq!(spacing.columns.len(), 4);
        for column in &spacing.columns {
            assert_close(column.step, 5.6);
        }
        assert_close(spacing.natural(), 2.5 + 4.0 * 5.6);
    }

    #[test]
    fn half_step_is_7_2() {
        let beats = vec![beat(2, chord(&[(1, 5)])); 2];
        let spacing = space(&bar(beats), 0.0);
        assert_eq!(spacing.columns.len(), 2);
        for column in &spacing.columns {
            assert_close(column.step, 7.2);
        }
        assert_close(spacing.natural(), 2.5 + 2.0 * 7.2);
    }

    #[test]
    fn floor_keeps_room_for_masks_and_min_step() {
        // One-digit masks leave triplet eighths on the minimum step.
        let small = space(
            &bar(vec![
                beat(12, chord(&[(1, 5)])),
                beat(12, chord(&[(1, 5)])),
                beat(12, chord(&[(1, 5)])),
            ]),
            0.0,
        );
        for column in &small.columns[..3] {
            assert_close(column.step, 3.25);
        }

        // A wide token raises the floor for the step after it.
        let wide_bar = bar(vec![
            beat(12, chord(&[(1, 100)])),
            beat(12, chord(&[(1, 100)])),
        ]);
        let high_open = Tuning { open_midi: [27; 6] };
        let prepared = prepare_bar(&wide_bar, TimeSignature::COMMON, high_open, Key::E_MINOR);
        let wide = space_bar(&wide_bar, TimeSignature::COMMON, 0.0, &prepared);
        assert_close(wide.columns[0].step, (3.5 + 3.5) / 2.0 + 0.6);
    }

    #[test]
    fn a_meter_prefix_widens_the_bar_without_changing_its_steps() {
        let spacing = space(&bar(vec![beat(4, chord(&[(1, 5)])); 4]), 2.75);
        assert_close(spacing.prefix, 2.75);
        assert_close(spacing.lead(), 2.5);
        assert_close(spacing.fixed(), 5.25);
        assert_close(spacing.step_sum(), 4.0 * 5.6);
        assert_close(spacing.natural(), 5.25 + 4.0 * 5.6);
    }

    #[test]
    fn silent_fill_closes_an_underfilled_bar() {
        let spacing = space(
            &bar(vec![
                beat(4, chord(&[(1, 5)])),
                beat(4, chord(&[(1, 5)])),
                beat(4, chord(&[(1, 5)])),
            ]),
            0.0,
        );
        assert_eq!(spacing.columns.len(), 4);
        let fill = &spacing.columns[3];
        assert_eq!(fill.beats[0], None);
        assert_eq!(fill.duration, Fraction::new(1, 4));
        assert_eq!(fill.mask, 0.0);

        let empty = space(&bar(Vec::new()), 0.0);
        assert_eq!(empty.columns.len(), 1);
        assert_eq!(empty.columns[0].beats[0], None);
        assert_eq!(empty.columns[0].duration, Fraction::new(1, 1));
        assert_eq!(empty.columns[0].mask, 0.0);
    }

    #[test]
    fn explicit_rest_occupies_time_with_no_mask() {
        let rest = Beat {
            duration: Duration::plain(4),
            content: BeatContent::Rest,
            marks: Default::default(),
        };
        let spacing = space(
            &bar(vec![
                rest,
                beat(4, chord(&[(1, 5)])),
                beat(2, chord(&[(1, 5)])),
            ]),
            0.0,
        );
        assert_eq!(spacing.columns.len(), 3);
        assert_eq!(spacing.columns[0].beats[0], Some(0));
        assert_eq!(spacing.columns[0].mask, 0.0);
        let total = spacing
            .columns
            .iter()
            .fold(Fraction::ZERO, |sum, column| sum + column.duration);
        assert_eq!(total, Fraction::new(1, 1));
    }

    #[test]
    fn notation_extents_widen_the_lead_and_the_step_before_next_ink() {
        let bar = bar(vec![beat(4, chord(&[(1, 5)])), beat(4, chord(&[(1, 5)]))]);
        let mut prepared = prepare_bar(&bar, TimeSignature::COMMON, Tuning::STANDARD, Key::E_MINOR);
        let beats = &mut prepared.voices[0].beats;
        (beats[0].left, beats[0].right) = (4.0, 3.0);
        (beats[1].left, beats[1].right) = (3.0, 0.0);
        let spacing = space_bar(&bar, TimeSignature::COMMON, 0.0, &prepared);
        // The first beat's left ink widens the lead past its floor of 2.5.
        assert_close(spacing.lead(), 4.4);
        // Right ink of the first beat plus left ink of the second, plus .4, exceeds 5.6.
        assert_close(spacing.columns[0].step, 6.4);
        assert_close(spacing.columns[1].step, 5.6);
    }

    #[test]
    fn over_time_keeps_every_beat() {
        let spacing = space(&bar(vec![beat(4, chord(&[(1, 5)])); 5]), 0.0);
        assert_eq!(spacing.columns.len(), 5);
        for (index, column) in spacing.columns.iter().enumerate() {
            assert_eq!(column.beats[0], Some(index));
        }
        let total = spacing
            .columns
            .iter()
            .fold(Fraction::ZERO, |sum, column| sum + column.duration);
        assert_eq!(total, Fraction::new(5, 4));
    }
}
