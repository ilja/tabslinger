//! Where the two staves of one system sit in its row.

#[cfg(test)]
use crate::metrics::BODY;
use crate::metrics::{BOTTOM, STAFF_BOTTOM, T, TOP};

/// The staves of one system, in staff spaces from the top of its row. Marks above, between
/// and below the staves push them apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemFrame {
    /// Top line of the notation staff.
    pub staff_top: f64,
    /// Top string line of the tab.
    pub tab_top: f64,
    /// Height of the row without the gap below it.
    pub body: f64,
}

impl SystemFrame {
    /// A system whose marks need no extra room.
    #[cfg(test)]
    pub(crate) const PLAIN: Self = Self {
        staff_top: T,
        tab_top: TOP,
        body: BODY,
    };

    /// Bottom line of the notation staff.
    pub fn staff_bottom(&self) -> f64 {
        self.staff_top + (STAFF_BOTTOM - T)
    }

    /// Bottom string line of the tab.
    pub fn tab_bottom(&self) -> f64 {
        self.tab_top + (BOTTOM - TOP)
    }

    /// How far the notation staff sits below its plain place.
    pub(crate) fn staff_shift(&self) -> f64 {
        self.staff_top - T
    }

    /// How far the tab sits below its plain place.
    pub(crate) fn tab_shift(&self) -> f64 {
        self.tab_top - TOP
    }
}
