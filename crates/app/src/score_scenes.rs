//! Named score states for `--scene`.

use tabslinger_core::{long_sample_song, sample_song};
use tabslinger_ui::ScoreView;

use crate::AppState;

/// A named scene: a changed score installed on the app state.
pub type Scene = (&'static str, fn(&mut AppState));

/// The sample and a 300-bar score for scrolling and the frame probe.
pub const SCENES: &[Scene] = &[
    ("sample", |s| s.score = ScoreView::new(sample_song())),
    ("long", |s| {
        s.score = ScoreView::new(long_sample_song(300));
    }),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_name_sample_and_long() {
        let names: Vec<&str> = SCENES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["sample", "long"]);
    }
}
