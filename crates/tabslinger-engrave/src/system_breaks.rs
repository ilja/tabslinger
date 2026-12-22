//! Wrapping bars into systems and stretching a system to the page width.

use std::ops::Range;

use crate::beat_spacing::BarSpacing;
use crate::prefix::KeyRoom;

/// Tolerance for a bar or system to count as fitting the content width.
const FIT_EPSILON: f64 = 1e-9;

/// The width and stretch factor of one system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SystemFit {
    pub(crate) width: f64,
    pub(crate) overfull: bool,
    pub(crate) factor: f64,
}

/// Split bars into greedy systems, each as long as fits the content width. A bar wider than
/// the content width forms a system by itself.
pub(crate) fn split_systems(
    naturals: &[f64],
    keys: &[KeyRoom],
    content_width: f64,
) -> Vec<Range<usize>> {
    let mut systems = Vec::new();
    let mut start = 0;
    while start < naturals.len() {
        let mut used = 0.0;
        let mut end = start;
        let reserve = keys[start].opening;
        while end < naturals.len() {
            let inline = if end > start { keys[end].inline } else { 0.0 };
            let next = used + naturals[end] + inline;
            if end > start && reserve + next > content_width + FIT_EPSILON {
                break;
            }
            used = next;
            end += 1;
        }
        systems.push(start..end);
        start = end;
    }
    systems
}

