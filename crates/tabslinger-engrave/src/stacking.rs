//! Stacking marks outward from the staves, and growing a system to hold them.

use crate::draw_item::{Bounds, DrawItem, Point};
use crate::frame::SystemFrame;
use crate::metrics::{BODY, BOTTOM, STAFF_BOTTOM, T, TOP};

/// Top of the highest ink a row may hold, where the top of a plain bar pill is.
const ROW_TOP: f64 = -0.125;
/// Room between a mark and what it stacks on.
const CLEARANCE: f64 = 0.25;
/// Room between the bar number line and what stands under it.
const HEADER_CLEARANCE: f64 = 0.5;
/// Room kept between the staff side and the tab side of the space between the staves.
const STAFF_TAB_CLEARANCE: f64 = 0.5;
/// Room a mark hanging under the staff keeps from the tab, over the fret numbers.
const OVER_NUMBERS: f64 = 1.0;
/// Room below the lowest ink of the tab.
const BOTTOM_PAD: f64 = 0.5;

/// Where a mark stacks: on one side of one staff.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Zone {
    AboveStaff,
    BelowStaff,
    AboveTab,
    BelowTab,
}

/// What a mark is. Within a zone, marks stack outward from their staff in this order.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MarkClass {
    // Above the staff, nearest first.
    Fermata,
    TupletAbove,
    Trill,
    Text,
    ChordName,
    Rasgueado,
    PlayCount,
    Ending,
    /// Bar numbers, pills, section and tempo marks.
    BarLine,
    // Under the staff, nearest first.
    TupletBelow,
    Dynamic,
    // Above the tab, nearest first.
    Attack,
    Harmonic,
    Bend,
    Whammy,
    Vibrato,
    LetRing,
    PalmMute,
    // Below the tab.
    Finger,
    // By their notes, never stacked.
    Grace,
    GraceTab,
    Articulation,
    Parentheses,
    LeftFinger,
    Tremolo,
}

impl MarkClass {
    pub(crate) fn zone(self) -> Zone {
        match self {
            MarkClass::Fermata
            | MarkClass::TupletAbove
            | MarkClass::Trill
            | MarkClass::Text
            | MarkClass::ChordName
            | MarkClass::BarLine
            | MarkClass::Rasgueado
            | MarkClass::PlayCount
            | MarkClass::Ending
            | MarkClass::Grace
            | MarkClass::Articulation
            | MarkClass::Parentheses
            | MarkClass::LeftFinger
            | MarkClass::Tremolo => Zone::AboveStaff,
            MarkClass::TupletBelow | MarkClass::Dynamic => Zone::BelowStaff,
            MarkClass::Attack
            | MarkClass::Harmonic
            | MarkClass::Bend
            | MarkClass::Whammy
            | MarkClass::Vibrato
            | MarkClass::LetRing
            | MarkClass::PalmMute
            | MarkClass::GraceTab => Zone::AboveTab,
            MarkClass::Finger => Zone::BelowTab,
        }
    }
}

impl MarkClass {
    /// Its marks of one system share a line; the others stand each next to their own notes.
    fn is_aligned(self) -> bool {
        !matches!(
            self,
            MarkClass::Fermata | MarkClass::TupletAbove | MarkClass::TupletBelow
        )
    }
}

/// The room one mark of a system takes, for the tests and for later overlays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarkBox {
    pub class: MarkClass,
    /// The bar and beat the mark starts on.
    pub bar: usize,
    pub beat: usize,
    pub bounds: Bounds,
}

/// Draws a mark whose box starts at the given y: its bottom in the zones above a staff, its
/// top in the zones below one.
pub(crate) type Draw = Box<dyn FnOnce(f64) -> Vec<DrawItem>>;

/// A mark that waits for its place. Its y is in the plain positions of its staff.
pub(crate) struct Mark {
    pub(crate) class: MarkClass,
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) height: f64,
    pub(crate) bar: usize,
    pub(crate) beat: usize,
    pub(crate) draw: Draw,
}

/// What a system holds before its marks are placed, in the plain positions of the staves.
pub(crate) struct Obstacles {
    /// The bar number line at its plain height.
    pub(crate) header: Vec<(usize, Bounds)>,
    pub(crate) staff: Vec<Bounds>,
    pub(crate) tab: Vec<Bounds>,
    /// Marks that stand by their notes, which the stacked marks keep clear of too.
    pub(crate) fixed: Vec<MarkBox>,
}

