//! The section strip under the top bar: the current track, and the whole song seen from far
//! away with a window on it. Dragging the window scrolls the score; the marks of the
//! cursor and the playhead are dragged too, and a double click moves the cursor to a bar.

mod data;
mod geometry;
mod window;

use std::hash::{Hash, Hasher};

use rune::{Drag, El, LineCap, Shape, Tx};
use rune_kit::Kit;
use tabslinger_core::{Cursor, Fraction};
use tabslinger_ui::{ChromeColors, SPACE_4, SPACE_8, SPACE_12, bar_button, frame_text};

use crate::app_state::AppState;
use crate::shell::Popup;

pub use data::StripData;
pub use geometry::{Edge, ScorePlace, SectionSpan, StripBars, section_spans};
use geometry::{Grip, Hold};

pub const STRIP_HEIGHT: f32 = 50.0;
/// The track block is the anchor of the track picker.
pub const TRACK_BLOCK_KEY: &str = "track-block";
const BLOCK_WIDTH: f32 = 188.0;
const COMPACT_BLOCK_WIDTH: f32 = 150.0;
const BLOCK_EDGE: f32 = 3.0;
const MAP_GAP: f32 = 6.0;
const MAP_END: f32 = 10.0;
const HEADER: (f32, f32) = (5.0, 15.0);
const HEADER_RADIUS: f32 = 2.0;
/// Narrower header boxes show no text, or only the letter.
const LETTER_WIDTH: f32 = 14.0;
const NAME_WIDTH: f32 = 40.0;
/// The notes of a bar are drawn between these heights.
const NOTES: (f32, f32) = (24.0, 46.0);
const TICK_HEIGHT: f32 = 2.5;
const MIN_TICK_WIDTH: f32 = 1.5;
const TINT: f32 = 0.14;
const CURSOR_WIDTH: f32 = 1.5;
const CURSOR_HEAD: f32 = 5.0;
const FRAME_RADIUS: f32 = 3.0;
/// Width and height of the grips that size the window.
const GRIP: (f32, f32) = (6.0, 20.0);
const PLAYHEAD_WIDTH: f32 = 2.0;

pub struct Strip<'a> {
    pub state: &'a AppState,
    pub width: f32,
    pub compact: bool,
}

pub fn strip(strip: &Strip, kit: &Kit, chrome: &ChromeColors) -> El {
    let block_width = if strip.compact {
        COMPACT_BLOCK_WIDTH
    } else {
        BLOCK_WIDTH
    };
    let map_width = (strip.width - block_width - MAP_GAP - MAP_END).max(1.0);
    rune::row()
        .key("strip")
        .h(STRIP_HEIGHT)
        .w_full()
        .shrink_by(0.0)
        .fill(chrome.strip)
        .border_sides([0.0, 0.0, 1.0, 0.0], kit.c.border_base)
        .child(track_block(strip.state, block_width, kit, chrome))
        .child(map(strip.state, map_width, kit, chrome))
}

fn track_block(state: &AppState, width: f32, kit: &Kit, chrome: &ChromeColors) -> El {
    let index = state.open.session().cursor().track;
    let track = &state.open.document().song().tracks[index];
    let number = format!("Track {}", index + 1);
    let under = if track.instrument.is_empty() {
        number
    } else {
        format!("{number} · {}", track.instrument)
    };
    let chevron = Shape::new()
        .line(
            [3.0, 5.0],
            [7.0, 9.0],
            1.6,
            LineCap::Round,
            kit.c.text_muted,
        )
        .line(
            [7.0, 9.0],
            [11.0, 5.0],
            1.6,
            LineCap::Round,
            kit.c.text_muted,
        );
    let text = rune::col()
        .grow(1.0)
        .min_w(0.0)
        .justify_center()
        .pl(SPACE_12)
        .pr(SPACE_8)
        .gap(SPACE_4)
        .child(
            rune::row()
                .items_center()
                .gap(SPACE_4)
                .child(frame_text(track.name.clone(), 13.5, 650.0, kit.c.text_base).truncate())
                .child(rune::canvas(chevron).size(14.0, 14.0).shrink_by(0.0)),
        )
        .child(frame_text(under, 11.5, 400.0, kit.c.text_muted).truncate());
    bar_button(TRACK_BLOCK_KEY, "Tracks", kit)
        .w(width)
        .h_full()
        .radius(0.0)
        .fill(chrome.inset_well)
        .on_press(|s: &mut AppState| {
            if matches!(s.popup, Some(Popup::Tracks { .. })) {
                s.close_popup();
            } else {
                s.show_tracks();
            }
        })
        .child(
            rune::el()
                .w(BLOCK_EDGE)
                .h_full()
                .shrink_by(0.0)
                .fill(chrome.link),
        )
        .child(text)
}

