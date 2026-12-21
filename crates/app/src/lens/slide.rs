//! The slide lens: one row of six slides, each with a picture.

use rune::{Color, El, LineCap, Path, Shape, Tx};
use tabslinger_core::{
    LensDraft, LensKind, LensTargets, SlideChoice, SlideDraft, Song, note_place,
};
use tabslinger_ui::{
    KeyCapColors, SPACE_4, SPACE_8, bar_button, disabled_unless, frame_text, key_cap,
};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 560.0;
const TILE_HEIGHT: f32 = 66.0;
const PICTURE: (f32, f32) = (40.0, 22.0);
const NOTE_RADIUS: f32 = 3.0;

pub struct SlideLens {
    draft: SlideDraft,
}

pub fn open(targets: LensTargets) -> Option<Box<dyn Lens>> {
    let draft = SlideDraft::open(targets)?;
    Some(Box::new(SlideLens { draft }))
}

impl Lens for SlideLens {
    fn kind(&self) -> LensKind {
        LensKind::Slide
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        "Slide"
    }

    fn cap(&self) -> &'static str {
        "S"
    }

    fn subtitle(&self, _: &Song) -> (String, String) {
        let targets = self.draft.targets();
        let choice = self.draft.choice().name().to_lowercase();
        (note_place(targets), choice)
    }

    fn body(&self, context: &LensContext) -> El {
        let tiles = SlideChoice::ALL
            .into_iter()
            .zip(1..)
            .map(|(choice, number)| self.tile(choice, number, context));
        let reason = SlideChoice::ALL
            .into_iter()
            .find_map(|choice| self.draft.blocked(choice));
        let mut body = rune::col()
            .w_full()
            .mt(SPACE_8)
            .gap(SPACE_4)
            .child(rune::row().w_full().gap(SPACE_4).children(tiles));
        if let Some(reason) = reason {
            let text = format!("{reason}: Shift and Legato need one.");
            body = body.child(frame_text(text, 10.6, 400.0, context.kit.c.text_muted));
        }
        body
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("1–6", "Slide type"), ("S", "Next type")]
    }
}

impl SlideLens {
    fn tile(&self, choice: SlideChoice, number: u8, context: &LensContext) -> El {
        let LensContext { kit, chrome, .. } = *context;
        let current = self.draft.choice() == choice;
        let blocked = self.draft.blocked(choice);
        let (fill, border, ink) = if current {
            (chrome.selected_fill, chrome.accent, chrome.accent_weak)
        } else {
            (chrome.control_fill, chrome.control_border, kit.c.text_base)
        };
        let button = bar_button(&format!("slide-{number}"), choice.name(), kit)
            .w(0.0)
            .grow(1.0)
            .h(TILE_HEIGHT)
            .items_center()
            .justify_center()
            .fill(fill)
            .border(1.0, border)
            .checked(current)
            .child(
                rune::col()
                    .items_center()
                    .gap(SPACE_4)
                    .child(rune::canvas(picture(choice, ink)).size(PICTURE.0, PICTURE.1))
                    .child(frame_text(choice.name(), 11.0, 500.0, ink))
                    .child(key_cap(&number.to_string(), KeyCapColors::of(chrome))),
            );
        match blocked {
            Some(reason) => disabled_unless(button, false).help(reason),
            None => button.on_press(move |s: &mut AppState, _: &mut Tx| {
                s.change_lens(|lens: &mut SlideLens| lens.draft.pick(choice));
            }),
        }
    }
}

/// Note heads and the line of the slide between or beside them.
fn picture(choice: SlideChoice, color: Color) -> Shape {
    let (width, height) = PICTURE;
    let (low, high) = (height - NOTE_RADIUS - 2.0, NOTE_RADIUS + 2.0);
    let (left, right) = (NOTE_RADIUS + 1.0, width - NOTE_RADIUS - 1.0);
    let middle = width / 2.0;
    let head = |shape: Shape, x: f32, y: f32| {
        let rect = [
            x - NOTE_RADIUS,
            y - NOTE_RADIUS,
            NOTE_RADIUS * 2.0,
            NOTE_RADIUS * 2.0,
        ];
        shape.rounded_rect(rect, NOTE_RADIUS, color)
    };
    let line = |shape: Shape, from: [f32; 2], to: [f32; 2]| {
        shape.line(from, to, 1.4, LineCap::Round, color)
    };
    let gap = NOTE_RADIUS + 3.0;
    match choice {
        SlideChoice::Shift | SlideChoice::Legato => {
            let shape = head(head(Shape::new(), left, low), right, high);
            let shape = line(shape, [left + gap, low - 3.0], [right - gap, high + 3.0]);
            if choice == SlideChoice::Shift {
                return shape;
            }
            let arc = Path::new()
                .move_to([left, low - gap])
                .quad_to([middle - 6.0, -3.0], [right - gap, high - 1.0]);
            shape.stroke_path(&arc, 1.1, LineCap::Round, color)
        }
        SlideChoice::InBelow => {
            let shape = head(Shape::new(), middle + 6.0, height / 2.0);
            line(
                shape,
                [middle - 12.0, low],
                [middle - 1.0, height / 2.0 + 2.0],
            )
        }
        SlideChoice::InAbove => {
            let shape = head(Shape::new(), middle + 6.0, height / 2.0);
            line(
                shape,
                [middle - 12.0, high],
                [middle - 1.0, height / 2.0 - 2.0],
            )
        }
        SlideChoice::OutDown => {
            let shape = head(Shape::new(), middle - 6.0, height / 2.0);
            line(
                shape,
                [middle + 1.0, height / 2.0 + 2.0],
                [middle + 12.0, low],
            )
        }
        SlideChoice::OutUp => {
            let shape = head(Shape::new(), middle - 6.0, height / 2.0);
            line(
                shape,
                [middle + 1.0, height / 2.0 - 2.0],
                [middle + 12.0, high],
            )
        }
    }
}
