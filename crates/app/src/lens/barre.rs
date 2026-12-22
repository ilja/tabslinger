//! The barre lens: the fret the finger lies on, and full or half.

use rune::{El, Tx};
use tabslinger_core::{BarreDraft, LensDraft, LensKind, LensTargets, Song, beat_place};
use tabslinger_ui::{KeyCapColors, SPACE_4, SPACE_8, bar_button, frame_text, key_cap};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 360.0;
const ROW_HEIGHT: f32 = 30.0;
const LABEL_WIDTH: f32 = 70.0;
const STEP_WIDTH: f32 = 44.0;

pub struct BarreLens {
    draft: BarreDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = BarreDraft::open(targets)?;
    Some(Box::new(BarreLens { draft }))
}

impl Lens for BarreLens {
    fn kind(&self) -> LensKind {
        LensKind::Barre
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Barre"
    }

    fn cap(&self) -> &'static str {
        "⇧B"
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        (
            beat_place(self.draft.targets(), song),
            self.draft.barre().label(),
        )
    }

    fn body(&self, context: &LensContext) -> El {
        let barre = self.draft.barre();
        let muted = context.kit.c.text_muted;
        let row = |label: &str| {
            rune::row().w_full().gap(SPACE_4).items_center().child(
                rune::row().w(LABEL_WIDTH).shrink_by(0.0).child(frame_text(
                    label.to_string(),
                    11.0,
                    400.0,
                    muted,
                )),
            )
        };
        let kinds = [(false, "F", "Full"), (true, "H", "Half")]
            .map(|(half, key, label)| self.kind_tile(half, key, label, context));
        let fret = barre.fret.get();
        let steps = [
            ("Lower fret", "−", fret - 1),
            ("Higher fret", "+", fret + 1),
        ];
        let [lower, higher] = steps.map(|(name, sign, next)| {
            let button = self
                .tile(format!("barre-{sign}"), name, false, context)
                .w(STEP_WIDTH)
                .grow(0.0)
                .shrink_by(0.0)
                .min_w(STEP_WIDTH)
                .child(frame_text(sign, 14.0, 600.0, context.kit.c.text_base));
            button.on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut BarreLens| {
                    lens.draft.pick_fret(next);
                });
            })
        });
        let number = rune::row()
            .grow(1.0)
            .h(ROW_HEIGHT)
            .items_center()
            .justify_center()
            .child(frame_text(
                fret.to_string(),
                17.0,
                700.0,
                context.kit.c.text_base,
            ));
        rune::col()
            .w_full()
            .mt(SPACE_8)
            .gap(SPACE_4)
            .child(row("Fret").child(lower).child(number).child(higher))
            .child(row("Strings").children(kinds))
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("0–9 ← →", "Fret"), ("F H", "Full or half")]
    }
}

impl BarreLens {
    fn tile(&self, key: String, name: &str, current: bool, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let (fill, border) = if current {
            (chrome.selected_fill, chrome.accent)
        } else {
            (chrome.control_fill, chrome.control_border)
        };
        bar_button(&key, name, kit)
            .w(0.0)
            .grow(1.0)
            .h(ROW_HEIGHT)
            .items_center()
            .justify_center()
            .gap(SPACE_8)
            .fill(fill)
            .border(1.0, border)
            .checked(current)
    }

    fn kind_tile(&self, half: bool, key: &str, label: &str, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.barre().half == half;
        let ink = if current {
            chrome.accent_weak
        } else {
            kit.c.text_base
        };
        self.tile(format!("barre-{label}"), label, current, context)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut BarreLens| lens.draft.pick_half(half));
            })
            .child(key_cap(key, KeyCapColors::of(chrome)))
            .child(frame_text(label.to_string(), 12.0, 600.0, ink))
    }
}
