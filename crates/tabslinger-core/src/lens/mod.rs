//! The drafts behind the lenses: what a lens edits, before it is applied to the song.
//!
//! A draft is a plain value. Keys change it, and [`LensDraft::commands`] says what would put
//! it into the song. The shell draws those commands on a copy of the song while the lens is
//! open, and applies them as one history step when it closes.

mod arpeggio_draft;
mod availability;
mod barre_draft;
mod chooser_draft;
mod curve_draft;
mod curve_lens;
mod grace_draft;
mod harmonic_draft;
mod rake_draft;
mod slide_draft;
mod targets;
#[cfg(test)]
mod test_song;
mod text;
mod text_draft;
mod tuplet_draft;

pub use arpeggio_draft::ArpeggioDraft;
pub use availability::{TechniqueStatus, technique_status};
pub use barre_draft::BarreDraft;
pub use chooser_draft::{ChooserDraft, ChooserKind, ChooserOption, ChooserValue};
pub use curve_draft::{CurveDraft, CurveSegment, SegmentKind};
pub use curve_lens::{CurveLensDraft, CurvePreset, CurveTab};
pub use grace_draft::{GraceDraft, GraceSlot};
pub use harmonic_draft::{HarmonicDraft, HarmonicKind};
pub use rake_draft::RakeDraft;
pub use slide_draft::{SlideChoice, SlideDraft};
pub use targets::{LensTargets, TargetBeat, TargetNote};
pub use text::{TimeAxis, beat_place, curve_path, note_place, pitch_label, shown_beat_place};
pub use text_draft::{TextDraft, TextKind};
pub use tuplet_draft::{TUPLET_PRESETS, TupletDraft};

use crate::{Command, Song, execute};

/// A key as a lens understands it. Enter, Escape and the lens's own key belong to the frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LensKey {
    Left,
    Right,
    Up,
    Down,
    ShiftLeft,
    ShiftRight,
    Tab,
    BackTab,
    /// Delete or Backspace.
    Delete,
    /// A typed character, lower case.
    Char(char),
}

/// `song` as the lens shows it: with the draft's commands run on a copy.
pub fn draft_song(song: &Song, commands: &[Command]) -> Song {
    let mut copy = song.clone();
    for command in commands {
        // A command the song no longer takes is left out, as applying would refuse it.
        let _ = execute(&mut copy, command);
    }
    copy
}

/// What a lens has in hand until it is applied.
pub trait LensDraft {
    /// The edit's name in the history, such as "Bend".
    fn label(&self) -> &'static str;

    /// Change the draft as `key` asks; false when the key means nothing to this draft.
    fn press(&mut self, key: LensKey) -> bool;

    /// What puts the draft into the song; empty when it would change nothing.
    fn commands(&self) -> Vec<Command>;

    /// What goes into the song when the user leaves the lens without asking for it.
    fn commands_on_leaving(&self) -> Vec<Command> {
        self.commands()
    }

    /// What takes the technique off the song; empty when the song does not have it.
    fn removal(&self) -> Vec<Command>;

    /// True once the user changed the draft.
    fn edited(&self) -> bool;

    /// True for a draft nobody touched of a technique the song does not have: only Enter and
    /// the lens's own key put its default in.
    fn untouched_new(&self) -> bool {
        !self.edited() && self.removal().is_empty()
    }

    /// The same notes and beats after the song changed under the lens.
    fn retarget(&mut self, targets: LensTargets);
}