/// A system with its marks placed.
pub(crate) struct Stacked {
    pub(crate) frame: SystemFrame,
    /// How far the bar number line moves from its plain height, in the staff's positions.
    pub(crate) header_rise: f64,
    /// The mark items, already in their final places.
    pub(crate) items: Vec<DrawItem>,
    /// Final boxes of the bar number line and every mark.
    pub(crate) boxes: Vec<MarkBox>,
}

/// The boxes each zone stacks on.
struct Skyline {
    staff: Vec<Bounds>,
    tab: Vec<Bounds>,
}

impl Skyline {
    fn boxes(&mut self, zone: Zone) -> &mut Vec<Bounds> {
        match zone {
            Zone::AboveStaff | Zone::BelowStaff => &mut self.staff,
            Zone::AboveTab | Zone::BelowTab => &mut self.tab,
        }
    }
}

struct Placed {
    mark: MarkBox,
    items: Vec<DrawItem>,
}

/// Place the marks class by class, the bar number line over all of them, then size the system.
pub(crate) fn stack(obstacles: Obstacles, mut marks: Vec<Mark>) -> Stacked {
    let Obstacles {
        header,
        staff,
        tab,
        fixed,
    } = obstacles;
    let mut skyline = Skyline { staff, tab };
    for mark in &fixed {
        skyline.boxes(mark.class.zone()).push(mark.bounds);
    }
    marks.sort_by(|a, b| a.class.cmp(&b.class).then(a.left.total_cmp(&b.left)));
    let mut placed = place_all(&mut skyline, marks);
    let header_rise = place_header(&mut skyline, &header);
    let header = header.into_iter().map(|(bar, bounds)| Placed {
        mark: MarkBox {
            class: MarkClass::BarLine,
            bar,
            beat: 0,
            bounds: moved(bounds, header_rise),
        },
        items: Vec::new(),
    });
    placed.extend(header);
    placed.extend(fixed.into_iter().map(|mark| Placed {
        mark,
        items: Vec::new(),
    }));
    finish(&skyline, placed, header_rise)
}

fn place_all(skyline: &mut Skyline, marks: Vec<Mark>) -> Vec<Placed> {
    let mut placed = Vec::with_capacity(marks.len());
    let mut marks = marks.into_iter().peekable();
    while let Some(first) = marks.next() {
        let class = first.class;
        let mut members = vec![first];
        while let Some(next) = marks.next_if(|mark| mark.class == class) {
            members.push(next);
        }
        placed.extend(place_class(skyline, class, members));
    }
    placed
}

/// Place the marks of one class clear of everything below it, on a common line if the class
/// has one. Marks of the class that would still meet step outward from each other, the
/// narrower ones staying nearer.
fn place_class(skyline: &mut Skyline, class: MarkClass, mut members: Vec<Mark>) -> Vec<Placed> {
    let zone = class.zone();
    let line = class.is_aligned().then(|| {
        members
            .iter()
            .map(|mark| free_level(zone, skyline.boxes(zone), mark.left, mark.right, rest(zone)))
            .fold(rest(zone), |level, free| outward(zone, level, free))
    });
    if line.is_none() {
        members.sort_by(|a, b| (a.right - a.left).total_cmp(&(b.right - b.left)));
    }
    let mut taken: Vec<Bounds> = Vec::new();
    let placed: Vec<Placed> = members
        .into_iter()
        .map(|mark| {
            let level = line.unwrap_or_else(|| {
                free_level(zone, skyline.boxes(zone), mark.left, mark.right, rest(zone))
            });
            let edge = free_level(zone, &taken, mark.left, mark.right, level);
            let top = if is_upward(zone) {
                edge - mark.height
            } else {
                edge
            };
            let bounds = Bounds {
                at: Point {
                    x: mark.left,
                    y: top,
                },
                width: mark.right - mark.left,
                height: mark.height,
            };
            taken.push(bounds);
            Placed {
                mark: MarkBox {
                    class,
                    bar: mark.bar,
                    beat: mark.beat,
                    bounds,
                },
                items: (mark.draw)(edge),
            }
        })
        .collect();
    skyline.boxes(zone).extend(taken);
    placed
}

/// Raise the bar number line over everything above the staff, and take its room.
fn place_header(skyline: &mut Skyline, header: &[(usize, Bounds)]) -> f64 {
    let highest = skyline
        .staff
        .iter()
        .map(|bounds| bounds.at.y)
        .fold(f64::INFINITY, f64::min);
    let rise = header
        .iter()
        .map(|(_, bounds)| highest - HEADER_CLEARANCE - (bounds.at.y + bounds.height))
        .fold(0.0, f64::min);
    skyline
        .staff
        .extend(header.iter().map(|&(_, bounds)| moved(bounds, rise)));
    rise
}

