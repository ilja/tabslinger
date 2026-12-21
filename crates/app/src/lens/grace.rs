//! The grace lens: a little tab with one column for each grace note and the note they lead
//! to, and the settings of the column the cursor is in.

use rune::{El, Tx};
use tabslinger_core::{
    Fret, GraceDraft, GraceLength, GraceSlot, GraceTransition, LensDraft, LensKind, LensTargets,
    STRING_COUNT, Song, beat_place,
};
use tabslinger_ui::{
    KeyCapColors, SPACE_4, SPACE_8, SPACE_12, SPACE_16, bar_button, disabled_unless, frame_text,
    key_cap, mono_text,
};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 468.0;
/// Room for a column's length and transition above its strings.
const HEAD_HEIGHT: f32 = 15.0;
const CELL: (f32, f32) = (44.0, 15.0);
const CHIP_HEIGHT: f32 = 24.0;
const CHIP_RADIUS: f32 = 5.0;
const LABEL_WIDTH: f32 = 64.0;

const LENGTHS: [(GraceLength, &str); 3] = [
    (GraceLength::Sixteenth, "1/16"),
    (GraceLength::ThirtySecond, "1/32"),
    (GraceLength::SixtyFourth, "1/64"),
];

const TRANSITIONS: [(GraceTransition, &str, &str); 3] = [
    (GraceTransition::Legato, "H", "Hammer / pull"),
    (GraceTransition::Slide, "S", "Slide"),
    (GraceTransition::Bend, "B", "Bend"),
];

pub struct GraceLens {
    draft: GraceDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = GraceDraft::open(targets)?;
    Some(Box::new(GraceLens { draft }))
}

impl Lens for GraceLens {
    fn kind(&self) -> LensKind {
        LensKind::Grace
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Grace notes"
    }

    fn cap(&self) -> &'static str {
        "G"
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        let count = self.draft.notes().len();
        let notes = match count {
            0 => "type a fret".to_string(),
            1 => "1 note".to_string(),
            _ => format!("{count} notes"),
        };
        (beat_place(self.draft.targets(), song), notes)
    }

    fn body(&self, context: &LensContext) -> El {
        let slots = self
            .draft
            .slots()
            .iter()
            .enumerate()
            .map(|(index, slot)| self.column(index, *slot, context));
        let add = self.add_button(context);
        let tab = rune::row()
            .key("grace-tab")
            .items_end()
            .child(self.string_names(context))
            .children(slots)
            .child(add)
            .child(self.target_column(context));
        rune::col()
            .w_full()
            .mt(SPACE_8)
            .gap(SPACE_8)
            .child(tab)
            .child(self.transitions(context))
            .child(self.lengths(context))
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("0–9", "Fret"),
            ("↑ ↓", "String"),
            ("← →", "Note"),
            ("H S B", "Into next"),
            ("[ ]", "Length"),
            ("O", "On beat"),
            ("⌫", "Delete note"),
        ]
    }
}

/// A cell of the little tab: the string's line with what is written on it.
fn cell(context: &LensContext, content: Option<El>) -> El {
    let line = rune::el()
        .h(1.0)
        .w(CELL.0)
        .fill(context.kit.c.border_base)
        .pin(Some(0.0), Some((CELL.1 / 2.0).floor()), None, None);
    let mut cell = rune::row().size(CELL.0, CELL.1).center().child(line);
    if let Some(content) = content {
        cell = cell.child(content);
    }
    cell
}

fn fret_text(fret: Fret) -> String {
    match fret {
        Fret::Number(fret) => fret.to_string(),
        Fret::Muted => "x".to_string(),
    }
}

impl GraceLens {
    fn string_names(&self, context: &LensContext) -> El {
        let LensContext { kit, .. } = *context;
        let names = (1..=STRING_COUNT).map(|string| {
            rune::row().h(CELL.1).items_center().child(mono_text(
                string.to_string(),
                9.5,
                400.0,
                kit.c.text_muted,
            ))
        });
        rune::col().pr(SPACE_4).children(names)
    }

