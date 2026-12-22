use tabslinger_core::{Bar, EndSign, MasterBar, StartSign, Swing};

use super::*;
use crate::ink::{ink_of, union};
use crate::test_song::song;

fn masters(count: usize) -> Vec<MasterBar> {
    song(vec![Bar::empty(); count]).bars
}

fn spans(count: usize) -> Vec<BarSpan> {
    (0..count)
        .map(|bar| BarSpan {
            bar,
            left: 20.0 * bar as f64,
            right: 20.0 * (bar + 1) as f64,
        })
        .collect()
}

#[test]
fn a_swing_sign_stands_only_where_the_feel_changes() {
    let mut bars = masters(4);
    bars[1].swing = Swing::Eighths;
    bars[2].swing = Swing::Eighths;
    let marked: Vec<usize> = marks(&bars, &spans(4))
        .iter()
        .map(|mark| mark.bar)
        .collect();
    assert_eq!(marked, [1, 3]);
}

#[test]
fn every_sign_is_drawn_inside_its_box_and_end_signs_end_at_their_barline() {
    let mut bars = masters(12);
    bars[0].start_sign = Some(StartSign::Segno);
    bars[0].swing = Swing::Eighths;
    bars[1].start_sign = Some(StartSign::Coda);
    bars[1].swing = Swing::Sixteenths;
    for (index, bar) in bars.iter_mut().enumerate().skip(2) {
        bar.swing = Swing::Straight;
        bar.end_sign = [
            EndSign::ToCoda,
            EndSign::Fine,
            EndSign::Dc,
            EndSign::DcAlFine,
            EndSign::DcAlCoda,
            EndSign::Ds,
            EndSign::DsAlFine,
            EndSign::DsAlCoda,
        ]
        .get(index - 2)
        .copied();
    }
    for mark in marks(&bars, &spans(12)) {
        let (left, right, height) = (mark.left, mark.right, mark.height);
        let items = (mark.draw)(0.0);
        let ink = union(&ink_of(items.iter())).expect("ink");
        assert!(ink.at.x >= left - 0.05, "bar {}: {ink:?} {left}", mark.bar);
        assert!(
            ink.at.x + ink.width <= right + 0.05,
            "bar {}: {ink:?} {right}",
            mark.bar
        );
        assert!(
            ink.at.y >= -height - 0.05 && ink.at.y + ink.height <= 0.05,
            "bar {}: {ink:?} {height}",
            mark.bar
        );
        if mark.bar > 2 && bars[mark.bar].end_sign.is_some() {
            assert!((right - (20.0 * (mark.bar + 1) as f64 - INSET)).abs() < 1e-9);
        }
    }
}