/// The whole song: section headers, notes and barlines, the window with its notes lit, and the
/// cursor.
fn map(state: &AppState, width: f32, kit: &Kit, chrome: &ChromeColors) -> El {
    let bars = StripBars::new(state.strip.bars.len(), width);
    let height = STRIP_HEIGHT - 1.0;
    let mut map = rune::el()
        .key("strip-map")
        .absolute(MAP_GAP, 0.0)
        .size(width, height)
        .child(
            song_picture(state, bars, width, kit, chrome)
                .absolute(0.0, 0.0)
                .size(width, height),
        );
    let window = state.window_bars();
    if !window.is_empty() {
        let lit = rune::canvas(ticks(state, bars, window.clone(), chrome.link))
            .key("strip-lit")
            .absolute(bars.x(window.start), 0.0)
            .size(bars.x(window.len()), height);
        map = map.child(lit).children(window_frame(
            bars,
            &window,
            height,
            state.settings.looping,
            chrome,
        ));
    }
    map = map.child(cursor_mark(state, bars, chrome));
    if let Some(x) = state.playhead_x(bars) {
        map = map.child(playhead_mark(x, kit));
    }
    // The room beside the map belongs to it too, so that an edge at its end has two sides.
    let area = rune::el()
        .key("strip-area")
        .role("button")
        .label("Song overview")
        .size(MAP_GAP + width + MAP_END, height)
        .shrink_by(0.0)
        .on_drag(move |s: &mut AppState, drag: &mut Drag, tx: &mut Tx| {
            s.drag_strip(bars, drag, drag.x - MAP_GAP, tx);
        })
        .child(map);
    match state.drag_cursor() {
        Some(cursor) => area.cursor(cursor),
        None => area.children(hold_zones(state, bars, height)),
    }
}

/// An unseen layer that gives the pointer its shape over each thing it can take hold of. The
/// first of them is on top.
fn hold_zones(state: &AppState, bars: StripBars, height: f32) -> impl Iterator<Item = El> {
    let zones = state.strip_holds(bars).into_iter().rev();
    let mut made: Vec<Hold> = Vec::new();
    zones.map(move |(hold, zone)| {
        // An edge has two zones.
        let nth = made.iter().filter(|&&other| other == hold).count();
        made.push(hold);
        let cursor = match hold {
            Hold::Window(Grip::Start | Grip::End) => rune::Cursor::ResizeEw,
            _ => rune::Cursor::Grab,
        };
        rune::el()
            .key(format!("strip-hold-{hold:?}-{nth}"))
            .absolute(MAP_GAP + zone.start, 0.0)
            .size(zone.end - zone.start, height)
            .hit()
            .cursor(cursor)
    })
}

/// The window's frame, filled while its bars loop, with a grip on each edge.
fn window_frame(
    bars: StripBars,
    window: &std::ops::Range<usize>,
    height: f32,
    loops: bool,
    chrome: &ChromeColors,
) -> [El; 3] {
    let (start, end) = (bars.x(window.start), bars.x(window.end));
    let mut frame = rune::el()
        .key("strip-frame")
        .absolute(start, 2.0)
        .size(end - start, height - 4.0)
        .radius(FRAME_RADIUS)
        .border(2.0, chrome.link);
    if loops {
        frame = frame.fill(chrome.link.alpha(TINT));
    }
    let grip = |key: &str, x: f32| {
        rune::el()
            .key(key.to_string())
            .absolute(x - GRIP.0 / 2.0, (height - GRIP.1) / 2.0)
            .size(GRIP.0, GRIP.1)
            .radius(FRAME_RADIUS)
            .fill(chrome.link)
    };
    [
        frame,
        grip("strip-grip-start", start + 1.0),
        grip("strip-grip-end", end - 1.0),
    ]
}

/// The parts that only change with the song, the width or the theme.
fn song_picture(
    state: &AppState,
    bars: StripBars,
    width: f32,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    let mut version = std::hash::DefaultHasher::new();
    state.strip.version().hash(&mut version);
    width.to_bits().hash(&mut version);
    state.appearance.is_dark().hash(&mut version);
    state.settings.light_theme.hash(&mut version);
    state.settings.dark_theme.hash(&mut version);
    rune::memo("strip-song", version.finish(), || {
        let height = STRIP_HEIGHT - 1.0;
        let overview = &state.strip.bars;
        let spans = section_spans(overview);
        let all = 0..overview.len();
        let mut lines = ticks(state, bars, all.clone(), kit.c.text_muted.alpha(0.55));
        let starts = all
            .filter(|&bar| bars.has_barlines() || spans.iter().any(|span| span.bars.start == bar));
        for bar in starts.chain([overview.len()]) {
            lines = lines.rect(
                [bars.x(bar), NOTES.0 - 1.0, 1.0, NOTES.1 - NOTES.0],
                kit.c.border_base,
            );
        }
        rune::el()
            .size(width, height)
            .child(rune::canvas(lines).absolute(0.0, 0.0).size(width, height))
            .children(
                spans
                    .iter()
                    .enumerate()
                    .map(|(index, span)| header(index, span, bars, kit, chrome)),
            )
    })
}

