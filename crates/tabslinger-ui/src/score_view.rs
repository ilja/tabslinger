//! The score page view: one paper sheet in a virtualized vertical scroll.

use rune::{Color, Cx, El, GrowthSpec, Shadow, col};
use rune_kit::Kit;
use tabslinger_core::{Address, Song};
use tabslinger_engrave::{Engraver, LayoutOptions, ScoreLayout};

use crate::score_pointer::{ScoreGesture, pointer_row};
use crate::system_row::{CURSOR_KEY, system_row};
use crate::title_block::title_block;

/// Room kept beside the paper for the scrollbar, in logical points.
const SCROLL_GUTTER: f32 = 44.0;
/// Largest logical points per staff space.
const MAX_POINTS_PER_SPACE: f32 = 8.0;
/// Estimated system row height in staff spaces before a row mounts.
const ESTIMATED_ROW_SP: f32 = 26.75;
const MIN_VIEWPORT_WIDTH: f32 = 1.0;
const PAGE_RADIUS: f32 = 3.0;
const PAGE_SHADOW_DROP: f32 = 3.0;
const PAGE_SHADOW_BLUR: f32 = 12.0;
const PAGE_SHADOW_ALPHA: f32 = 0.45;

/// One document ready for lazy row construction.
pub struct ScoreView {
    pub(crate) song: Song,
    pub layout: ScoreLayout,
    engraver: Engraver,
    /// Paper width in staff spaces: the page width, or more when a system is wider.
    pub(crate) paper_width: f64,
    pub(crate) cursor: Option<Address>,
    /// The selected beats, in reading order.
    pub(crate) selection: Vec<Address>,
    /// Bars (zero-based, of the shown track) to highlight.
    pub flash: Vec<usize>,
    /// The bar (zero-based) and the whole notes into it that sound now.
    pub playhead: Option<(usize, f64)>,
}

impl ScoreView {
    /// Engrave the first track once when installing a song.
    pub fn new(song: Song) -> Self {
        let options = LayoutOptions::default();
        let mut engraver = Engraver::default();
        let layout = engraver.engrave(&song, 0, options, Vec::new());
        let paper_width = paper_width(&layout, options);
        Self {
            song,
            layout,
            engraver,
            paper_width,
            cursor: None,
            selection: Vec::new(),
            flash: Vec::new(),
            playhead: None,
        }
    }

    /// Show track `track` of `song`, engraving only what differs from what is shown.
    pub fn engrave(&mut self, song: Song, track: usize) {
        let options = self.layout.options;
        let previous = std::mem::take(&mut self.layout.systems);
        self.layout = self.engraver.engrave(&song, track, options, previous);
        self.paper_width = paper_width(&self.layout, options);
        self.song = song;
    }

    /// The track the page shows.
    pub fn track(&self) -> usize {
        self.layout.track
    }

    /// The voice the cursor works in, which shows in full ink while the others are dimmed.
    pub(crate) fn active_voice(&self) -> usize {
        self.cursor.map_or(0, |cursor| cursor.voice)
    }

    /// Place or clear the editing cursor.
    pub fn set_cursor(&mut self, cursor: Option<Address>) {
        self.cursor = cursor;
    }

    /// The selected beats in reading order; empty clears.
    pub fn set_selection(&mut self, beats: Vec<Address>) {
        self.selection = beats;
    }

    /// Bars (zero-based, of the shown track) to highlight; empty clears.
    pub fn set_flash(&mut self, bars: Vec<usize>) {
        self.flash = bars;
    }

    /// The top and height of the cursor's column, in staff spaces from the first system's
    /// top.
    pub fn cursor_span(&self) -> Option<(f64, f64)> {
        let geometry = self.layout.locate_cursor(self.cursor?)?;
        let first = self.layout.systems.first()?.y;
        let system = self.layout.systems.get(geometry.system)?.y;
        Some((
            system - first + geometry.column.at.y,
            geometry.column.height,
        ))
    }

    /// What to scroll into view for the cursor: the cursor's column in its system row, or the
    /// row when the cursor has no column.
    pub fn cursor_reveal_key(&self) -> Option<String> {
        let cursor = self.cursor?;
        let geometry = self.layout.locate_cursor(cursor);
        let system_index = match &geometry {
            Some(geometry) => geometry.system,
            None => self.layout.system_of_bar(cursor.bar)?,
        };
        let row = format!(
            "system-{}",
            self.layout.systems.get(system_index)?.bars.start
        );
        Some(match geometry {
            Some(_) => format!("{row}/{CURSOR_KEY}"),
            None => row,
        })
    }
}

/// Paper width including margins, widened to fit the widest system.
fn paper_width(layout: &ScoreLayout, options: LayoutOptions) -> f64 {
    layout
        .systems
        .iter()
        .map(|row| row.width + 2.0 * options.margin)
        .fold(options.page_width, f64::max)
}

/// Logical points per staff space that fit the paper into a viewport.
fn points_per_space(viewport_width: f32, paper_width: f64) -> f32 {
    let available = (viewport_width - SCROLL_GUTTER).max(MIN_VIEWPORT_WIDTH);
    (available / paper_width as f32).min(MAX_POINTS_PER_SPACE)
}

/// How the score shows in its viewport.
#[derive(Debug, Clone)]
pub struct ScoreFrame {
    /// The colours of the page, from `NamedTheme::paper`.
    pub paper: Kit,
    /// The colour around the paper.
    pub desk: Color,
    /// The viewport's width in logical points.
    pub width: f32,
    /// 1.0 fits the page to the viewport, up to full size.
    pub zoom: f32,
}

