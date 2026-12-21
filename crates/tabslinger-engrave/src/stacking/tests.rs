use super::*;
use crate::draw_item::Point;

fn bounds(x: f64, y: f64, width: f64, height: f64) -> Bounds {
    Bounds {
        at: Point { x, y },
        width,
        height,
    }
}

fn mark(class: MarkClass, left: f64, right: f64) -> Mark {
    Mark {
        class,
        left,
        right,
        height: 1.0,
        bar: 0,
        beat: 0,
        draw: Box::new(|_| Vec::new()),
    }
}

fn empty() -> Obstacles {
    Obstacles {
        header: Vec::new(),
        staff: Vec::new(),
        tab: Vec::new(),
        fixed: Vec::new(),
    }
}

fn boxes_of(stacked: &Stacked, class: MarkClass) -> Vec<Bounds> {
    stacked
        .boxes
        .iter()
        .filter(|mark| mark.class == class)
        .map(|mark| mark.bounds)
        .collect()
}

fn bottom(bounds: Bounds) -> f64 {
    bounds.at.y + bounds.height
}

#[test]
fn a_system_without_marks_keeps_the_plain_frame() {
    assert_eq!(stack(empty(), Vec::new()).frame, SystemFrame::PLAIN);
}

#[test]
fn later_classes_stack_outward_from_earlier_ones_that_they_meet() {
    let marks = vec![
        mark(MarkClass::PalmMute, 10.0, 20.0),
        mark(MarkClass::Vibrato, 18.0, 22.0),
        mark(MarkClass::LetRing, 40.0, 44.0),
    ];
    let stacked = stack(empty(), marks);
    let vibrato = boxes_of(&stacked, MarkClass::Vibrato)[0];
    let palm = boxes_of(&stacked, MarkClass::PalmMute)[0];
    let ring = boxes_of(&stacked, MarkClass::LetRing)[0];
    assert!((bottom(palm) - (vibrato.at.y - CLEARANCE)).abs() < 1e-9);
    // Out of the others' way, it stays next to the tab.
    assert_eq!(bottom(ring), bottom(vibrato));
}

#[test]
fn marks_of_one_class_share_a_line_clear_of_the_highest_obstacle() {
    let obstacles = Obstacles {
        tab: vec![bounds(10.0, TOP - 3.0, 2.0, 3.0)],
        ..empty()
    };
    let marks = vec![
        mark(MarkClass::PalmMute, 9.0, 13.0),
        mark(MarkClass::PalmMute, 30.0, 33.0),
    ];
    let placed = boxes_of(&stack(obstacles, marks), MarkClass::PalmMute);
    assert_eq!(placed[0].at.y, placed[1].at.y);
}

#[test]
fn a_tall_stack_between_the_staves_pushes_the_tab_down() {
    let marks = (0..6)
        .map(|index| Mark {
            height: 1.0,
            ..mark(
                [
                    MarkClass::Attack,
                    MarkClass::Harmonic,
                    MarkClass::Bend,
                    MarkClass::Vibrato,
                    MarkClass::LetRing,
                    MarkClass::PalmMute,
                ][index],
                10.0,
                14.0,
            )
        })
        .chain([mark(MarkClass::Dynamic, 11.0, 13.0)])
        .collect();
    let frame = stack(empty(), marks).frame;
    // Six marks of 1.0 with their clearances over the tab, one dynamic under the staff.
    let over_tab = 0.5 + 6.0 + 5.0 * CLEARANCE;
    let under_staff = 1.5;
    assert_eq!(frame.staff_top, T);
    assert!((frame.tab_top - frame.staff_bottom() - (over_tab + under_staff + 0.5)).abs() < 1e-9);
    assert!((frame.body - (BODY + frame.tab_shift())).abs() < 1e-9);
}

#[test]
fn high_ink_lifts_the_bar_number_line_and_the_row_makes_room() {
    let obstacles = Obstacles {
        header: vec![(0, bounds(4.0, ROW_TOP, 6.0, 2.25))],
        staff: vec![bounds(8.0, 0.0, 1.0, 1.0)],
        ..empty()
    };
    let stacked = stack(obstacles, Vec::new());
    assert!((stacked.header_rise - (0.0 - HEADER_CLEARANCE - 2.125)).abs() < 1e-9);
    let header = boxes_of(&stacked, MarkClass::BarLine)[0];
    assert!((header.at.y - ROW_TOP).abs() < 1e-9);
    assert!(stacked.frame.staff_top > T);
}

#[test]
fn marks_below_the_tab_make_the_row_taller() {
    let stacked = stack(empty(), vec![mark(MarkClass::Finger, 10.0, 11.0)]);
    let finger = boxes_of(&stacked, MarkClass::Finger)[0];
    assert!(stacked.frame.body >= bottom(finger));
    assert!(finger.at.y > BOTTOM);
}
