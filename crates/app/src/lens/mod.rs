//! Lenses: the small editors that open next to the cursor note.
//!
//! A lens is a draft from `tabslinger_core` with the controls that change it. While it is
//! open the score shows the song with the draft's commands run on a copy; the document, its
//! history, saving and the agent only ever see the song itself. Applying runs the commands as
//! one history step.
//!
//! To add a lens:
//! 1. In `tabslinger-core/src/lens/`, a draft that implements `LensDraft`: what keys do to
//!    it and which commands it makes.
//! 2. Here, one file with a type that implements [`Lens`] and an `open` function.
//! 3. Its `mod` line and one arm in [`opener`].
//!
//! The frame does the rest: title, close and remove buttons, the place beside the note,
//! Enter, Escape and the lens's own key, apply and cancel, and the status bar. A control in a
//! lens changes its draft through [`AppState::change_lens`]. A text field in a lens edits
//! `AppState::lens_field` and takes the typing; it has to hand Enter and Escape to
//! [`on_key`] itself.

mod arpeggio;
mod barre;
mod chooser;
mod curve;
mod curve_plot;
#[cfg(test)]
mod follow_tests;
mod frame;
mod grace;
mod harmonic;
mod keys;
mod rake;
mod slide;
#[cfg(test)]
mod sound_tests;
#[cfg(test)]
mod technique_tests;
#[cfg(test)]
mod tests;
mod text;
mod tuplet;

use std::any::Any;

use rune::{El, TextEdit};
use rune_kit::Kit;
use tabslinger_core::{
    Author, Command, DocumentId, EditorKey, LensDraft, LensKey, LensKind, LensTargets, Revision,
    Song, StepError, TextKind, technique_status,
};
use tabslinger_ui::ChromeColors;

use crate::app_state::AppState;

pub use curve::CurveLens;
pub use frame::lens_overlay;
pub use keys::on_key;

/// What a lens draws with.
pub struct LensContext<'a> {
    pub kit: &'a Kit,
    pub chrome: &'a ChromeColors,
    pub song: &'a Song,
    /// The text of the lens's field, when it has one.
    pub field: &'a TextEdit,
    pub scale: f32,
}

/// One lens: its draft and how it shows.
pub trait Lens: Any {
    fn kind(&self) -> LensKind;

    fn draft(&self) -> &dyn LensDraft;

    fn draft_mut(&mut self) -> &mut dyn LensDraft;

    fn title(&self) -> &'static str;

    /// What the lens's text field starts with; None without a field.
    fn field_text(&self) -> Option<&str> {
        None
    }

    /// The name of the key that opens the lens, such as "B" or "⇧F"; empty without one.
    fn cap(&self) -> &'static str;

    /// The line after the title: where the lens works, and what the draft makes of it.
    fn subtitle(&self, song: &Song) -> (String, String);

    /// Controls in the title row, before the remove and close buttons.
    fn header(&self, _context: &LensContext) -> Option<El> {
        None
    }

    /// Everything below the title row.
    fn body(&self, context: &LensContext) -> El;

    fn width(&self) -> f32;

    /// The status bar's key hints, before Enter and Esc.
    fn hints(&self) -> &'static [(&'static str, &'static str)];
}

type Opener = fn(LensTargets) -> Option<Box<dyn Lens>>;

/// The lens that `kind` opens.
fn opener(kind: LensKind) -> Opener {
    match kind {
        LensKind::Slide => slide::open,
        LensKind::Bend => curve::open_bend,
        LensKind::Whammy => curve::open_whammy,
        LensKind::Grace => grace::open,
        LensKind::Harmonic => harmonic::open,
        LensKind::Rasgueado => chooser::open_rasgueado,
        LensKind::Rake => rake::open,
        LensKind::Arpeggio => arpeggio::open,
        LensKind::Scrape => chooser::open_scrape,
        LensKind::Swell => chooser::open_swell,
        LensKind::Wah => chooser::open_wah,
        LensKind::LeftFinger => chooser::open_left_finger,
        LensKind::RightFinger => chooser::open_right_finger,
        LensKind::Dynamic => chooser::open_dynamic,
        LensKind::Sound => chooser::open_sound,
        LensKind::Barre => barre::open,
        LensKind::Octave => chooser::open_octave,
        LensKind::Tuplet => tuplet::open,
        LensKind::ChordName => |targets| text::open(targets, TextKind::ChordName),
        LensKind::Text => |targets| text::open(targets, TextKind::Text),
    }
}

/// The lens on screen and what it was opened on.
pub struct OpenLens {
    pub lens: Box<dyn Lens>,
    targets: LensTargets,
    /// The document and revision that `targets` were read from.
    seen: (DocumentId, Revision),
}

