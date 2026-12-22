//! The one-row choosers: left and right hand fingering, dynamic and sound as tiles, and the
//! rasgueado patterns as a grid.

use rune::{El, Tx};
use tabslinger_core::{
    ChooserDraft, ChooserKind, ChooserOption, ChooserValue, Dynamic, LensDraft, LensKind,
    LensTargets, Song, beat_place, note_place,
};
use tabslinger_ui::{KeyCapColors, SPACE_4, SPACE_8, bar_button, frame_text, glyph_box, key_cap};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const TILE_HEIGHT: f32 = 66.0;
const ROW_HEIGHT: f32 = 26.0;
const GLYPH_BOX: (f32, f32) = (48.0, 22.0);
const GLYPH_EM: f32 = 22.0;
const GLYPH_BASELINE: f32 = 15.0;
const LABEL_WIDTH: f32 = 42.0;

pub struct ChooserLens {
    draft: ChooserDraft,
}

fn open(targets: LensTargets, kind: ChooserKind) -> Option<Box<dyn Lens>> {
    let draft = ChooserDraft::open(targets, kind)?;
    Some(Box::new(ChooserLens { draft }))
}

pub fn open_left_finger(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::LeftFinger)
}

pub fn open_right_finger(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::RightFinger)
}

pub fn open_rasgueado(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Rasgueado)
}

pub fn open_dynamic(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Dynamic)
}

pub fn open_octave(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Octave)
}

pub fn open_sound(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Sound)
}

pub fn open_scrape(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Scrape)
}

pub fn open_swell(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Swell)
}

pub fn open_wah(targets: LensTargets) -> Option<Box<dyn Lens>> {
    open(targets, ChooserKind::Wah)
}

impl Lens for ChooserLens {
    fn kind(&self) -> LensKind {
        match self.draft.kind() {
            ChooserKind::LeftFinger => LensKind::LeftFinger,
            ChooserKind::RightFinger => LensKind::RightFinger,
            ChooserKind::Rasgueado => LensKind::Rasgueado,
            ChooserKind::Dynamic => LensKind::Dynamic,
            ChooserKind::Sound => LensKind::Sound,
            ChooserKind::Octave => LensKind::Octave,
            ChooserKind::Scrape => LensKind::Scrape,
            ChooserKind::Swell => LensKind::Swell,
            ChooserKind::Wah => LensKind::Wah,
        }
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        match self.draft.kind() {
            ChooserKind::LeftFinger => "Left hand",
            ChooserKind::RightFinger => "Right hand",
            ChooserKind::Rasgueado => "Rasgueado",
            ChooserKind::Dynamic => "Dynamic",
            ChooserKind::Sound if self.draft.targets().selection => "Sound of the selection",
            ChooserKind::Sound => "Sound from here",
            ChooserKind::Octave => "Octave sign",
            ChooserKind::Scrape => "Pick scrape",
            ChooserKind::Swell => "Volume swell",
            ChooserKind::Wah => "Wah from here",
        }
    }

