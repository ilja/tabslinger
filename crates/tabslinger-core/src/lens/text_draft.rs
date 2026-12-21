//! The draft of the chord name and text lenses: the words above one beat.

use crate::{
    ClearMark, Command, LensDraft, LensKey, LensTargets, Mark, MarkKind, MarkText, SetMark,
    TargetBeat,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextKind {
    ChordName,
    Text,
}

impl TextKind {
    fn of(self, beat: &TargetBeat) -> Option<&MarkText> {
        match self {
            Self::ChordName => beat.beat.marks.chord_name.as_ref(),
            Self::Text => beat.beat.marks.text.as_ref(),
        }
    }

    fn mark(self, text: MarkText) -> Mark {
        match self {
            Self::ChordName => Mark::ChordName { name: text },
            Self::Text => Mark::Text { text },
        }
    }

    fn mark_kind(self) -> MarkKind {
        match self {
            Self::ChordName => MarkKind::ChordName,
            Self::Text => MarkKind::Text,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextDraft {
    targets: LensTargets,
    kind: TextKind,
    initial: Option<MarkText>,
    text: String,
}

impl TextDraft {
    /// None without a beat.
    pub fn open(targets: LensTargets, kind: TextKind) -> Option<Self> {
        let initial = kind.of(targets.beat()?).cloned();
        let text = initial
            .as_ref()
            .map_or_else(String::new, |t| t.as_str().to_string());
        Some(Self {
            targets,
            kind,
            initial,
            text,
        })
    }

    pub fn targets(&self) -> &LensTargets {
        &self.targets
    }

    pub fn kind(&self) -> TextKind {
        self.kind
    }

    /// What was typed, as it was typed.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    /// The text the song gets: trimmed and cut to the length a beat holds.
    pub fn value(&self) -> Option<MarkText> {
        let cut: String = self.text.trim().chars().take(MarkText::MAX_CHARS).collect();
        MarkText::new(&cut)
    }
}

impl LensDraft for TextDraft {
    fn label(&self) -> &'static str {
        match self.kind {
            TextKind::ChordName => "Chord name",
            TextKind::Text => "Text",
        }
    }

    /// The field takes the keys.
    fn press(&mut self, _: LensKey) -> bool {
        false
    }

    fn commands(&self) -> Vec<Command> {
        let value = self.value();
        if value == self.initial {
            return Vec::new();
        }
        match value {
            Some(text) => self
                .targets
                .beat()
                .map(|beat| {
                    Command::SetMark(SetMark {
                        at: beat.at,
                        to: None,
                        mark: self.kind.mark(text),
                    })
                })
                .into_iter()
                .collect(),
            None => self.removal(),
        }
    }

    fn removal(&self) -> Vec<Command> {
        self.targets
            .beat()
            .filter(|beat| self.kind.of(beat).is_some())
            .map(|beat| {
                Command::ClearMark(ClearMark {
                    at: beat.at,
                    to: None,
                    kind: self.kind.mark_kind(),
                })
            })
            .into_iter()
            .collect()
    }

    fn edited(&self) -> bool {
        self.value() != self.initial
    }

    fn retarget(&mut self, targets: LensTargets) {
        self.targets = targets;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fraction;
    use crate::lens::test_song::{session_at, song_after};

    #[test]
    fn typed_text_is_trimmed_cut_and_emptying_it_clears_the_mark() {
        let targets = LensTargets::of(&session_at(5, Fraction::new(1, 4), 2));
        let mut draft = TextDraft::open(targets, TextKind::ChordName).expect("a beat");
        assert!(draft.commands().is_empty());
        draft.set_text("  Am7 ");
        let song = song_after(&draft.commands());
        let marks = &song.tracks[0].bars[5].voices[0].beats[1].marks;
        assert_eq!(marks.chord_name, MarkText::new("Am7"));
        draft.set_text(&"x".repeat(80));
        assert_eq!(draft.value().expect("a text").as_str().len(), 64);
        draft.set_text("   ");
        assert!(draft.commands().is_empty());
    }
}
