//! The bend and whammy lens: the curve graph with draggable points and stretches, and the
//! presets it starts from. A switch in the title moves between the two.

use rune::{Drag, El, Phase, Tx};
use tabslinger_core::{
    CurveLensDraft, CurveTab, LensDraft, LensKind, LensTargets, Song, TimeAxis, beat_place,
    curve_path, note_place,
};
use tabslinger_ui::{KeyCapColors, bar_button, disabled_unless, frame_text, key_cap};

use crate::app_state::AppState;
use crate::lens::curve_plot::{PitchScale, PlotHit, TIME_STEP, hit, time_at, x_of};
use crate::lens::{Lens, LensContext};

mod graph;
mod presets;

const WIDTH: f32 = 592.0;
/// Between `SPACE_4` and `SPACE_8`, as the mockup sets the lens.
const HALF_STEP: f32 = 6.0;
const COLUMN_GAP: f32 = 14.0;
const SWITCH_HEIGHT: f32 = 22.0;
const SWITCH_PADDING: f32 = 8.0;
const SWITCH_RADIUS: f32 = 6.0;

/// A pointer gesture on the graph.
struct Gesture {
    /// The draft before the press, for a cancelled gesture.
    before: CurveLensDraft,
    /// The graph's scale at the press; it stays while the pointer moves.
    scale: PitchScale,
    held: Held,
}

#[derive(Clone, Copy)]
enum Held {
    Point(usize),
    /// The stretch that starts at this point.
    Stretch(usize),
}

pub struct CurveLens {
    draft: CurveLensDraft,
    gesture: Option<Gesture>,
}

pub fn open_bend(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, CurveTab::Bend)
}

pub fn open_whammy(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, CurveTab::Whammy)
}

fn open(targets: LensTargets, tab: CurveTab) -> Option<Box<dyn Lens>> {
    let draft = CurveLensDraft::open(targets, tab)?;
    Some(Box::new(CurveLens {
        draft,
        gesture: None,
    }))
}

impl CurveLens {
    /// Take point `index`, as a press on it does.
    pub fn grab_point(&mut self, index: usize) {
        self.hold(Held::Point(index));
        self.draft.curve_mut().select(index);
    }

    fn scale(&self) -> PitchScale {
        if let Some(gesture) = &self.gesture {
            return gesture.scale;
        }
        let points = self.draft.curve().points();
        match self.draft.tab() {
            CurveTab::Bend => PitchScale::bend(points),
            CurveTab::Whammy => PitchScale::whammy(points),
        }
    }

    fn hold(&mut self, held: Held) {
        self.gesture = Some(Gesture {
            before: self.draft.clone(),
            scale: self.scale(),
            held,
        });
    }

    /// A press on the graph: take the point there, or put a new one on the line.
    fn press_plot(&mut self, at: [f32; 2]) {
        match hit(self.draft.curve().points(), self.scale(), at) {
            Some(PlotHit::Point(index)) => self.grab_point(index),
            Some(PlotHit::Line { time, pitch }) => {
                // Held before the point goes in, so that a cancelled press takes it out.
                self.hold(Held::Point(0));
                let added = self.draft.curve_mut().add_point(time, pitch);
                let index = self.draft.curve().selected();
                self.gesture = self
                    .gesture
                    .take()
                    .filter(|_| added)
                    .map(|gesture| Gesture {
                        held: Held::Point(index),
                        ..gesture
                    });
            }
            None => {}
        }
    }

    /// A press on the strip under the graph: take the stretch above that time.
    fn press_strip(&mut self, x: f32) {
        let segments = self.draft.curve().segments();
        let under = segments.iter().find(|segment| {
            let (from, to) = (f32::from(segment.from.time), f32::from(segment.to.time));
            (x_of(from)..=x_of(to)).contains(&x)
        });
        if let Some(first) = under.map(|segment| segment.first) {
            self.hold(Held::Stretch(first));
            self.draft.curve_mut().select(first);
        }
    }

    /// The pointer moved to `at`, having travelled `dx` since the press.
    fn move_to(&mut self, at: [f32; 2], dx: f32) {
        let Some(gesture) = &self.gesture else {
            return;
        };
        match gesture.held {
            Held::Point(index) => {
                let pitch = gesture.scale.pitch_at(at[1]);
                self.draft
                    .curve_mut()
                    .move_point(index, time_at(at[0]), pitch);
            }
            Held::Stretch(first) => {
                let steps = (dx / TIME_STEP).round() as i16;
                self.draft = gesture.before.clone();
                self.draft.curve_mut().select(first);
                self.draft.curve_mut().move_segment(first, steps);
            }
        }
    }

