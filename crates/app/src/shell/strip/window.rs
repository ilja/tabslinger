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
    /// What it holds; None while it goes along with the score.
    held: Option<Held>,
    /// How many bars it frames once it was dragged; as many as the score shows before that.
    size: Option<usize>,
    /// The drag that is on.
    grab: Option<Grab>,
}

#[derive(Debug)]
enum Held {
    /// Every bar, also those that are added later.
    Song,
    /// These bars in the song's order, as far as the song still has them, and what is put between them.
    Bars(Vec<BarId>),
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
        match self.held.as_ref()? {
            Held::Song => Some(0..document.song().bars.len()),
            Held::Bars(ids) => {
                let index = |&id: &BarId| document.bar_index(id);
                Some(ids.iter().find_map(index)?..ids.iter().rev().find_map(index)? + 1)
            }
        }
    }

    fn hold(&mut self, document: &Document, bars: &Range<usize>) {
        if bars.is_empty() {
            return;
        }
        let ids = bars.clone().filter_map(|bar| document.bar_id(bar));
        self.held = Some(Held::Bars(ids.collect()));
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
        if !self.holds_window() {
            self.strip.window.hold(self.open.document(), &bars);
        }
        bars
    }

    /// Put the window on the whole song.
    pub(crate) fn hold_whole_song(&mut self) {
        self.strip.window.held = Some(Held::Song);
        self.strip.window.size = Some(self.open.document().song().bars.len());
    }

    /// The window holds bars that the song still has.
    fn holds_window(&self) -> bool {
        let document = self.open.document();
        self.strip.window.held_bars(document).is_some()
    }

    /// The score was scrolled to `offset`, by the user or by the app. Loop holds the window;
    /// without it the window goes along once its first bar is out of sight.
    pub(crate) fn score_scrolled(&mut self, offset: f32, by_hand: bool) {
        if by_hand && self.settings.looping && !self.holds_window() {
            self.hold_window();
        }
        self.score_scroll = offset;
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
            Phase::Down if drag.clicks >= 2 => {
                self.scrolled_by_hand();
                self.go_to_bar(bars.bar_at(drag.x), tx);
            }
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
                        self.scrolled_by_hand();
                        self.go_to_bar(bar, tx);
                    }
                }
                Some(Grab::Playhead) => self.play_from_bar(bars.bar_at(drag.x)),
                None => {}
            },
            Phase::Up => {
                self.strip.window.grab = None;
                if self.player.loops_window() {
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
            self.scrolled_by_hand();
            self.scroll_to_bar(to.start, tx);
        }
    }
}
