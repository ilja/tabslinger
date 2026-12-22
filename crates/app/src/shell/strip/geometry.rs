//! Where the bars of the strip and of the score are. Positions only; nothing is drawn here.

use std::ops::Range;

use tabslinger_core::{OverviewBar, OverviewTick};

/// Narrower bars get no barlines of their own.
const MIN_BARLINE_WIDTH: f32 = 6.0;
/// A bar shows one tick for each of these points of its width.
const POINTS_PER_TICK: f32 = 2.0;
/// How far from an edge of the window, or from a mark, the pointer still takes hold of it.
const EDGE_REACH: f32 = 8.0;
const MARK_REACH: f32 = 6.0;
/// What a mark on an edge leaves of that edge starts this far outside it.
const EDGE_WIDTH: f32 = 2.0;
/// The part of a system that has to show for its bars to count as visible.
const VISIBLE_PART: f32 = 0.25;

/// The bars of the strip: all the same width, together as wide as the strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StripBars {
    pub count: usize,
    pub bar_width: f32,
}

impl StripBars {
    pub fn new(count: usize, width: f32) -> Self {
        let count = count.max(1);
        Self {
            count,
            bar_width: width / count as f32,
        }
    }

    pub fn x(self, bar: usize) -> f32 {
        bar as f32 * self.bar_width
    }

    /// The bar under `x`; the first or last bar beyond the ends.
    pub fn bar_at(self, x: f32) -> usize {
        let bar = (x / self.bar_width).max(0.0) as usize;
        bar.min(self.count - 1)
    }

    pub fn has_barlines(self) -> bool {
        self.bar_width >= MIN_BARLINE_WIDTH
    }

    /// The ticks of one bar that its width has room for, spread evenly over the bar. A tick
    /// that stands for dropped ones is as long as they were together.
    pub fn thinned(self, ticks: &[OverviewTick]) -> impl Iterator<Item = OverviewTick> {
        let room = ((self.bar_width / POINTS_PER_TICK) as usize).max(1);
        let shown = ticks.len().min(room);
        let each = if shown < ticks.len() {
            1.0 / shown as f32
        } else {
            0.0
        };
        (0..shown).map(move |index| {
            let tick = ticks[index * ticks.len() / shown];
            OverviewTick {
                width: tick.width.max(each),
                ..tick
            }
        })
    }
}

/// A part of the window to drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    Start,
    End,
    Body,
}

/// What the pointer can take hold of on the strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    Playhead,
    Cursor,
    Window(Grip),
}

impl StripBars {
    /// Where each thing on the strip is taken hold of; where two overlap, the first one is.
    /// A mark comes before the window, but beside a mark on the window's edge there is still
    /// some edge left, on the outside.
    pub fn holds(
        self,
        window: &Range<usize>,
        playhead: Option<f32>,
        cursor: f32,
    ) -> Vec<(Hold, Range<f32>)> {
        let mark = |x: f32| x - MARK_REACH..x + MARK_REACH;
        let marks = playhead
            .map(|x| (Hold::Playhead, mark(x)))
            .into_iter()
            .chain([(Hold::Cursor, mark(cursor))]);
        if window.is_empty() {
            return marks.collect();
        }
        let (start, end) = (self.x(window.start), self.x(window.end));
        // A narrow window keeps a third of its width to move it by.
        let inside = EDGE_REACH.min((end - start) / 3.0);
        let outer = [
            (Grip::Start, start - EDGE_REACH..start - EDGE_WIDTH),
            (Grip::End, end + EDGE_WIDTH..end + EDGE_REACH),
        ];
        let inner = [
            (Grip::Start, start - EDGE_WIDTH..start + inside),
            (Grip::End, end - inside..end + EDGE_WIDTH),
            (Grip::Body, start..end),
        ];
        let window = |(grip, zone)| (Hold::Window(grip), zone);
        outer
            .map(window)
            .into_iter()
            .chain(marks)
            .chain(inner.map(window))
            .collect()
    }

    /// The bar that starts nearest to `x`.
    pub fn nearest_start(self, x: f32) -> usize {
        self.bar_at(x + self.bar_width / 2.0)
    }