fn header(
    index: usize,
    span: &SectionSpan,
    bars: StripBars,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    // Neighbours alternate between two tints.
    let ink = if index.is_multiple_of(2) {
        chrome.link
    } else {
        kit.c.text_base
    };
    let width = (bars.x(span.bars.end) - bars.x(span.bars.start) - 2.0).max(1.0);
    let mut header = rune::row()
        .key(format!("strip-section-{index}"))
        .absolute(bars.x(span.bars.start) + 1.0, HEADER.0)
        .size(width, HEADER.1)
        .items_center()
        .clip_x()
        .radius(HEADER_RADIUS)
        .fill(ink.alpha(TINT));
    if width >= LETTER_WIDTH {
        header = header.child(
            frame_text(span.letter.to_string(), 9.5, 700.0, ink)
                .ml(SPACE_4)
                .shrink_by(0.0),
        );
    }
    if width >= NAME_WIDTH {
        header = header.child(
            frame_text(span.name.to_uppercase(), 9.5, 700.0, ink)
                .ml(SPACE_8)
                .min_w(0.0)
                .truncate(),
        );
    }
    header
}

/// One dash per note of the bars `shown`, higher for higher notes. The first of them is at 0.
fn ticks(
    state: &AppState,
    bars: StripBars,
    shown: std::ops::Range<usize>,
    color: rune::Color,
) -> Shape {
    let (top, bottom) = NOTES;
    let room = bottom - top - TICK_HEIGHT;
    let mut shape = Shape::new();
    for (place, bar) in shown.enumerate() {
        let Some(data) = state.strip.bars.get(bar) else {
            continue;
        };
        for tick in bars.thinned(&data.ticks) {
            let x = bars.x(place) + 1.0 + tick.x * (bars.bar_width - 2.0).max(0.0);
            let width = (tick.width * bars.bar_width - 1.0).max(MIN_TICK_WIDTH);
            let y = top + (1.0 - tick.height) * room;
            shape = shape.rect([x, y, width, TICK_HEIGHT], color);
        }
    }
    shape
}

fn cursor_mark(state: &AppState, bars: StripBars, chrome: &ChromeColors) -> El {
    let x = state.cursor_x(bars);
    let height = STRIP_HEIGHT - 1.0;
    let head = Shape::new().fill(
        [
            [0.0, 0.0],
            [CURSOR_HEAD * 2.0, 0.0],
            [CURSOR_HEAD, CURSOR_HEAD],
        ],
        chrome.accent,
    );
    let head = head.rect(
        [
            CURSOR_HEAD - CURSOR_WIDTH / 2.0,
            0.0,
            CURSOR_WIDTH,
            height - 3.0,
        ],
        chrome.accent,
    );
    rune::canvas(head)
        .key("strip-cursor")
        .absolute(x - CURSOR_HEAD, 0.0)
        .size(CURSOR_HEAD * 2.0, height)
}

/// A thin line where the song sounds.
fn playhead_mark(x: f32, kit: &Kit) -> El {
    rune::el()
        .key("strip-playhead")
        .absolute(x - PLAYHEAD_WIDTH / 2.0, 0.0)
        .size(PLAYHEAD_WIDTH, STRIP_HEIGHT - 1.0)
        .fill(kit.c.text_base)
}

impl AppState {
    fn cursor_x(&self, bars: StripBars) -> f32 {
        let cursor = self.open.session().cursor();
        self.strip_x(bars, cursor.bar, cursor.pos.as_f64())
    }

    fn playhead_x(&self, bars: StripBars) -> Option<f32> {
        let playhead = self.player.playhead()?;
        if let Some(bar) = self.dragged_playhead() {
            return Some(bars.x(bar));
        }
        Some(self.strip_x(bars, playhead.bar, playhead.pos))
    }

    /// Where `pos` whole notes into `bar` is on the strip.
    fn strip_x(&self, bars: StripBars, bar: usize, pos: f64) -> f32 {
        let meter = self.open.document().song().bars[bar].meter.length();
        bars.x(bar) + (pos / meter.as_f64()).min(1.0) as f32 * bars.bar_width
    }

    /// The bars that the score viewport shows.
    pub fn visible_bars(&self) -> std::ops::Range<usize> {
        self.score_place.get().map_or(0..0, |place| {
            place.visible_bars(self.system_heights(), self.score_scroll)
        })
    }

    /// Scroll the score to the system of `bar`; the cursor stays.
    pub fn scroll_to_bar(&self, bar: usize, tx: &mut Tx) {
        if let Some(place) = self.score_place.get() {
            let offset = place.offset_of_bar(self.system_heights(), bar, SPACE_12);
            tx.scroll_to_y("score-scroll", offset.max(0.0));
        }
    }

    /// Put the cursor at the start of `bar` and show it.
    pub fn go_to_bar(&mut self, bar: usize, tx: &mut Tx) {
        self.place_cursor(Cursor {
            bar,
            pos: Fraction::ZERO,
            ..self.open.session().cursor()
        });
        self.scroll_to_bar(bar, tx);
    }

    /// Each system's bars and height in staff spaces.
    fn system_heights(&self) -> impl Iterator<Item = (std::ops::Range<usize>, f32)> {
        let systems = self.score.layout.systems.iter();
        systems.map(|system| (system.bars.clone(), system.height as f32))
    }
}
