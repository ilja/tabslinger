//! The rake lens: which way the pick comes, and how many strings it crosses.

use rune::{El, Tx};
use tabslinger_core::{LensDraft, LensKind, LensTargets, RakeDraft, Song, Strum, beat_place};
use tabslinger_ui::{
    KeyCapColors, SPACE_4, SPACE_8, bar_button, disabled_unless, frame_text, key_cap,
};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 360.0;
const ROW_HEIGHT: f32 = 30.0;
const LABEL_WIDTH: f32 = 70.0;

pub struct RakeLens {
    draft: RakeDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = RakeDraft::open(targets)?;
    Some(Box::new(RakeLens { draft }))
}

fn direction_name(direction: Strum) -> &'static str {
    match direction {
        Strum::Down => "down",
        Strum::Up => "up",
    }
}

impl Lens for RakeLens {
    fn kind(&self) -> LensKind {
        LensKind::Rake
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Rake"
    }

    fn cap(&self) -> &'static str {
        "⇧X"
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        let strings = match self.draft.strings() {
            1 => "1 string".to_string(),
            count => format!("{count} strings"),
        };
        let direction = direction_name(self.draft.direction());
        (
            beat_place(self.draft.targets(), song),
            format!("{direction}, {strings}"),
        )
    }

    fn body(&self, context: &LensContext) -> El {
        let directions = [
            (Strum::Down, "D", "Down", "from the low strings"),
            (Strum::Up, "U", "Up", "from the high strings"),
        ]
        .map(|(direction, key, label, detail)| {
            self.direction_tile(direction, key, label, detail, context)
        });
        let counts = (1..=self.draft.room(self.draft.direction()))
            .map(|count| self.count_tile(count, context));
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
            .child(row("Strings").children(counts))
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("D U", "Direction"), ("1–5 ← →", "Strings")]
    }
}

impl RakeLens {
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

    fn direction_tile(
        &self,
        direction: Strum,
        key: &str,
        label: &str,
        detail: &str,
        context: &LensContext,
    ) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.direction() == direction;
        let ink = if current {
            chrome.accent_weak
        } else {
            kit.c.text_base
        };
        let button = self
            .tile(
                format!("rake-{}", direction_name(direction)),
                &format!("{label}, {detail}"),
                current,
                context,
            )
            .child(key_cap(key, KeyCapColors::of(chrome)))
            .child(frame_text(label.to_string(), 12.0, 600.0, ink));
        if self.draft.room(direction) == 0 {
            return disabled_unless(button, false).help("No string beside the note on that side");
        }
        button
            .help(format!("Comes {detail}"))
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut RakeLens| {
                    lens.draft.pick_direction(direction);
                });
            })
    }

    fn count_tile(&self, count: u8, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.strings() == count;
        let ink = if current {
            chrome.accent_weak
        } else {
            kit.c.text_base
        };
        self.tile(
            format!("rake-strings-{count}"),
            &format!("{count} strings"),
            current,
            context,
        )
        .on_press(move |s: &mut AppState, _: &mut Tx| {
            s.change_lens(|lens: &mut RakeLens| {
                lens.draft.pick_strings(count);
            });
        })
        .child(frame_text(count.to_string(), 12.0, 600.0, ink))
    }
}