    fn cap(&self) -> &'static str {
        match self.draft.kind() {
            ChooserKind::LeftFinger => "F",
            ChooserKind::RightFinger => "⇧F",
            ChooserKind::Rasgueado => "⇧U",
            ChooserKind::Dynamic => "D",
            ChooserKind::Sound => "C",
            ChooserKind::Octave => "⇧O",
            ChooserKind::Scrape => "⇧P",
            ChooserKind::Swell => "⇧V",
            ChooserKind::Wah => "⇧W",
        }
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        let targets = self.draft.targets();
        let chosen = self.draft.chosen();
        match self.draft.kind() {
            ChooserKind::LeftFinger | ChooserKind::RightFinger => {
                (note_place(targets), chosen.name.to_lowercase())
            }
            ChooserKind::Rasgueado => (
                beat_place(targets, song),
                format!("{} {}", chosen.label, chosen.name.to_lowercase()),
            ),
            ChooserKind::Dynamic => (beat_place(targets, song), chosen.label.to_string()),
            ChooserKind::Sound => (beat_place(targets, song), chosen.label.to_lowercase()),
            ChooserKind::Octave => (beat_place(targets, song), chosen.label.to_string()),
            ChooserKind::Scrape => (beat_place(targets, song), chosen.label.to_lowercase()),
            ChooserKind::Swell => (beat_place(targets, song), chosen.label.to_lowercase()),
            ChooserKind::Wah => (beat_place(targets, song), chosen.name.to_string()),
        }
    }

    fn body(&self, context: &LensContext) -> El {
        let options = self.draft.options();
        let columns = self.draft.kind().columns();
        let rows = options.chunks(columns).enumerate().map(|(row, chunk)| {
            let tiles = chunk
                .iter()
                .enumerate()
                .map(|(at, option)| self.tile(row * columns + at, option, context));
            rune::row().w_full().gap(SPACE_4).children(tiles)
        });
        rune::col().w_full().mt(SPACE_8).gap(SPACE_4).children(rows)
    }

    fn width(&self) -> f32 {
        match self.draft.kind() {
            ChooserKind::LeftFinger | ChooserKind::RightFinger => 400.0,
            ChooserKind::Rasgueado => 470.0,
            ChooserKind::Dynamic => 500.0,
            ChooserKind::Sound => 360.0,
            ChooserKind::Octave => 420.0,
            ChooserKind::Scrape => 400.0,
            ChooserKind::Swell => 420.0,
            ChooserKind::Wah => 450.0,
        }
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        match self.draft.kind() {
            ChooserKind::LeftFinger => &[("T 1–4", "Finger"), ("← →", "Choose")],
            ChooserKind::RightFinger => &[("p i m a c", "Finger"), ("← →", "Choose")],
            ChooserKind::Rasgueado => &[("1–9 a–i", "Pattern"), ("← → ↑ ↓", "Choose")],
            ChooserKind::Dynamic => &[("1–8", "Loudness"), ("← →", "Choose")],
            ChooserKind::Sound => &[("1–3", "Sound"), ("← →", "Choose")],
            ChooserKind::Octave => &[("1–5", "Sign"), ("← →", "Choose")],
            ChooserKind::Scrape => &[("D U N", "Way"), ("← →", "Choose")],
            ChooserKind::Swell => &[("1–4", "Swell"), ("← →", "Choose")],
            ChooserKind::Wah => &[("O C X N", "Pedal"), ("← →", "Choose")],
        }
    }
}

impl ChooserLens {
    fn tile(&self, index: usize, option: &ChooserOption, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.choice() == index;
        let (fill, border, ink) = if current {
            (chrome.selected_fill, chrome.accent, chrome.accent_weak)
        } else {
            (chrome.control_fill, chrome.control_border, kit.c.text_base)
        };
        let name = format!("{} {}", option.label, option.name);
        let button = bar_button(&format!("choice-{}", option.key), &name, kit)
            .w(0.0)
            .grow(1.0)
            .fill(fill)
            .border(1.0, border)
            .checked(current)
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut ChooserLens| lens.draft.pick(index));
            });
        let cap = key_cap(&key_name(option.key), KeyCapColors::of(chrome));
        if self.draft.kind() == ChooserKind::Rasgueado {
            return button
                .h(ROW_HEIGHT)
                .items_center()
                .px(SPACE_4)
                .gap(SPACE_8)
                .child(cap)
                .child(rune::row().w(LABEL_WIDTH).shrink_by(0.0).child(frame_text(
                    option.label,
                    12.0,
                    700.0,
                    ink,
                )))
                .child(frame_text(option.name, 11.0, 400.0, kit.c.text_muted).truncate());
        }
        let face = match option.value {
            ChooserValue::Dynamic(level) => glyph_box(
                dynamic_glyph(level),
                GLYPH_BOX,
                GLYPH_EM,
                GLYPH_BASELINE,
                context.scale,
                ink,
            ),
            _ => rune::row().h(GLYPH_BOX.1).items_center().child(frame_text(
                option.label,
                17.0,
                700.0,
                ink,
            )),
        };
        let mut column = rune::col().items_center().gap(SPACE_4).child(face);
        if !matches!(option.value, ChooserValue::Dynamic(_)) {
            column = column.child(frame_text(option.name, 10.6, 400.0, kit.c.text_muted));
        }
        button
            .h(TILE_HEIGHT)
            .items_center()
            .justify_center()
            .child(column.child(cap))
    }
}

/// A chooser key as its cap shows it: the right hand's letters stay small.
fn key_name(key: char) -> String {
    match key {
        't' => "T".to_string(),
        key => key.to_string(),
    }
}

/// The SMuFL glyph of a dynamic.
fn dynamic_glyph(level: Dynamic) -> char {
    match level {
        Dynamic::Ppp => '\u{E52A}',
        Dynamic::Pp => '\u{E52B}',
        Dynamic::P => '\u{E520}',
        Dynamic::Mp => '\u{E52C}',
        Dynamic::Mf => '\u{E52D}',
        Dynamic::F => '\u{E522}',
        Dynamic::Ff => '\u{E52F}',
        Dynamic::Fff => '\u{E530}',
    }
}