/// Width, overflow flag and shared step factor of the system covering `range`.
pub(crate) fn justify(
    range: Range<usize>,
    spacings: &[BarSpacing],
    keys: &[KeyRoom],
    content_width: f64,
) -> SystemFit {
    let natural_sum: f64 = spacings[range.clone()]
        .iter()
        .map(BarSpacing::natural)
        .sum();
    let reserve = keys[range.start].opening;
    let changes: f64 = keys[range.start + 1..range.end]
        .iter()
        .map(|key| key.inline)
        .sum();
    let total = reserve + changes + natural_sum;
    let last = range.end == spacings.len();
    let overfull = total > content_width + FIT_EPSILON;
    let natural = last || overfull;
    let width = if natural { total } else { content_width };
    let factor = if natural {
        1.0
    } else {
        let fixed_sum: f64 = spacings[range.clone()].iter().map(BarSpacing::fixed).sum();
        let step_sum: f64 = spacings[range.clone()]
            .iter()
            .map(BarSpacing::step_sum)
            .sum();
        let available = width - reserve - changes - fixed_sum;
        if step_sum > 0.0 {
            available / step_sum
        } else {
            1.0
        }
    };
    SystemFit {
        width,
        overfull,
        factor,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beat_spacing::{BarSpacing, Column};
    use tabslinger_core::Fraction;

    const RESERVE: f64 = 8.0;

    /// `count` bars in one key that reserves `RESERVE`.
    fn keys(count: usize) -> Vec<KeyRoom> {
        vec![
            KeyRoom {
                opening: RESERVE,
                inline: 0.0
            };
            count
        ]
    }

    fn spacing(steps: &[f64]) -> BarSpacing {
        BarSpacing {
            prefix: 0.0,
            repeat_start: 0.0,
            repeat_end: 0.0,
            columns: steps
                .iter()
                .map(|&step| Column {
                    beats: Default::default(),
                    duration: Fraction::ZERO,
                    mask: 0.0,
                    left: 0.0,
                    right: 0.0,
                    lead: 0.0,
                    step,
                })
                .collect(),
        }
    }

    fn spacings(per_bar: &[&[f64]]) -> (Vec<BarSpacing>, Vec<f64>) {
        let bars: Vec<BarSpacing> = per_bar.iter().map(|steps| spacing(steps)).collect();
        let naturals = bars.iter().map(BarSpacing::natural).collect();
        (bars, naturals)
    }

    #[test]
    fn exact_fit_stays_on_one_system() {
        // Naturals 2.5+5 = 7.5 and 2.5+8 = 10.5, plus 6.5; with the reserve they total 32.5.
        let (_, naturals) = spacings(&[&[2.5, 2.5], &[4.0, 4.0], &[2.0, 2.0]]);
        assert_eq!(naturals, vec![7.5, 10.5, 6.5]);
        assert_eq!(
            split_systems(&naturals, &keys(naturals.len()), 30.0),
            vec![0..2, 2..3]
        );
        // A sum just inside the tolerance still fits.
        assert_eq!(
            split_systems(&naturals, &keys(naturals.len()), 30.0 - 5e-10),
            vec![0..2, 2..3]
        );
    }

    #[test]
    fn a_system_shares_one_justification_factor() {
        let (bars, _) = spacings(&[&[1.0, 1.0], &[1.0, 1.0, 1.0, 1.0], &[1.0, 1.0]]);
        let fit = justify(0..2, &bars, &keys(bars.len()), 20.0);
        assert_eq!(fit.width, 20.0);
        assert!(!fit.overfull);
        // (20 - 8 - 2*2.5) / (2 + 4) = 7 / 6.
        assert!((fit.factor - 7.0 / 6.0).abs() < 1e-12);
    }

    #[test]
    fn a_single_oversize_bar_keeps_its_natural_width() {
        let (bars, naturals) = spacings(&[&[1.0], &[40.0], &[1.0]]);
        assert_eq!(naturals, vec![3.5, 42.5, 3.5]);
        let ranges = split_systems(&naturals, &keys(naturals.len()), 20.0);
        assert_eq!(ranges, vec![0..1, 1..2, 2..3]);
        let fit = justify(1..2, &bars, &keys(bars.len()), 20.0);
        assert!(fit.overfull);
        assert_eq!(fit.width, RESERVE + 42.5);
        assert_eq!(fit.factor, 1.0);
    }

    #[test]
    fn the_last_system_stays_natural() {
        let (bars, _) = spacings(&[&[1.0, 1.0], &[1.0, 1.0]]);
        let fit = justify(0..2, &bars, &keys(bars.len()), 40.0);
        assert_eq!(fit.width, RESERVE + 4.5 + 4.5);
        assert!(!fit.overfull);
        assert_eq!(fit.factor, 1.0);

        let split = justify(1..2, &bars, &keys(bars.len()), 40.0);
        assert_eq!(split.width, RESERVE + 4.5);
        assert_eq!(split.factor, 1.0);
    }

    #[test]
    fn a_meter_prefix_counts_once_in_the_fixed_width() {
        let mut first = spacing(&[5.6; 4]);
        first.prefix = 2.75;
        let bars = vec![first, spacing(&[5.6; 4]), spacing(&[5.6; 4])];
        let fit = justify(0..2, &bars, &keys(bars.len()), 100.0);
        assert_eq!(fit.width, 100.0);
        let available = 100.0 - RESERVE - 2.75 - 2.0 * 2.5;
        assert!((fit.factor - available / (8.0 * 5.6)).abs() < 1e-12);
    }

    #[test]
    fn a_key_change_counts_unless_its_bar_opens_the_system() {
        let naturals = vec![10.0; 3];
        let mut rooms = keys(3);
        rooms[1].inline = 3.0;
        assert_eq!(split_systems(&naturals, &rooms, 30.0), vec![0..1, 1..3]);
    }

    #[test]
    fn three_hundred_bars_split_without_gaps() {
        let naturals = vec![12.0; 300];
        let ranges = split_systems(&naturals, &keys(naturals.len()), 134.5);
        assert_eq!(ranges.first().unwrap().start, 0);
        assert_eq!(ranges.last().unwrap().end, 300);
        for pair in ranges.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
        for range in &ranges {
            assert!(!range.is_empty());
            let total: f64 = RESERVE + naturals[range.clone()].iter().sum::<f64>();
            if range.len() > 1 {
                assert!(total <= 134.5 + FIT_EPSILON);
            }
            if range.end < 300 {
                assert!(total + naturals[range.end] > 134.5 + FIT_EPSILON);
            }
        }
    }
}
