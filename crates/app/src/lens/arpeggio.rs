//! The arpeggio lens: which way the chord rolls, and how fast.

use rune::{El, Tx};
use tabslinger_core::{
    ArpeggioDraft, ArpeggioSpeed, LensDraft, LensKind, LensTargets, Song, Strum, beat_place,
};
use tabslinger_ui::{KeyCapColors, SPACE_4, SPACE_8, bar_button, frame_text, key_cap};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 460.0;
const ROW_HEIGHT: f32 = 30.0;
const LABEL_WIDTH: f32 = 70.0;

pub struct ArpeggioLens {
    draft: ArpeggioDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = ArpeggioDraft::open(targets)?;
    Some(Box::new(ArpeggioLens { draft }))
}

fn direction_name(direction: Strum) -> &'static str {
    match direction {
        Strum::Down => "down",
        Strum::Up => "up",
    }
}

fn speed_name(speed: ArpeggioSpeed) -> &'static str {
    match speed {
        ArpeggioSpeed::Sixteenth => "slow",
        ArpeggioSpeed::ThirtySecond => "medium",
        ArpeggioSpeed::SixtyFourth => "fast",
    }
}

impl Lens for ArpeggioLens {
    fn kind(&self) -> LensKind {
        LensKind::Arpeggio
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Arpeggio"
    }

    fn cap(&self) -> &'static str {
        "E"
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        (
            beat_place(self.draft.targets(), song),
            format!(
                "{}, {}",
                direction_name(self.draft.direction()),
                speed_name(self.draft.speed())
            ),
        )
    }

    fn body(&self, context: &LensContext) -> El {
        let directions = [
            (Strum::Down, "D", "Down", "from the lowest string"),
            (Strum::Up, "U", "Up", "from the highest string"),
        ]
        .map(|(direction, key, label, detail)| {
            let current = self.draft.direction() == direction;
            self.tile(
                (
                    format!("arpeggio-{}", direction_name(direction)),
                    format!("{label}, {detail}"),
                ),
                (key, label),
                current,
                context,
            )
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut ArpeggioLens| lens.draft.pick_direction(direction));
            })
        });
        let speeds = [
            (ArpeggioSpeed::Sixteenth, "1", "Slow 1/16"),
            (ArpeggioSpeed::ThirtySecond, "2", "Medium 1/32"),
            (ArpeggioSpeed::SixtyFourth, "3", "Fast 1/64"),
        ]
        .map(|(speed, key, label)| {
            let current = self.draft.speed() == speed;
            self.tile(
                (format!("arpeggio-speed-{key}"), label.to_string()),
                (key, label),
                current,
                context,
            )
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut ArpeggioLens| lens.draft.pick_speed(speed));
            })
        });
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
        rune::col()
            .w_full()
            .mt(SPACE_8)
            .gap(SPACE_4)
            .child(row("Direction").children(directions))
            .child(row("Per string").children(speeds))
            .child(frame_text(
                "Rolls slower than a strum and rings on; the last string starts within the beat.",
                10.8,
                400.0,
                muted,
            ))
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("D U", "Direction"), ("1–3 ← →", "Speed")]
    }
}

impl ArpeggioLens {
    fn tile(
        &self,
        (id, name): (String, String),
        (key, label): (&str, &str),
        current: bool,
        context: &LensContext,
    ) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let (fill, border, ink) = if current {
            (chrome.selected_fill, chrome.accent, chrome.accent_weak)
        } else {
            (chrome.control_fill, chrome.control_border, kit.c.text_base)
        };
        bar_button(&id, &name, kit)
            .w(0.0)
            .grow(1.0)
            .h(ROW_HEIGHT)
            .items_center()
            .justify_center()
            .gap(SPACE_8)
            .fill(fill)
            .border(1.0, border)
            .checked(current)
            .child(key_cap(key, KeyCapColors::of(chrome)))
            .child(frame_text(label.to_string(), 12.0, 600.0, ink))
    }
}