    /// The `window` after a drag of its `grip` over `dx`. It stays in the song, and moving it
    /// keeps its size.
    pub fn dragged(self, window: &Range<usize>, grip: Grip, dx: f32) -> Range<usize> {
        let by = (dx / self.bar_width).round() as isize;
        let moved = |bar: usize, least: usize, most: usize| {
            bar.saturating_add_signed(by).clamp(least, most)
        };
        match grip {
            Grip::Start => moved(window.start, 0, window.end - 1)..window.end,
            Grip::End => window.start..moved(window.end, window.start + 1, self.count),
            Grip::Body => {
                let start = moved(window.start, 0, self.count - window.len());
                start..start + window.len()
            }
        }
    }
}

/// The bars of one section: from its first bar to the next section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionSpan<'a> {
    pub bars: Range<usize>,
    pub letter: &'a str,
    pub name: &'a str,
}

pub fn section_spans(overview: &[OverviewBar]) -> Vec<SectionSpan<'_>> {
    let mut spans: Vec<SectionSpan> = Vec::new();
    for (bar, data) in overview.iter().enumerate() {
        if let Some(section) = &data.section {
            spans.push(SectionSpan {
                bars: bar..bar,
                letter: &section.letter,
                name: &section.name,
            });
        }
        if let Some(span) = spans.last_mut() {
            span.bars.end = bar + 1;
        }
    }
    spans
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

/// Where the score's systems are in its scroll viewport, in logical points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScorePlace {
    /// The first system's top, below the content's top.
    pub rows_top: f32,
    pub points_per_space: f32,
    pub viewport_height: f32,
}

impl ScorePlace {
    /// The bars of the systems that show at scroll offset `scroll`. `systems` gives each
    /// system's bars and its height in staff spaces.
    pub fn visible_bars(
        self,
        systems: impl Iterator<Item = (Range<usize>, f32)>,
        scroll: f32,
    ) -> Range<usize> {
        let (first, last) = (scroll, scroll + self.viewport_height);
        let mut top = self.rows_top;
        let mut visible: Option<Range<usize>> = None;
        for (bars, height) in systems {
            let height = height * self.points_per_space;
            let shown = (top + height).min(last) - top.max(first);
            if shown >= height * VISIBLE_PART {
                visible.get_or_insert(bars.clone()).end = bars.end;
            }
            top += height;
        }
        visible.unwrap_or(0..0)
    }

    /// The viewport edge that a part of the score is beyond at scroll offset `scroll`; None
    /// while some of it shows. `top` and `height` are in staff spaces from the first system.
    pub fn edge_beyond(self, top: f32, height: f32, scroll: f32) -> Option<Edge> {
        let shown = self.rows_top + top * self.points_per_space - scroll;
        if shown + height * self.points_per_space <= 0.0 {
            Some(Edge::Top)
        } else if shown >= self.viewport_height {
            Some(Edge::Bottom)
        } else {
            None
        }
    }

