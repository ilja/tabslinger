//! The chord name and text lenses: one field for the words above a beat.

use rune::{El, Key, KeyEvent, Tx};
use rune_kit::TextInput;
use tabslinger_core::{
    LensDraft, LensKind, LensTargets, MarkText, Song, TextDraft, TextKind, shown_beat_place,
};
use tabslinger_ui::{SPACE_4, SPACE_8, frame_text};

use crate::app_state::AppState;
use crate::lens::{Lens, LensContext};

const WIDTH: f32 = 340.0;

pub struct TextLens {
    draft: TextDraft,
}

pub fn open(targets: LensTargets, kind: TextKind) -> Option<Box<dyn Lens>> {
    let draft = TextDraft::open(targets, kind)?;
    Some(Box::new(TextLens { draft }))
}

impl Lens for TextLens {
    fn kind(&self) -> LensKind {
        match self.draft.kind() {
            TextKind::ChordName => LensKind::ChordName,
            TextKind::Text => LensKind::Text,
        }
    }

    fn draft(&self) -> &dyn LensDraft {
        &self.draft
    }

    fn draft_mut(&mut self) -> &mut dyn LensDraft {
        &mut self.draft
    }

    fn title(&self) -> &'static str {
        self.draft.label()
    }

    fn cap(&self) -> &'static str {
        ""
    }

    fn field_text(&self) -> Option<&str> {
        Some(self.draft.text())
    }

    fn subtitle(&self, song: &Song) -> (String, String) {
        let value = self.draft.value();
        let shown = value.as_ref().map_or("none", |text| text.as_str());
        (
            shown_beat_place(self.draft.targets(), song),
            shown.to_string(),
        )
    }

    fn body(&self, context: &LensContext) -> El {
        let LensContext { kit, field, .. } = *context;
        let (label, placeholder) = match self.draft.kind() {
            TextKind::ChordName => ("Chord name", "Am7"),
            TextKind::Text => ("Text", "let it breathe"),
        };
        let input = TextInput::new(field)
            .label(label)
            .placeholder(placeholder)
            .width(None)
            .select_all_on_focus(true)
            .on_edit(|s: &mut AppState| &mut s.lens_field)
            .on_change(|s: &mut AppState, _: &mut Tx| {
                let text = s.lens_field.text.clone();
                s.change_lens(|lens: &mut TextLens| lens.draft.set_text(&text));
            })
            // The field would keep Escape and Enter to itself.
            .on_key_preview(|s: &mut AppState, event: &KeyEvent, tx: &mut Tx| {
                matches!(event.key, Key::Escape | Key::Enter) && crate::lens::on_key(s, event, tx)
            })
            .autofocus()
            .build(kit)
            .key("lens-field");
        let count = self.draft.text().trim().chars().count();
        let (note, color) = if count > MarkText::MAX_CHARS {
            (
                format!("Only the first {} characters are kept", MarkText::MAX_CHARS),
                kit.c.danger.fg,
            )
        } else {
            (
                format!("{count} of {} characters", MarkText::MAX_CHARS),
                kit.c.text_muted,
            )
        };
        rune::col()
            .w_full()
            .mt(SPACE_8)
            .gap(SPACE_4)
            .child(input)
            .child(frame_text(note, 10.6, 400.0, color))
    }

    fn width(&self) -> f32 {
        WIDTH
    }

    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        &[("A–Z", "Type")]
    }
}
