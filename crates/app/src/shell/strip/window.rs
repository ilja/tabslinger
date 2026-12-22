//! The window on the strip: the bars it frames. It shows where the score is until it is dragged
//! or Loop is on; then it holds its bars, and Loop repeats them.

use std::ops::Range;

use rune::{Drag, Phase, Tx};
use tabslinger_core::{BarId, Document};

use super::geometry::{GRIP_REACH, Grip, StripBars};
use crate::app_state::AppState;

/// A mark on an edge of the window is grabbed above this height.
const MARK_HEAD: f32 = 14.0;

#[derive(Debug, Default)]
pub struct StripWindow {
    /// The first and last bar it holds; None while it goes along with the score.
    held: Option<(BarId, BarId)>,
    /// How many bars it frames once it was dragged; as many as the score shows before that.
    size: Option<usize>,
    /// The drag that is on.
    grab: Option<Grab>,
}

#[derive(Debug, Clone)]
enum Grab {
    /// The window, from the bars it framed.
    Window(Grip, Range<usize>),
    Cursor,
    Playhead,
}

impl StripWindow {
    /// The bars it frames while the score shows `visible`.
    fn bars(&self, document: &Document, visible: Range<usize>) -> Range<usize> {
        self.held_bars(document).unwrap_or_else(|| {
            let count = document.song().bars.len();
            let size = self.size.unwrap_or(visible.len()).min(count);
            let start = visible.start.min(count - size);
            start..start + size
        })
    }

    fn held_bars(&self, document: &Document) -> Option<Range<usize>> {
        let (first, last) = self.held?;
        let (first, last) = (document.bar_index(first)?, document.bar_index(last)?);
        (first <= last).then_some(first..last + 1)
    }

    fn hold(&mut self, document: &Document, bars: &Range<usize>) {
        let last = bars.end.checked_sub(1);
        self.held = document
            .bar_id(bars.start)
            .zip(last.and_then(|last| document.bar_id(last)));
        self.size = Some(bars.len());
    }
}

impl AppState {
    /// The bars in the window.
    pub fn window_bars(&self) -> Range<usize> {
        let document = self.open.document();
        self.strip.window.bars(document, self.visible_bars())
    }

    /// Hold the window where it is, and give its bars.
    pub(crate) fn hold_window(&mut self) -> Range<usize> {
        let bars = self.window_bars();
        self.strip.window.hold(self.open.document(), &bars);
        bars
    }

    /// Put the window on the whole song.
    pub(crate) fn hold_whole_song(&mut self) {
        let bars = 0..self.open.document().song().bars.len();
        self.strip.window.hold(self.open.document(), &bars);
    }

    /// The score was scrolled: a window that Loop does not hold goes along once its first bar
    /// is out of sight.
    pub(crate) fn window_follows_score(&mut self) {
        if self.settings.looping || matches!(self.strip.window.grab, Some(Grab::Window(..))) {
            return;
        }
        let held = self.strip.window.held_bars(self.open.document());
        if held.is_none_or(|bars| !self.visible_bars().contains(&bars.start)) {
            self.strip.window.held = None;
        }
    }

    /// The pointer on the strip: the window is dragged by its middle and sized by its edges,
    /// the marks of the cursor and the playhead are dragged to another bar, and a double click
    /// puts the cursor in a bar. A click does nothing.
    pub(super) fn drag_strip(&mut self, bars: StripBars, drag: &Drag, tx: &mut Tx) {
        match drag.phase {
            Phase::Down if drag.clicks >= 2 => self.go_to_bar(bars.bar_at(drag.x), tx),
            Phase::Down => {
                self.strip.window.grab = self.grab_at(bars, drag.x, drag.y);
            }
            Phase::Move => match self.strip.window.grab.clone() {
                Some(Grab::Window(grip, from)) => {
                    self.move_window(grip, bars.dragged(&from, grip, drag.dx), tx);
                }
                Some(Grab::Cursor) => {
                    let bar = bars.bar_at(drag.x);
                    if bar != self.open.session().cursor().bar {
                        self.go_to_bar(bar, tx);
                    }
                }
                Some(Grab::Playhead) => self.play_from_bar(bars.bar_at(drag.x)),
                None => {}
            },
            Phase::Up => {
                if let Some(Grab::Window(..)) = self.strip.window.grab.take() {
                    self.loop_over_window();
                }
            }
        }
    }

    /// What a press at `x` and `y` takes. A mark on an edge of the window is taken by its
    /// upper part only.
    fn grab_at(&self, bars: StripBars, x: f32, y: f32) -> Option<Grab> {
        let window = self.window_bars();
        let grip = bars.grip_at(&window, x);
        let on_edge = matches!(grip, Some(Grip::Start | Grip::End));
        let marked = |mark: f32| (x - mark).abs() <= GRIP_REACH && (!on_edge || y < MARK_HEAD);
        if self.playhead_x(bars).is_some_and(marked) {
            Some(Grab::Playhead)
        } else if marked(self.cursor_x(bars)) {
            Some(Grab::Cursor)
        } else {
            grip.map(|grip| Grab::Window(grip, window))
        }
    }

    fn move_window(&mut self, grip: Grip, to: Range<usize>, tx: &mut Tx) {
        if to == self.window_bars() {
            return;
        }
        self.strip.window.hold(self.open.document(), &to);
        // The score goes along with the window's start; the end can be out of sight.
        if grip != Grip::End {
            self.scroll_to_bar(to.start, tx);
        }
    }
}
