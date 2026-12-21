use tabslinger_core::sample_song;
use tabslinger_engrave::{LayoutOptions, dump_layout, layout_score};

#[test]
fn sample_matches_snapshot() {
    let layout = layout_score(&sample_song(), LayoutOptions::default());
    insta::assert_snapshot!("sample", dump_layout(&layout));
}