    fn column(&self, index: usize, slot: GraceSlot, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let selected = self.draft.selected() == index;
        let length = LENGTHS
            .into_iter()
            .find(|(length, _)| *length == slot.length)
            .map_or("", |(_, name)| name);
        let transition = TRANSITIONS
            .into_iter()
            .find(|(transition, ..)| Some(*transition) == slot.transition)
            .map_or("", |(_, key, _)| key);
        let head = rune::row().h(HEAD_HEIGHT).center().child(mono_text(
            if transition.is_empty() {
                length.to_string()
            } else {
                format!("{length} {transition}")
            },
            8.5,
            400.0,
            kit.c.text_muted,
        ));
        let cells = (1..=STRING_COUNT).map(|string| {
            let here = slot.string.get() == string;
            let content = here.then(|| {
                let (fill, ink) = if selected {
                    (chrome.accent, chrome.accent_ink)
                } else {
                    (chrome.control_fill, kit.c.text_base)
                };
                let text = slot.fret.map_or_else(|| " ".to_string(), fret_text);
                rune::row()
                    .size(CELL.0 - SPACE_12, CELL.1)
                    .center()
                    .radius(3.0)
                    .fill(fill)
                    .child(mono_text(text, 10.5, 700.0, ink))
            });
            cell(context, content)
                .key(format!("grace-cell-{index}-{string}"))
                .role("button")
                .label(format!("Grace note {} on string {string}", index + 1))
                .on_press(move |s: &mut AppState, _: &mut Tx| {
                    s.change_lens(|lens: &mut GraceLens| lens.draft.select(index, string));
                })
        });
        rune::col().child(head).children(cells)
    }

    /// Adds a note after a written one.
    fn add_button(&self, context: &LensContext) -> El {
        let LensContext { kit, .. } = *context;
        let written = self
            .draft
            .slots()
            .last()
            .is_some_and(|slot| slot.fret.is_some());
        let button = bar_button("grace-add", "Add a grace note", kit)
            .size(CELL.0 - SPACE_16, CELL.1 * f32::from(STRING_COUNT))
            .mx(SPACE_4)
            .center()
            .child(frame_text("+", 15.0, 400.0, kit.c.text_muted))
            .on_press(|s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut GraceLens| lens.draft.add_slot());
            });
        disabled_unless(button, written)
    }

    /// The beat's own notes, which the chain leads to.
    fn target_column(&self, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let notes: Vec<_> = self
            .draft
            .targets()
            .beat()
            .map(|target| target.beat.content.notes().collect())
            .unwrap_or_default();
        let head = rune::row().h(HEAD_HEIGHT).center().child(mono_text(
            "beat",
            8.5,
            400.0,
            kit.c.text_muted,
        ));
        let cells = (1..=STRING_COUNT).map(|string| {
            let fret = notes.iter().find(|note| note.string == string);
            let content = fret.map(|note| {
                mono_text(fret_text(note.fret), 10.5, 700.0, chrome.accent_text)
                    .px(SPACE_4)
                    .fill(chrome.panel)
            });
            cell(context, content)
        });
        rune::col()
            .key("grace-target")
            .ml(SPACE_8)
            .border_sides([0.0, 0.0, 0.0, 1.0], chrome.strong_border)
            .child(head)
            .children(cells)
    }

    fn chip(&self, key: &str, name: &str, on: bool, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let (fill, border) = if on {
            (chrome.selected_fill, chrome.accent)
        } else {
            (chrome.control_fill, chrome.control_border)
        };
        bar_button(key, name, kit)
            .h(CHIP_HEIGHT)
            .px(SPACE_8)
            .gap(SPACE_4)
            .items_center()
            .radius(CHIP_RADIUS)
            .fill(fill)
            .border(1.0, border)
            .checked(on)
    }

    fn row(&self, label: &str, context: &LensContext) -> El {
        rune::row().w_full().gap(SPACE_4).items_center().child(
            rune::row().w(LABEL_WIDTH).shrink_by(0.0).child(frame_text(
                label,
                11.0,
                400.0,
                context.kit.c.text_muted,
            )),
        )
    }

    fn transitions(&self, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.current().transition;
        let chips = TRANSITIONS.map(|(transition, key, name)| {
            self.chip(
                &format!("grace-{key}"),
                name,
                current == Some(transition),
                context,
            )
            .child(frame_text(name, 11.5, 400.0, kit.c.text_base))
            .child(key_cap(key, KeyCapColors::of(chrome)))
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut GraceLens| lens.draft.set_transition(transition));
            })
        });
        self.row("Into next", context).children(chips)
    }

    fn lengths(&self, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.current().length;
        let chips = LENGTHS.map(|(length, name)| {
            self.chip(
                &format!("grace-length-{}", name.replace('/', "-")),
                name,
                current == length,
                context,
            )
            .child(mono_text(name, 11.0, 500.0, kit.c.text_base))
            .on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut GraceLens| lens.draft.set_length(length));
            })
        });
        let on_beat = self
            .chip(
                "grace-on-beat",
                "On the beat",
                self.draft.on_beat(),
                context,
            )
            .child(frame_text("On the beat", 11.5, 400.0, kit.c.text_base))
            .child(key_cap("O", KeyCapColors::of(chrome)))
            .on_press(|s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut GraceLens| lens.draft.toggle_on_beat());
            });
        self.row("Length", context)
            .children(chips)
            .child(rune::el().w(SPACE_12))
            .child(on_beat)
    }
}
