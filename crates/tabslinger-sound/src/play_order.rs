//! The order in which the bars are played: repeats and endings, as Guitar Pro reads them.

use tabslinger_core::{MAX_BARS, MasterBar, Song};

/// Most bars one run of a song plays, however its repeat signs look.
pub const MAX_PLAYED_BARS: usize = 4 * MAX_BARS as usize;

/// One bar as it is played.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayedBar {
    /// Index of the bar in the song, from 0.
    pub bar: usize,
    /// Which time through its repeated passage this is, from 1.
    pub pass: u32,
}

/// The repeated passage the player is in.
struct Passage {
    /// Where its repeat signs go back to.
    start: usize,
    pass: u32,
    /// A repeat sign of an ending lies behind: the next bar outside an ending leaves the passage.
    closed: bool,
}

impl Passage {
    fn at(start: usize) -> Self {
        Self {
            start,
            pass: 1,
            closed: false,
        }
    }
}

/// Every bar of the song in playing order.
///
/// A repeat sign at the end goes back to the last repeat start, or to the bar after the last
/// finished passage, or to the start of the song. A bar with ending numbers plays only on those
/// passes; its repeat sign brings the passage round again while a later ending waits.
pub fn play_order(song: &Song) -> Vec<PlayedBar> {
    let bars = &song.bars;
    let mut order = Vec::with_capacity(bars.len());
    let mut passage = Passage::at(0);
    let mut index = 0;
    while index < bars.len() && order.len() < MAX_PLAYED_BARS {
        let bar = &bars[index];
        let new_start = bar.repeat_start && index != passage.start;
        if new_start || (passage.closed && bar.ending.is_empty()) {
            passage = Passage::at(index);
        }
        let plays = bar.ending.is_empty()
            || bar
                .ending
                .numbers()
                .any(|number| u32::from(number) == passage.pass);
        if !plays {
            passage.closed |= bar.repeat_end.is_some();
            index += 1;
            continue;
        }
        order.push(PlayedBar {
            bar: index,
            pass: passage.pass,
        });
        let Some(count) = bar.repeat_end else {
            index += 1;
            continue;
        };
        let in_ending = !bar.ending.is_empty();
        let again = passage.pass < u32::from(count.get())
            || (in_ending && ending_waits(&bars[index + 1..], passage.pass));
        if again {
            passage.pass += 1;
            passage.closed = false;
            index = passage.start;
        } else {
            index += 1;
            if in_ending {
                passage.closed = true;
            } else {
                passage = Passage::at(index);
            }
        }
    }
    order
}

/// True when the endings right after a repeat sign hold a pass after `pass`.
fn ending_waits(after: &[MasterBar], pass: u32) -> bool {
    after
        .iter()
        .take_while(|bar| !bar.ending.is_empty() && !bar.repeat_start)
        .any(|bar| bar.ending.numbers().any(|number| u32::from(number) > pass))
}
