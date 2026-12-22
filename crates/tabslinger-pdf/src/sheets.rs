//! Which system goes on which page, and where. A system is never cut in two.

use tabslinger_core::Song;
use tabslinger_engrave::{Engraver, LayoutOptions, ScoreLayout};

/// One staff space on paper, in points: a staff of 6.2 mm.
pub(crate) const SPACE: f32 = 4.4;
/// Room around the staves, in points.
pub(crate) const MARGIN: f32 = 34.0;
/// The header brings room of its own above the title.
const HEADER_TOP: f32 = 22.0;
/// Room at the bottom of a page, which the page number stands in.
const FOOTER: f32 = 42.0;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Paper {
    #[default]
    A4,
    Letter,
}

impl Paper {
    pub const ALL: [Self; 2] = [Self::A4, Self::Letter];

    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::Letter => "Letter",
        }
    }

    /// Width and height of an upright sheet, in points.
    pub fn points(self) -> (f32, f32) {
        match self {
            Self::A4 => (595.28, 841.89),
            Self::Letter => (612.0, 792.0),
        }
    }
}

/// A system on its page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Row {
    pub system: usize,
    /// Its top left corner, in points.
    pub at: (f32, f32),
    /// Points per staff space; less than usual for a system that is too big for the page.
    pub space: f32,
}

pub(crate) struct Sheets {
    pub layout: ScoreLayout,
    pub header_at: (f32, f32),
    /// At least one page, also for a song without bars.
    pub pages: Vec<Vec<Row>>,
}

impl Sheets {
    pub fn lay_out(song: &Song, track: usize, paper: Paper) -> Self {
        let (width, height) = paper.points();
        let content = width - 2.0 * MARGIN;
        let usual = LayoutOptions::default();
        let options = LayoutOptions {
            page_width: f64::from(content / SPACE) + 2.0 * usual.margin,
            ..usual
        };
        let layout = Engraver::default().engrave(song, track, options, Vec::new());

        let left = |space: f32| MARGIN - options.margin as f32 * space;
        let mut y = HEADER_TOP + options.header_height as f32 * SPACE;
        let bottom = height - FOOTER;
        let mut pages = vec![Vec::new()];
        for (index, system) in layout.systems.iter().enumerate() {
            let gap = if index + 1 < layout.systems.len() {
                options.system_gap
            } else {
                0.0
            };
            let tall = (system.height - gap) as f32;
            let space = SPACE
                .min(content / system.width as f32)
                .min((bottom - MARGIN) / tall);
            let full = pages.last().is_some_and(|rows: &Vec<Row>| !rows.is_empty());
            // A first system that leaves no room under the header starts the next page.
            if y + tall * space > bottom && (full || index == 0) {
                pages.push(Vec::new());
                y = MARGIN;
            }
            let row = Row {
                system: index,
                at: (left(space), y),
                space,
            };
            pages.last_mut().expect("a page").push(row);
            y += system.height as f32 * space;
        }
        Self {
            layout,
            header_at: (left(SPACE), HEADER_TOP),
            pages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{long_sample_song, sample_song};

    #[test]
    fn every_system_is_whole_on_one_page_in_the_songs_order() {
        for paper in Paper::ALL {
            let sheets = Sheets::lay_out(&long_sample_song(120), 0, paper);
            let (width, height) = paper.points();
            assert!(sheets.pages.len() > 2);
            let rows: Vec<Row> = sheets.pages.concat();
            let order: Vec<usize> = rows.iter().map(|row| row.system).collect();
            assert_eq!(order, (0..sheets.layout.systems.len()).collect::<Vec<_>>());
            for rows in &sheets.pages {
                let mut above = MARGIN;
                for row in rows {
                    let system = &sheets.layout.systems[row.system];
                    let gap = sheets.layout.options.system_gap;
                    let end = row.at.1 + (system.height - gap) as f32 * row.space;
                    assert!(row.at.1 >= above - 0.01, "{row:?}");
                    assert!(end <= height - FOOTER + 0.01, "{row:?}");
                    let right = MARGIN + system.width as f32 * row.space;
                    assert!(right <= width - MARGIN + 0.01, "{row:?}");
                    above = end;
                }
            }
        }
    }

    #[test]
    fn a_short_song_and_one_without_bars_take_one_page() {
        let mut song = sample_song();
        assert_eq!(Sheets::lay_out(&song, 0, Paper::A4).pages.len(), 1);
        song.bars.clear();
        song.tracks.iter_mut().for_each(|track| track.bars.clear());
        assert_eq!(Sheets::lay_out(&song, 0, Paper::A4).pages, [vec![]]);
    }
}
