//! The order in which the bars are played: repeats and endings, as Guitar Pro reads them, and
//! the signs and jumps.

use tabslinger_core::{EndSign, MAX_BARS, MasterBar, Song, Until, coda_for, segno_for};

/// Most bars one run of a song plays, however its repeat signs look.
pub const MAX_PLAYED_BARS: usize = 4 * MAX_BARS as usize;

/// One bar as it is played.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayedBar {
    /// Index of the bar in the song, from 0.
    pub bar: usize,
    /// Which time through its repeated passage this is, from 1.
    pub pass: u32,
    /// Played after the D.C. or D.S.
    pub after_jump: bool,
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
///
/// A D.C. or D.S. is taken once, when the player leaves its bar forward. After it no repeat is
/// taken and only the last ending of a passage plays; "al Fine" stops after the Fine bar and
/// "al Coda" goes from To Coda to the Coda behind it.
///
/// The order ends: before the jump a passage starts ever later and is played at most 16 times,
/// the largest play count, and after it the player only goes forward. A song of `n` bars so
/// plays at most `17 * n`.
pub fn play_order(song: &Song) -> Vec<PlayedBar> {
    let bars = &song.bars;
    let mut order = Vec::with_capacity(bars.len());
    let mut passage = Passage::at(0);
    let mut jumped = None;
    let mut index = 0;
    while index < bars.len() && order.len() < MAX_PLAYED_BARS {
        let bar = &bars[index];
        let new_start = bar.repeat_start && index != passage.start;
        if new_start || (passage.closed && bar.ending.is_empty()) {
            passage = Passage::at(index);
        }
        let plays = if bar.ending.is_empty() {
            true
        } else if jumped.is_some() {
            !bar.ending
                .numbers()
                .max()
                .is_some_and(|last| ending_waits(&bars[index + 1..], u32::from(last)))
        } else {
            bar.ending
                .numbers()
                .any(|number| u32::from(number) == passage.pass)
        };
        if !plays {
            passage.closed |= bar.repeat_end.is_some();
            index += 1;
            continue;
        }
        order.push(PlayedBar {
            bar: index,
            pass: passage.pass,
            after_jump: jumped.is_some(),
        });
        if let Some(until) = jumped {
            match bar.end_sign {
                Some(EndSign::Fine) if until == Until::Fine => break,
                Some(EndSign::ToCoda) if until == Until::Coda => {
                    index = coda_for(bars, index).unwrap_or(index + 1);
                }
                _ => index += 1,
            }
            continue;
        }
        if let Some(count) = bar.repeat_end {
            let in_ending = !bar.ending.is_empty();
            let again = passage.pass < u32::from(count.get())
                || (in_ending && ending_waits(&bars[index + 1..], passage.pass));
            if again {
                passage.pass += 1;
                passage.closed = false;
                index = passage.start;
                continue;
            }
            if in_ending {
                passage.closed = true;
            } else {
                passage = Passage::at(index + 1);
            }
        }
        match jump_from(bars, index) {
            Some((target, until)) => {
                jumped = Some(until);
                passage = Passage::at(target);
                index = target;
            }
            None => index += 1,
        }
    }
    order
}

/// Where the D.C. or D.S. at the end of bar `index` goes and up to where it plays; None
/// without a jump or without its Segno.
fn jump_from(bars: &[MasterBar], index: usize) -> Option<(usize, Until)> {
    let sign = bars[index].end_sign?;
    let until = sign.jump_until()?;
    let target = if sign.goes_to_segno() {
        segno_for(bars, index)?
    } else {
        0
    };
    Some((target, until))
}

/// True when the endings right after a repeat sign hold a pass after `pass`.
fn ending_waits(after: &[MasterBar], pass: u32) -> bool {
    after
        .iter()
        .take_while(|bar| !bar.ending.is_empty() && !bar.repeat_start)
        .any(|bar| bar.ending.numbers().any(|number| u32::from(number) > pass))
}
