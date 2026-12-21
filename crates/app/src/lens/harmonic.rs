//! The harmonic lens: a list of the six kinds, with a fret stepper for the artificial and
//! tapped ones.

use rune::{El, Tx};
use tabslinger_core::{
    HarmonicDraft, HarmonicKind, LensDraft, LensKind, LensTargets, Song, note_place,
};
use tabslinger_ui::{KeyCapColors, SPACE_4, SPACE_8, bar_button, frame_text, key_cap, mono_text};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 380.0;
const ROW_HEIGHT: f32 = 26.0;
const ROW_GAP: f32 = 1.0;
const LABEL_WIDTH: f32 = 40.0;
const STEP_BUTTON: f32 = 20.0;
const FRET_WIDTH: f32 = 46.0;

pub struct HarmonicLens {
    draft: HarmonicDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = HarmonicDraft::open(targets)?;
    Some(Box::new(HarmonicLens { draft }))
}

impl Lens for HarmonicLens {
    fn kind(&self) -> LensKind {
        LensKind::Harmonic
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Harmonic"
    }

    fn cap(&self) -> &'static str {
        "N"
    }

    fn subtitle(&self, _: &Song) -> (String, String) {
        let kind = self.draft.kind();
        let label = kind.names().0;
        let detail = match self.draft.touch_fret(kind) {
            Some(fret) => format!("{label} {fret}"),
            None => label.to_string(),
        };
        (note_place(self.draft.targets()), detail)
    }

    fn body(&self, context: &LensContext) -> El {
        let rows = HarmonicKind::ALL
            .into_iter()
            .zip(1..)
            .map(|(kind, number)| self.row(kind, number, context));
        rune::col().w_full().mt(SPACE_8).gap(ROW_GAP).children(rows)
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("1–6", "Kind"), ("↑ ↓", "Choose"), ("← →", "Touch fret")]
    }
}

impl HarmonicLens {
    fn row(&self, kind: HarmonicKind, number: u8, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.kind() == kind;
        let (label, name) = kind.names();
        let pick = rune::row()
            .key(format!("harmonic-{number}"))
            .role("button")
            .label(name)
            .focusable(true)
            .w(0.0)
            .grow(1.0)
            .h_full()
            .items_center()
            .gap(SPACE_8)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut HarmonicLens| lens.draft.pick(kind));
            })
            .child(key_cap(&number.to_string(), KeyCapColors::of(chrome)))
            .child(rune::row().w(LABEL_WIDTH).shrink_by(0.0).child(frame_text(
                label,
                12.0,
                700.0,
                chrome.accent_text,
            )))
            .child(frame_text(name, 12.0, 400.0, kit.c.text_base));
        let mut row = rune::row()
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .px(SPACE_4)
            .radius(SPACE_4)
            .hover_fill(kit.c.hover)
            .child(pick);
        if current {
            row = row.fill(chrome.selected_fill);
        }
        match self.draft.touch_fret(kind) {
            Some(fret) => row.child(self.stepper(kind, fret, context)),
            None => row,
        }
    }

    fn stepper(&self, kind: HarmonicKind, fret: u8, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let button = |way: &str, sign: &str, step: i8| {
            bar_button(
                &format!("{}-{way}", kind.names().1.to_lowercase()),
                &format!("Touch fret {way}"),
                kit,
            )
            .size(STEP_BUTTON, STEP_BUTTON)
            .center()
            .radius(SPACE_4)
            .fill(chrome.control_fill)
            .border(1.0, chrome.control_border)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut HarmonicLens| {
                    lens.draft.pick(kind);
                    lens.draft.step(step);
                });
            })
            .child(frame_text(sign, 13.0, 500.0, kit.c.text_base))
        };
        rune::row()
            .shrink_by(0.0)
            .items_center()
            .child(button("down", "−", -1))
            .child(rune::row().w(FRET_WIDTH).center().child(mono_text(
                format!("fret {fret}"),
                10.5,
                400.0,
                kit.c.text_muted,
            )))
            .child(button("up", "+", 1))
    }
}
