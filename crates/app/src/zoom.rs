//! How large the score page shows, in fixed steps.

/// The steps, in percent.
const STEPS: [u16; 10] = [50, 67, 75, 90, 100, 110, 125, 150, 175, 200];

/// One of the zoom steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zoom(u16);

impl Default for Zoom {
    fn default() -> Self {
        Self(100)
    }
}

impl Zoom {
    /// The step nearest to `percent`.
    pub fn nearest(percent: u16) -> Self {
        let step = STEPS
            .into_iter()
            .min_by_key(|step| step.abs_diff(percent))
            .expect("there are zoom steps");
        Self(step)
    }

    pub fn percent(self) -> u16 {
        self.0
    }

    pub fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    pub fn stepped_in(self) -> Self {
        STEPS
            .into_iter()
            .find(|&step| step > self.0)
            .map_or(self, Self)
    }

    pub fn stepped_out(self) -> Self {
        STEPS
            .into_iter()
            .rev()
            .find(|&step| step < self.0)
            .map_or(self, Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_stop_at_half_and_double_size() {
        let mut zoom = Zoom::default();
        for _ in 0..STEPS.len() {
            zoom = zoom.stepped_in();
        }
        assert_eq!(zoom.percent(), 200);
        for _ in 0..STEPS.len() {
            zoom = zoom.stepped_out();
        }
        assert_eq!(zoom.percent(), 50);
    }

    #[test]
    fn a_stored_value_snaps_to_the_nearest_step() {
        assert_eq!(Zoom::nearest(0).percent(), 50);
        assert_eq!(Zoom::nearest(130).percent(), 125);
        assert_eq!(Zoom::nearest(u16::MAX).percent(), 200);
    }
}
