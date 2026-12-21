//! Switching voice and track, and keeping the cursor on its track.

use super::{EditError, EditorSession, KeyEffect};
use crate::{CommandError, MAX_VOICES};

impl EditorSession {
    pub(super) fn switch_voice(&mut self, voice: u8) -> Result<KeyEffect, EditError> {
        let voice = u32::from(voice);
        if !(1..=MAX_VOICES).contains(&voice) {
            return Ok(KeyEffect::Nothing);
        }
        if voice > 1 && !self.document.song().voices_enabled {
            return Err(CommandError::VoicesDisabled { voice }.into());
        }
        let voice = usize::try_from(voice - 1).expect("voice index fits usize");
        if voice == self.cursor.voice {
            return Ok(KeyEffect::Nothing);
        }
        self.cursor.voice = voice;
        self.selection = None;
        self.normalize_cursor();
        Ok(KeyEffect::Cursor)
    }

    /// The same bar and string in the track before or after.
    pub(super) fn switch_track(&mut self, forward: bool) -> KeyEffect {
        let track = if forward {
            Some(self.cursor.track + 1).filter(|&track| track < self.document.song().tracks.len())
        } else {
            self.cursor.track.checked_sub(1)
        };
        let Some(track) = track else {
            return KeyEffect::Nothing;
        };
        self.cursor.track = track;
        self.selection = None;
        self.normalize_cursor();
        KeyEffect::Cursor
    }

    /// Keep the cursor on its track after tracks were added, removed or reordered; on the
    /// first track when its own is gone.
    pub(super) fn follow_track(&mut self) {
        let ids = self.document.track_ids();
        if self.tracks == ids {
            return;
        }
        let followed = self
            .tracks
            .get(self.cursor.track)
            .and_then(|own| ids.iter().position(|id| id == own));
        if followed.is_none() {
            self.selection = None;
        }
        self.cursor.track = followed.unwrap_or(0);
        self.tracks = ids.to_vec();
        // Muted frets are remembered by track number.
        self.muted.clear();
    }
}
