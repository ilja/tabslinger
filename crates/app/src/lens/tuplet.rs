//! The tuplet lens: the n:m as it is typed, the common ones as tiles, and the nesting of the
//! beat it starts on.

use rune::{El, Tx};
use tabslinger_core::{
    LensDraft, LensKind, LensTargets, Song, TUPLET_PRESETS, Tuplet, TupletDraft, beat_place,
    execute,
};
use tabslinger_ui::{
    KeyCapColors, SPACE_4, SPACE_8, SPACE_12, bar_button, frame_text, key_cap, mono_text,
};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 400.0;
const FIELD: (f32, f32) = (92.0, 34.0);
const TILE_HEIGHT: f32 = 46.0;
const FIELD_RADIUS: f32 = 6.0;

pub struct TupletLens {
    draft: TupletDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = TupletDraft::open(targets)?;
    Some(Box::new(TupletLens { draft }))
}

impl Lens for TupletLens {
    fn kind(&self) -> LensKind {
        LensKind::Tuplet
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Tuplet"
    }

    fn cap(&self) -> &'static str {
        "/"
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        let detail = self
            .draft
            .choice()
            .map_or_else(|| "…".to_string(), |tuplet| tuplet.to_string());
        (beat_place(self.draft.targets(), song), detail)
    }

    fn body(&self, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let tiles = TUPLET_PRESETS.map(|n| self.preset(n, context));
        let typed = match (self.draft.text(), self.draft.choice()) {
            ("", Some(tuplet)) => tuplet.to_string(),
            (text, _) => text.to_string(),
        };
        let meaning = self.draft.choice().map_or_else(
            || "Type a number, or n:m".to_string(),
            |tuplet| format!("{} notes in the time of {}", tuplet.n(), tuplet.m()),
        );
        let field = rune::row()
            .key("tuplet-field")
            .size(FIELD.0, FIELD.1)
            .shrink_by(0.0)
            .center()
            .radius(FIELD_RADIUS)
            .fill(chrome.inset_well)
            .border(1.0, chrome.accent)
            .child(mono_text(typed, 16.0, 700.0, kit.c.text_base));
        let mut body = rune::col()
            .w_full()
            .mt(SPACE_8)
            .gap(SPACE_8)
            .child(rune::row().w_full().gap(SPACE_4).children(tiles))
            .child(
                rune::row()
                    .w_full()
                    .gap(SPACE_12)
                    .items_center()
                    .child(field)
                    .child(
                        rune::col()
                            .gap(SPACE_4)
                            .child(frame_text(meaning, 12.0, 500.0, kit.c.text_base))
                            .child(frame_text(self.nesting(), 10.6, 400.0, kit.c.text_muted)),
                    ),
            );
        if let Some(reason) = self.refusal(context.song) {
            body = body.child(frame_text(reason, 10.6, 500.0, kit.c.danger.fg).w_full());
        }
        body
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("3 5 6 7 9", "Common"), (":", "Any n:m"), ("← →", "Choose")]
    }
}

impl TupletLens {
    fn preset(&self, n: u8, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let mut alone = self.draft.clone();
        alone.pick(n);
        let label = alone.choice().map_or_else(String::new, |t| t.to_string());
        let current = self.draft.choice() == alone.choice();
        let (fill, border, ink) = if current {
            (chrome.selected_fill, chrome.accent, chrome.accent_weak)
        } else {
            (chrome.control_fill, chrome.control_border, kit.c.text_base)
        };
        bar_button(&format!("tuplet-{n}"), &label, kit)
            .w(0.0)
            .grow(1.0)
            .h(TILE_HEIGHT)
            .items_center()
            .justify_center()
            .fill(fill)
            .border(1.0, border)
            .checked(current)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut TupletLens| lens.draft.pick(n));
            })
            .child(
                rune::col()
                    .items_center()
                    .gap(SPACE_4)
                    .child(mono_text(label, 13.0, 700.0, ink))
                    .child(key_cap(&n.to_string(), KeyCapColors::of(chrome))),
            )
    }

    /// Where the beat stands now, and that another tuplet goes inside.
    fn nesting(&self) -> String {
        let levels: Vec<String> = self
            .draft
            .targets()
            .beat()
            .map(|target| target.beat.duration.tuplets)
            .into_iter()
            .flat_map(|tuplets| tuplets.levels())
            .map(|tuplet: Tuplet| tuplet.to_string())
            .collect();
        if levels.is_empty() {
            "Not in a tuplet yet".to_string()
        } else {
            format!("In {}; a new one goes inside", levels.join(" › "))
        }
    }

    /// Why the song would not take the draft.
    fn refusal(&self, song: &Song) -> Option<String> {
        let mut copy = song.clone();
        self.draft
            .commands()
            .iter()
            .find_map(|command| execute(&mut copy, command).err())
            .map(|error| error.to_string())
    }
}
