//! The events of the sample song, as text.

mod common;

use common::{describe, play};
use tabslinger_core::sample_song;

#[test]
fn the_sample_song_events() {
    insta::assert_snapshot!(describe(&play(&sample_song())));
}