impl AppState {
    /// Open the lens of `kind` on the cursor note or the selection; the error says why not.
    pub fn open_lens(&mut self, kind: LensKind) -> Result<(), String> {
        let targets = LensTargets::of(self.open.session());
        if let Some(reason) = technique_status(EditorKey::Lens(kind), &targets).blocked {
            return Err(reason.to_string());
        }
        let lens = opener(kind)(targets.clone()).ok_or("Nothing to edit here")?;
        self.fill_field(lens.field_text());
        self.lens = Some(OpenLens {
            lens,
            targets,
            seen: (self.open.id(), self.open.document().revision()),
        });
        self.refresh_score();
        Ok(())
    }

    /// The kind of the open lens.
    pub fn lens_kind(&self) -> Option<LensKind> {
        self.lens.as_ref().map(|open| open.lens.kind())
    }

    /// Put the draft in the song as one step and close the lens.
    pub fn apply_lens(&mut self) -> Result<(), StepError> {
        self.close_applying(|draft| draft.commands())
    }

    /// Close the lens because the user went elsewhere: an untouched new draft is dropped.
    pub fn leave_lens(&mut self) -> Result<(), StepError> {
        let untouched_new = self
            .lens
            .as_ref()
            .is_some_and(|open| open.lens.draft().untouched_new());
        if untouched_new {
            self.cancel_lens();
            return Ok(());
        }
        self.close_applying(|draft| draft.commands_on_leaving())
    }

    fn close_applying(
        &mut self,
        commands: impl FnOnce(&dyn LensDraft) -> Vec<Command>,
    ) -> Result<(), StepError> {
        let Some(open) = self.lens.take() else {
            return Ok(());
        };
        let draft = open.lens.draft();
        let result = self.commit(draft.label(), &commands(draft));
        self.refresh_score();
        result
    }

    /// Close the lens and leave the song as it is.
    pub fn cancel_lens(&mut self) {
        if self.lens.take().is_some() {
            self.refresh_score();
        }
    }

    /// Take the lens's technique off the song and close the lens.
    pub fn remove_in_lens(&mut self) -> Result<(), StepError> {
        let Some(open) = self.lens.take() else {
            return Ok(());
        };
        let draft = open.lens.draft();
        let label = format!("Remove {}", draft.label().to_lowercase());
        let result = self.commit(&label, &draft.removal());
        self.refresh_score();
        result
    }

    /// Run `change` on the open lens, when it is an `L`, and show the new draft.
    pub fn change_lens<L: Lens>(&mut self, change: impl FnOnce(&mut L)) {
        let lens = self.lens.as_mut().and_then(|open| {
            let lens: &mut dyn Any = open.lens.as_mut();
            lens.downcast_mut::<L>()
        });
        if let Some(lens) = lens {
            change(lens);
            self.refresh_score();
        }
    }

    /// Give the open lens's draft a key and show what it makes of it.
    pub fn press_in_open_lens(&mut self, key: LensKey) -> bool {
        let used = self
            .lens
            .as_mut()
            .is_some_and(|open| open.lens.draft_mut().press(key));
        if used {
            self.refresh_score();
        }
        used
    }

    /// Keep the lens true to a song that changed under it: follow its note, close it when
    /// that is gone, else start an untouched draft again from the song.
    pub(crate) fn follow_lens(&mut self) {
        let now = (self.open.id(), self.open.document().revision());
        let Some(open) = self.lens.as_mut().filter(|open| open.seen != now) else {
            return;
        };
        if open.seen.0 != now.0 {
            self.lens = None;
            return;
        }
        let Some(targets) = open.targets.reread(self.open.document()) else {
            self.close_lost_lens();
            return;
        };
        open.seen = now;
        open.targets = targets.clone();
        if open.lens.draft().edited() {
            open.lens.draft_mut().retarget(targets);
            return;
        }
        let Some(lens) = opener(open.lens.kind())(targets) else {
            self.close_lost_lens();
            return;
        };
        let text = lens.field_text().map(str::to_string);
        open.lens = lens;
        self.fill_field(text.as_deref());
    }

    fn close_lost_lens(&mut self) {
        self.lens = None;
        self.report_until_a_key("The lens closed: what it was editing is gone.".into());
    }

    /// Give a lens with a field its text, selected, and the keyboard.
    fn fill_field(&mut self, text: Option<&str>) {
        let Some(text) = text else {
            return;
        };
        let mut field = TextEdit::new(text);
        field.focus = field.text.len();
        field.focused = true;
        self.lens_field = field;
    }

    /// The commands of the open draft, which the score shows.
    pub(crate) fn draft_commands(&self) -> Vec<Command> {
        self.lens
            .as_ref()
            .map_or_else(Vec::new, |open| open.lens.draft().commands())
    }

    fn commit(&mut self, label: &str, commands: &[Command]) -> Result<(), StepError> {
        if commands.is_empty() {
            return Ok(());
        }
        self.open
            .session_mut()
            .edit_document(|document| document.apply_all(Author::User, label, commands))
            .map(drop)
    }
}