    /// The scroll offset that puts the system of `bar` `margin` below the viewport's top; the
    /// first system keeps the title above it.
    pub fn offset_of_bar(
        self,
        systems: impl Iterator<Item = (Range<usize>, f32)>,
        bar: usize,
        margin: f32,
    ) -> f32 {
        let mut top = self.rows_top;
        for (index, (bars, height)) in systems.enumerate() {
            if bars.contains(&bar) {
                return if index == 0 { 0.0 } else { top - margin };
            }
            top += height * self.points_per_space;
        }
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{OverviewSection, overview, sample_song};

    #[test]
    fn bars_share_the_width_and_long_songs_get_narrow_ones() {
        let short = StripBars::new(4, 1200.0);
        assert_eq!(short.bar_width, 300.0);
        let long = StripBars::new(300, 1200.0);
        assert_eq!(long.bar_width, 4.0);
        assert_eq!(long.bar_at(399.0), 99);
        assert_eq!((long.bar_at(-5.0), long.bar_at(5000.0)), (0, 299));
        assert!(!long.has_barlines() && short.has_barlines());
    }

    #[test]
    fn narrow_bars_keep_fewer_ticks_from_all_over_the_bar() {
        let ticks = &overview(&sample_song(), 0)[0].ticks;
        assert_eq!(ticks.len(), 8);
        assert_eq!(StripBars::new(4, 1200.0).thinned(ticks).count(), 8);
        let narrow: Vec<(f32, f32)> = StripBars::new(150, 1200.0)
            .thinned(ticks)
            .map(|tick| (tick.x, tick.width))
            .collect();
        assert_eq!(
            narrow,
            [(0.0, 0.25), (0.25, 0.25), (0.5, 0.25), (0.75, 0.25)]
        );
    }

    #[test]
    fn the_pointer_takes_a_mark_before_the_window_and_an_edge_before_the_middle() {
        let bars = StripBars::new(100, 1000.0);
        let hold = |x: f32, cursor| {
            let holds = bars.holds(&(20..30), Some(500.0), cursor);
            holds
                .into_iter()
                .find(|(_, zone)| zone.contains(&x))
                .map(|(hold, _)| hold)
        };
        let window = |grip| Some(Hold::Window(grip));
        assert_eq!((hold(190.0, 0.0), hold(310.0, 0.0)), (None, None));
        assert_eq!(
            (hold(194.0, 0.0), hold(206.0, 0.0)),
            (window(Grip::Start), window(Grip::Start))
        );
        assert_eq!(
            (hold(294.0, 0.0), hold(306.0, 0.0)),
            (window(Grip::End), window(Grip::End))
        );
        assert_eq!(hold(250.0, 0.0), window(Grip::Body));
        assert_eq!(
            (hold(250.0, 252.0), hold(500.0, 0.0)),
            (Some(Hold::Cursor), Some(Hold::Playhead))
        );
        // The cursor's mark on the window's edge.
        assert_eq!(
            (hold(200.0, 200.0), hold(205.0, 200.0)),
            (Some(Hold::Cursor), Some(Hold::Cursor))
        );
        assert_eq!(hold(196.0, 200.0), window(Grip::Start));
        assert!(bars.holds(&(0..0), None, 0.0).len() == 1);
    }

    #[test]
    fn a_dragged_window_keeps_its_size_and_a_dragged_edge_leaves_a_bar() {
        let bars = StripBars::new(100, 1000.0);
        let drag = |grip, dx| bars.dragged(&(20..30), grip, dx);
        assert_eq!(drag(Grip::Body, 54.0), 25..35);
        assert_eq!(drag(Grip::Body, -900.0), 0..10);
        assert_eq!(drag(Grip::Body, 900.0), 90..100);
        assert_eq!(drag(Grip::Start, 500.0), 29..30);
        assert_eq!(drag(Grip::Start, -50.0), 15..30);
        assert_eq!(drag(Grip::End, -500.0), 20..21);
        assert_eq!(drag(Grip::End, 900.0), 20..100);
    }

    #[test]
    fn a_section_reaches_to_the_next_one() {
        let bar = |name: Option<&str>| OverviewBar {
            section: name.map(|name| OverviewSection {
                letter: "A".into(),
                name: name.into(),
            }),
            ticks: Vec::new(),
        };
        let bars = [bar(None), bar(Some("Intro")), bar(None), bar(Some("Verse"))];
        let spans: Vec<(Range<usize>, &str)> = section_spans(&bars)
            .into_iter()
            .map(|span| (span.bars, span.name))
            .collect();
        assert_eq!(spans, [(1..3, "Intro"), (3..4, "Verse")]);
    }

    /// Three systems of four bars, 100 points tall, below a title of 50.
    fn place() -> ScorePlace {
        ScorePlace {
            rows_top: 50.0,
            points_per_space: 10.0,
            viewport_height: 200.0,
        }
    }

    fn systems() -> impl Iterator<Item = (Range<usize>, f32)> {
        [(0..4, 10.0), (4..8, 10.0), (8..12, 10.0)].into_iter()
    }

    #[test]
    fn visible_bars_are_those_of_systems_that_show_more_than_a_sliver() {
        assert_eq!(place().visible_bars(systems(), 0.0), 0..8);
        assert_eq!(place().visible_bars(systems(), 140.0), 4..12);
    }

    #[test]
    fn scrolling_to_a_bar_puts_its_system_at_the_top() {
        assert_eq!(place().offset_of_bar(systems(), 2, 12.0), 0.0);
        assert_eq!(place().offset_of_bar(systems(), 9, 12.0), 238.0);
    }
}
