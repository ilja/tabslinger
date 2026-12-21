//! Clicking and dragging on the system rows.

use rune::{Drag, El, Phase, Tx};
use tabslinger_engrave::{
    Point, SystemHit, SystemLayout, clamp_to_system, hit_test_system, voice_at,
};

use crate::score_view::ScoreView;

/// Travel on one axis past which a press is a drag, matching Rune's click slop.
const DRAG_SLOP: f32 = 4.0;

/// What the pointer asked for on the score.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreGesture {
    Click(SystemHit),
    /// Shift+click or Shift+drag.
    Extend(SystemHit),
    Drag {
        anchor: SystemHit,
        focus: SystemHit,
    },
    /// A double click on the title block.
    TitleDoubleClick,
}

/// Listen for gestures on the row of the system that starts at `first_bar`. Positions are
/// resolved against the state as it is when the event arrives.
pub(crate) fn pointer_row<S: 'static>(
    row: El,
    first_bar: usize,
    points_per_space: f32,
    read: fn(&S) -> &ScoreView,
    on_gesture: fn(&mut S, ScoreGesture),
) -> El {
    let p = points_per_space;
    row.on_background_press(move |s: &mut S, tx: &mut Tx| {
        let Some(press) = tx.press_point() else {
            return;
        };
        let extend = tx.mods().shift;
        let at = staff_point(press.x, press.y, p);
        let Some(hit) = click_hit(read(s), first_bar, at, !extend) else {
            return;
        };
        let gesture = if extend {
            ScoreGesture::Extend(hit)
        } else {
            ScoreGesture::Click(hit)
        };
        on_gesture(s, gesture);
    })
    .on_drag(move |s: &mut S, drag: &mut Drag, _: &mut Tx| {
        if drag.phase == Phase::Down || drag.cancelled() {
            return;
        }
        // `data` remembers that this press became a drag, also when it comes back.
        if drag.data == 0.0 && drag.dx.abs() <= DRAG_SLOP && drag.dy.abs() <= DRAG_SLOP {
            return;
        }
        drag.data = 1.0;
        let view = read(s);
        let extend = drag.press_mods().shift;
        let start = staff_point(drag.start_x, drag.start_y, p);
        let Some(anchor) = drag_hit(view, first_bar, start, None, !extend) else {
            return;
        };
        let end = staff_point(drag.x, drag.y, p);
        // A range stays in the voice it starts in.
        let Some(focus) = drag_hit(view, first_bar, end, Some(anchor.voice), false) else {
            return;
        };
        let gesture = if extend {
            ScoreGesture::Extend(focus)
        } else {
            ScoreGesture::Drag { anchor, focus }
        };
        on_gesture(s, gesture);
    })
}

/// A row-local point in logical points as staff spaces.
fn staff_point(x: f32, y: f32, points_per_space: f32) -> Point {
    Point {
        x: f64::from(x / points_per_space),
        y: f64::from(y / points_per_space),
    }
}

/// The voice a press on `system` works in: the one of the note under it when `switch`,
/// else the cursor's.
fn pressed_voice(view: &ScoreView, system: &SystemLayout, at: Point, switch: bool) -> usize {
    let active = view.active_voice();
    switch
        .then(|| voice_at(system, at, active))
        .flatten()
        .unwrap_or(active)
}

fn click_hit(view: &ScoreView, first_bar: usize, at: Point, switch: bool) -> Option<SystemHit> {
    let index = view.layout.system_of_bar(first_bar)?;
    let system = view.layout.systems.get(index)?;
    hit_test_system(system, at, pressed_voice(view, system, at, switch))
}

/// The hit of a drag point, which may have left its row: the system at that height, and its
/// nearest beat in `voice`, or in the voice under the point.
fn drag_hit(
    view: &ScoreView,
    first_bar: usize,
    at: Point,
    voice: Option<usize>,
    switch: bool,
) -> Option<SystemHit> {
    let systems = &view.layout.systems;
    let row = systems.get(view.layout.system_of_bar(first_bar)?)?;
    let page_y = row.y + at.y;
    let system = systems
        .iter()
        .find(|system| page_y < system.y + system.height)
        .or(systems.last())?;
    let local = Point {
        x: at.x,
        y: page_y - system.y,
    };
    let voice = voice.unwrap_or_else(|| pressed_voice(view, system, local, switch));
    hit_test_system(system, clamp_to_system(system, local), voice)
}