/// A bounded viewport: the paper page on the frame's `desk` colour. `read` projects the host's
/// state into the score; `on_gesture` takes the clicks and drags on it.
pub fn score_view<S: 'static>(
    state: &S,
    cx: &mut Cx<S>,
    frame: ScoreFrame,
    read: fn(&S) -> &ScoreView,
    on_gesture: fn(&mut S, ScoreGesture),
) -> El {
    let doc = read(state);
    let kit = frame.paper;
    let p = points_per_space(frame.width, doc.paper_width) * frame.zoom;
    let scale = cx.env().scale;
    let paper = kit.c.white;
    // Sizes from the last layout; a view runs again when they change.
    let viewport_height = cx.layout_size("score-scroll").map_or(0.0, |[_, h]| h);
    let content_height = cx.layout_size("score-content").map_or(0.0, |[_, h]| h);
    let least_page_height = (viewport_height - crate::SPACE_12).max(0.0);
    // A short song's paper runs off the bottom; a longer one keeps desk below it.
    let bottom_inset = if content_height > least_page_height {
        crate::SPACE_12
    } else {
        0.0
    };
    let header = title_block(doc, &kit, p, scale)
        .on_double_press(move |s: &mut S| on_gesture(s, ScoreGesture::TitleDoubleClick));
    let rows = col()
        .key("score-systems")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows::<S>(
            doc.layout.systems.len(),
            ESTIMATED_ROW_SP * p,
            move |s, i| format!("system-{}", read(s).layout.systems[i].bars.start).into(),
            move |s, i| {
                let first_bar = read(s).layout.systems[i].bars.start;
                let row = system_row(read(s), i, &kit, p, scale);
                pointer_row(row, first_bar, p, read, on_gesture)
            },
        )
        .virtual_row_heights(move |s: &S, i| read(s).layout.systems[i].height as f32 * p)
        .virtual_overscan(0.0, 0.0);
    let page = col()
        .key("score-page")
        .w(doc.paper_width as f32 * p)
        .shrink_by(0.0)
        .fill(paper)
        .radius(PAGE_RADIUS)
        .box_shadow(page_shadow())
        .min_h(least_page_height)
        .child(
            col()
                .key("score-content")
                .w_full()
                .shrink_by(0.0)
                .pb(doc.layout.options.bottom_margin as f32 * p)
                .child(header)
                .child(rows),
        );
    col()
        .key("score-scroll")
        .w_full()
        .h_full()
        .min_h(0.0)
        .scroll_xy()
        .fill(frame.desk)
        // The wrapper is at least as wide as the viewport, so a narrower page is centred.
        .child(
            col()
                .key("score-desk")
                .w_full()
                .shrink_by(0.0)
                .items_center()
                .pt(crate::SPACE_12)
                .pb(bottom_inset)
                .child(page),
        )
}

fn page_shadow() -> Shadow {
    Shadow {
        y: PAGE_SHADOW_DROP,
        blur: PAGE_SHADOW_BLUR,
        color: Color::BLACK.alpha(PAGE_SHADOW_ALPHA),
        ..Shadow::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_engrave::{SystemFrame, SystemLayout};

    fn row(width: f64) -> SystemLayout {
        SystemLayout {
            bars: 0..4,
            y: 0.0,
            height: 17.0,
            width,
            overfull: false,
            frame: SystemFrame {
                staff_top: 5.75,
                tab_top: 17.25,
                body: 25.75,
            },
            items: Vec::new(),
            columns: Vec::new(),
            marks: Vec::new(),
        }
    }

    #[test]
    fn paper_keeps_default_width_when_rows_fit() {
        let options = LayoutOptions::default();
        let layout = ScoreLayout {
            options,
            track: 0,
            height: 0.0,
            systems: vec![row(134.5)],
        };
        assert_eq!(paper_width(&layout, options), 142.5);
    }

    #[test]
    fn paper_grows_to_fit_the_widest_overfull_row() {
        let options = LayoutOptions::default();
        let layout = ScoreLayout {
            options,
            track: 0,
            height: 0.0,
            systems: vec![row(134.5), row(150.0)],
        };
        assert_eq!(paper_width(&layout, options), 158.0);
    }

    #[test]
    fn scale_caps_at_full_size_and_never_collapses() {
        assert_eq!(points_per_space(1440.0, 142.5), 8.0);
        let narrow = points_per_space(960.0, 142.5);
        assert!((narrow - (916.0 / 142.5)).abs() < 1e-5, "{narrow}");
        let tiny = points_per_space(0.0, 142.5);
        assert!(tiny > 0.0 && tiny < 0.01, "{tiny}");
    }

    #[test]
    fn cursor_reveal_key_falls_back_to_the_cursor_bar_system() {
        let options = LayoutOptions::default();
        let mut second = row(134.5);
        second.bars = 4..8;
        let mut view = ScoreView::new(tabslinger_core::sample_song());
        view.layout = ScoreLayout {
            options,
            track: 0,
            height: 0.0,
            systems: vec![row(134.5), second],
        };
        view.set_cursor(Some(Address {
            track: 0,
            bar: 5,
            voice: 0,
            beat: 99,
            string: Some(1),
        }));
        assert_eq!(view.cursor_reveal_key(), Some("system-4".into()));
    }
}