fn is_upward(zone: Zone) -> bool {
    matches!(zone, Zone::AboveStaff | Zone::AboveTab)
}

/// Where the nearest mark of a zone starts when nothing is in its way.
fn rest(zone: Zone) -> f64 {
    match zone {
        Zone::AboveStaff => T - 0.5,
        Zone::BelowStaff => STAFF_BOTTOM + 0.5,
        Zone::AboveTab => TOP - 0.5,
        Zone::BelowTab => BOTTOM + 0.75,
    }
}

/// The one of two levels that is farther from the staff.
fn outward(zone: Zone, a: f64, b: f64) -> f64 {
    if is_upward(zone) { a.min(b) } else { a.max(b) }
}

/// The first level at or outward of `from` that clears every box between `left` and `right`.
fn free_level(zone: Zone, boxes: &[Bounds], left: f64, right: f64, from: f64) -> f64 {
    boxes
        .iter()
        .filter(|bounds| overlaps_x(bounds, left, right))
        .map(|bounds| {
            if is_upward(zone) {
                bounds.at.y - CLEARANCE
            } else {
                bounds.at.y + bounds.height + CLEARANCE
            }
        })
        .fold(from, |level, free| outward(zone, level, free))
}

fn overlaps_x(bounds: &Bounds, left: f64, right: f64) -> bool {
    bounds.at.x < right + CLEARANCE / 2.0 && left < bounds.at.x + bounds.width + CLEARANCE / 2.0
}

fn moved(bounds: Bounds, dy: f64) -> Bounds {
    Bounds {
        at: Point {
            x: bounds.at.x,
            y: bounds.at.y + dy,
        },
        ..bounds
    }
}

/// Size the frame around what was placed and move the marks with their staves.
fn finish(skyline: &Skyline, placed: Vec<Placed>, header_rise: f64) -> Stacked {
    let frame = frame_around(&skyline.staff, &skyline.tab);
    let mut items = Vec::new();
    let mut boxes = Vec::with_capacity(placed.len());
    for Placed {
        mut mark,
        items: drawn,
    } in placed
    {
        let shift = match mark.class.zone() {
            Zone::AboveStaff | Zone::BelowStaff => frame.staff_shift(),
            Zone::AboveTab | Zone::BelowTab => frame.tab_shift(),
        };
        mark.bounds = moved(mark.bounds, shift);
        boxes.push(mark);
        items.extend(drawn.into_iter().map(|mut item| {
            item.shift(0.0, shift);
            item
        }));
    }
    Stacked {
        frame,
        header_rise,
        items,
        boxes,
    }
}

/// The frame that keeps all ink in its row and the two staves clear of each other.
fn frame_around(staff: &[Bounds], tab: &[Bounds]) -> SystemFrame {
    let highest = staff
        .iter()
        .map(|bounds| bounds.at.y)
        .fold(ROW_TOP, f64::min);
    let staff_top = T + (ROW_TOP - highest);
    let tab_top = staff_top + (STAFF_BOTTOM - T) + staff_gap(staff, tab);
    let lowest = tab
        .iter()
        .map(|bounds| bounds.at.y + bounds.height)
        .fold(0.0, f64::max);
    let body = (tab_top - TOP) + BODY.max(lowest + BOTTOM_PAD);
    SystemFrame {
        staff_top,
        tab_top,
        body,
    }
}

/// Room between the bottom staff line and the top string.
fn staff_gap(staff: &[Bounds], tab: &[Bounds]) -> f64 {
    let under: Vec<(&Bounds, f64)> = staff
        .iter()
        .map(|bounds| (bounds, bounds.at.y + bounds.height - STAFF_BOTTOM))
        .filter(|&(_, depth)| depth > 0.0)
        .collect();
    let over: Vec<(&Bounds, f64)> = tab
        .iter()
        .map(|bounds| (bounds, TOP - bounds.at.y))
        .filter(|&(_, height)| height > 0.0)
        .collect();
    let mut gap = TOP - STAFF_BOTTOM;
    for &(_, height) in &over {
        gap = gap.max(height + STAFF_TAB_CLEARANCE);
    }
    for &(hanging, depth) in &under {
        gap = gap.max(depth + OVER_NUMBERS);
        for &(standing, height) in &over {
            if overlaps_x(hanging, standing.at.x, standing.at.x + standing.width) {
                gap = gap.max(depth + height + STAFF_TAB_CLEARANCE);
            }
        }
    }
    gap
}

#[cfg(test)]
mod tests;
