//! Prints the drawing list of a song in the text form `blood/score-probe` reads: the sample
//! song, or the song of all techniques with `techniques`.

use tabslinger_core::{sample_song, technique_song};
use tabslinger_engrave::{LayoutOptions, dump_layout, layout_score};

fn main() {
    let song = match std::env::args().nth(1).as_deref() {
        Some("techniques") => technique_song(),
        _ => sample_song(),
    };
    let layout = layout_score(&song, LayoutOptions::default());
    print!("{}", dump_layout(&layout));
}