    fn release(&mut self, cancelled: bool) {
        if let Some(gesture) = self.gesture.take()
            && cancelled
        {
            self.draft = gesture.before;
        }
    }

    fn switch_control(&self, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let tabs = [
            (CurveTab::Bend, "Bend", "B"),
            (CurveTab::Whammy, "Whammy", "W"),
        ];
        let buttons = tabs.map(|(tab, name, cap)| {
            let on = self.draft.tab() == tab;
            let ink = if on {
                chrome.accent_ink
            } else {
                kit.c.text_muted
            };
            let caps = if on {
                KeyCapColors {
                    fill: chrome.accent_ink,
                    border: chrome.accent_ink,
                    text: chrome.accent_soft,
                }
            } else {
                KeyCapColors::of(chrome)
            };
            let mut button = bar_button(&format!("curve-tab-{name}"), name, kit)
                .h(SWITCH_HEIGHT)
                .px(SWITCH_PADDING)
                .gap(HALF_STEP)
                .items_center()
                .radius(SWITCH_RADIUS - 1.0)
                .checked(on)
                .child(frame_text(name, 11.5, if on { 700.0 } else { 400.0 }, ink))
                .child(key_cap(cap, caps));
            if on {
                button = button.fill(chrome.accent);
            }
            if !self.draft.has(tab) {
                return disabled_unless(button, false);
            }
            button.on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut CurveLens| lens.draft.switch(tab));
            })
        });
        rune::row()
            .shrink_by(0.0)
            .radius(SWITCH_RADIUS)
            .border(1.0, chrome.strong_border)
            .px(1.0)
            .py(1.0)
            .children(buttons)
    }
}

/// A gesture on the graph or on the strip under it, in the graph's points.
fn drag(
    start: fn(&mut CurveLens, [f32; 2]),
    offset_y: f32,
) -> impl Fn(&mut AppState, &mut Drag, &mut Tx) + 'static {
    move |s, drag, _| {
        // Window travel holds also when the graph moves under the pointer.
        let at = [drag.start_x + drag.dx, drag.start_y + offset_y + drag.dy];
        let (phase, cancelled, dx) = (drag.phase, drag.cancelled(), drag.dx);
        s.change_lens(|lens: &mut CurveLens| match phase {
            Phase::Down => start(lens, at),
            Phase::Move => lens.move_to(at, dx),
            Phase::Up => lens.release(cancelled),
        });
    }
}

impl Lens for CurveLens {
    fn kind(&self) -> LensKind {
        match self.draft.tab() {
            CurveTab::Bend => LensKind::Bend,
            CurveTab::Whammy => LensKind::Whammy,
        }
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        match self.draft.tab() {
            CurveTab::Bend => "Bend",
            CurveTab::Whammy => "Whammy",
        }
    }

    fn cap(&self) -> &'static str {
        match self.draft.tab() {
            CurveTab::Bend => "B",
            CurveTab::Whammy => "W",
        }
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        let targets = self.draft.targets();
        let tab = self.draft.tab();
        let place = match tab {
            CurveTab::Bend => note_place(targets),
            CurveTab::Whammy => beat_place(targets, song),
        };
        let path = curve_path(tab, self.draft.curve().points(), targets, song);
        (place, path)
    }

    fn header(&self, context: &LensContext) -> Option<El> {
        Some(self.switch_control(context))
    }

    fn body(&self, context: &LensContext) -> El {
        let axis = TimeAxis::of(self.draft.targets(), context.song);
        rune::row()
            .w_full()
            .mt(HALF_STEP)
            .gap(COLUMN_GAP)
            .child(graph::graph(self, &axis, context))
            .child(presets::presets(&self.draft, context))
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        const BEND: &[(&str, &str)] = &[
            ("1–5", "Start from"),
            ("Tab", "Next point"),
            ("↑ ↓", "¼ tone"),
            ("← →", "Time"),
            ("⇧ ← →", "Move hold or release"),
            ("W", "Whammy"),
        ];
        const WHAMMY: &[(&str, &str)] = &[
            ("1–5", "Start from"),
            ("Tab", "Next point"),
            ("↑ ↓", "¼ tone"),
            ("← →", "Time"),
            ("⇧ ← →", "Move hold or return"),
            ("B", "Bend"),
        ];
        match self.draft.tab() {
            CurveTab::Bend => BEND,
            CurveTab::Whammy => WHAMMY,
        }
    }
}
