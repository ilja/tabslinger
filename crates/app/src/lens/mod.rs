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
//! lens changes its draft through [`AppState::change_lens`]. A text field in a lens types
//! into itself and Enter and Escape still reach the frame; a field with `on_submit` takes
//! Enter, and should call `finish_lens` there.

mod curve;
mod curve_plot;
mod frame;
mod harmonic;
mod keys;
mod slide;
#[cfg(test)]
mod tests;

use std::any::Any;

use rune::El;
use rune_kit::Kit;
use tabslinger_core::{
    Author, Command, DocumentId, EditorKey, LensDraft, LensKind, LensTargets, Revision, Song,
    StepError, technique_status,
};
use tabslinger_ui::ChromeColors;

use crate::app_state::AppState;

pub use curve::CurveLens;
pub use frame::lens_overlay;
pub use harmonic::HarmonicLens;
pub use keys::on_key;

/// What a lens draws with.
pub struct LensContext<'a> {
    pub kit: &'a Kit,
    pub chrome: &'a ChromeColors,
    pub song: &'a Song,
}

/// One lens: its draft and how it shows.
pub trait Lens: Any {
    fn kind(&self) -> LensKind;

    fn draft(&self) -> &dyn LensDraft;

    fn draft_mut(&mut self) -> &mut dyn LensDraft;

    fn title(&self) -> &'static str;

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

/// The lens that `kind` opens; None when there is none yet.
fn opener(kind: LensKind) -> Option<Opener> {
    match kind {
        LensKind::Slide => Some(slide::open),
        LensKind::Bend => Some(curve::open_bend),
        LensKind::Whammy => Some(curve::open_whammy),
        LensKind::Harmonic => Some(harmonic::open),
        _ => None,
    }
}

/// What the status bar calls the technique of a lens that does not exist yet.
fn technique_name(kind: LensKind) -> &'static str {
    match kind {
        LensKind::Slide => "Slide",
        LensKind::Bend => "Bend",
        LensKind::Whammy => "Whammy bar",
        LensKind::Grace => "Grace notes",
        LensKind::Harmonic => "Harmonic",
        LensKind::Rasgueado => "Rasgueado",
        LensKind::LeftFinger => "Left hand fingering",
        LensKind::RightFinger => "Right hand fingering",
        LensKind::Dynamic => "Dynamic",
        LensKind::Tuplet => "Tuplet",
        LensKind::ChordName => "Chord name",
        LensKind::Text => "Text",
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
        let Some(open) = opener(kind) else {
            return Err(format!("{} is not available yet", technique_name(kind)));
        };
        let targets = LensTargets::of(self.open.session());
        if let Some(reason) = technique_status(EditorKey::Lens(kind), &targets).blocked {
            return Err(reason.to_string());
        }
        let lens = open(targets.clone()).ok_or("Nothing to edit here")?;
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
        let Some(open) = self.lens.take() else {
            return Ok(());
        };
        let draft = open.lens.draft();
        let result = self.commit(draft.label(), &draft.commands());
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

    /// Keep the lens true to a song that changed under it: close it when its note is gone,
    /// else start an untouched draft again from the song.
    pub(crate) fn follow_lens(&mut self) {
        let now = (self.open.id(), self.open.document().revision());
        let Some(open) = self.lens.as_mut().filter(|open| open.seen != now) else {
            return;
        };
        let targets = (open.seen.0 == now.0)
            .then(|| open.targets.reread(self.open.document().song()))
            .flatten();
        let Some(targets) = targets else {
            self.lens = None;
            return;
        };
        open.seen = now;
        open.targets = targets.clone();
        if open.lens.draft().edited() {
            open.lens.draft_mut().retarget(targets);
            return;
        }
        match opener(open.lens.kind()).and_then(|reopen| reopen(targets)) {
            Some(lens) => open.lens = lens,
            None => self.lens = None,
        }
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
