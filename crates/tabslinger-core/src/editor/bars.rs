//! Adding, removing and clearing whole bars, and shifting time within one.

use super::{Cursor, EditError, EditorSession, KeyEffect};
use crate::{
    Author, ClearRange, Command, DeleteBars, DeleteTime, Fraction, InsertBars, InsertTime,
};

impl EditorSession {
    /// Right from the end of the last bar: a new empty bar, unless that bar is empty.
    pub(super) fn append_bar(&mut self) -> Result<KeyEffect, EditError> {
        let has_beats = self
            .bar()
            .and_then(|bar| bar.voices.get(self.cursor.voice))
            .is_some_and(|voice| !voice.beats.is_empty());
        if !has_beats {
            return Ok(KeyEffect::Nothing);
        }
        self.insert_bar_at(self.bar_count(), "Add bar")
    }

    /// An empty bar before the first selected bar, or the cursor's, and the cursor on it.
    pub(super) fn insert_bar_before(&mut self) -> Result<KeyEffect, EditError> {
        let (first, _) = self.marked_bars();
        self.insert_bar_at(first, "Insert bar")
    }

    pub(super) fn insert_bar_after(&mut self) -> Result<KeyEffect, EditError> {
        let (_, last) = self.marked_bars();
        self.insert_bar_at(last + 1, "Insert bar")
    }

    /// Delete the selected bars, or the cursor's, on every track.
    pub(super) fn delete_bar(&mut self) -> Result<KeyEffect, EditError> {
        if self.bar_count() <= 1 {
            return Ok(KeyEffect::Nothing);
        }
        let (first, last) = self.marked_bars();
        let command = Command::DeleteBars(DeleteBars {
            bar: number(first),
            count: u32::try_from(last - first + 1).expect("bar count fits u32"),
        });
        let label = counted("Delete", last - first + 1);
        self.change_bars(first, &label, &[command])
    }

    /// Empty the cursor's voice in the selected bars, or the cursor's bar.
    pub(super) fn clear_bar(&mut self) -> Result<KeyEffect, EditError> {
        let (first, last) = self.marked_bars();
        let Cursor { track, voice, .. } = self.cursor;
        let empty = self.document.song().tracks[track].bars[first..=last]
            .iter()
            .all(|bar| bar.voices.get(voice).is_none_or(|v| v.beats.is_empty()));
        if empty {
            return Ok(KeyEffect::Nothing);
        }
        let command = Command::ClearRange(ClearRange {
            track: number(track),
            voice: number(voice),
            first_bar: number(first),
            last_bar: number(last),
        });
        let label = counted("Clear", last - first + 1);
        self.change_bars(first, &label, &[command])
    }

    /// A rest of the current note length before the cursor's beat; later beats move right.
    pub(super) fn insert_time(&mut self) -> Result<KeyEffect, EditError> {
        if self.beat_index().is_none() {
            return Ok(KeyEffect::Nothing);
        }
        let command = Command::InsertTime(InsertTime {
            at: self.cursor.beat_position(),
            length: self.value.duration()?.length(),
        });
        self.apply_edit("Insert time", &command)
    }

    /// Cut the cursor's beat out of its bar; later beats move left.
    pub(super) fn delete_time(&mut self) -> Result<KeyEffect, EditError> {
        let Some(length) = self.current_beat().map(|beat| beat.duration.length()) else {
            return Ok(KeyEffect::Nothing);
        };
        let command = Command::DeleteTime(DeleteTime {
            at: self.cursor.beat_position(),
            length,
        });
        self.apply_edit("Delete time", &command)
    }

    /// The first and last bar the selection touches, else the cursor's, from 0.
    fn marked_bars(&self) -> (usize, usize) {
        self.selection
            .map_or((self.cursor.bar, self.cursor.bar), |selection| {
                let (first, last) = selection.range();
                (first.bar, last.bar)
            })
    }

    fn bar_count(&self) -> usize {
        self.document.song().bars.len()
    }

    fn insert_bar_at(&mut self, index: usize, label: &str) -> Result<KeyEffect, EditError> {
        let command = Command::InsertBars(InsertBars {
            bar: number(index),
            count: 1,
        });
        self.change_bars(index, label, &[command])
    }

    /// Run a bar command as one step and put the cursor at the start of bar `bar`.
    fn change_bars(
        &mut self,
        bar: usize,
        label: &str,
        commands: &[Command],
    ) -> Result<KeyEffect, EditError> {
        let outcome = self.document.apply_all(Author::User, label, commands)?;
        self.selection = None;
        self.cursor.bar = bar;
        self.cursor.pos = Fraction::ZERO;
        self.normalize_cursor();
        Ok(KeyEffect::Edited(outcome))
    }
}

/// A zero-based index as commands count it, from 1.
fn number(index: usize) -> u32 {
    u32::try_from(index).expect("index fits u32") + 1
}

fn counted(verb: &str, bars: usize) -> String {
    match bars {
        1 => format!("{verb} bar"),
        _ => format!("{verb} {bars} bars"),
    }
}
