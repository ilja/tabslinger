//! The keys that mark whole beats: tremolo picking, strum, pick strokes, hairpin and fermata.

use super::{Target, uniform};
use crate::editor::EditorSession;
use crate::{
    Beat, ClearMark, ClearTechnique, Command, Fraction, Hairpin, Mark, MarkKind, SetMark,
    SetTechnique, Strum, Technique, TechniqueKind, Tremolo,
};

impl EditorSession {
    pub(super) fn tremolo(&self) -> Vec<Command> {
        let beats = self.beats(false);
        let next = match uniform(&beats, |beat| beat.marks.tremolo) {
            Some(Some(Tremolo::ThirtySecond)) => Some(Tremolo::Sixteenth),
            Some(Some(Tremolo::Sixteenth)) => Some(Tremolo::Eighth),
            Some(Some(Tremolo::Eighth)) => None,
            _ => Some(Tremolo::ThirtySecond),
        };
        let technique = next.map(|speed| Technique::TremoloPicking { speed });
        beat_technique(&beats, technique, TechniqueKind::TremoloPicking)
    }

    pub(super) fn strum(&self) -> Vec<Command> {
        let beats = self.beats(false);
        let next = match uniform(&beats, |beat| beat.marks.strum) {
            Some(Some(Strum::Down)) => Some(Strum::Up),
            Some(Some(Strum::Up)) => None,
            _ => Some(Strum::Down),
        };
        let technique = next.map(|direction| Technique::Strum { direction });
        beat_technique(&beats, technique, TechniqueKind::Strum)
    }

    pub(super) fn pick_stroke(&self) -> Vec<Command> {
        let beats = self.beats(false);
        let next = match uniform(&beats, |beat| beat.marks.pick_stroke) {
            Some(Some(Strum::Down)) => Some(Strum::Up),
            Some(Some(Strum::Up)) => None,
            _ => Some(Strum::Down),
        };
        let technique = next.map(|direction| Technique::PickStroke { direction });
        beat_technique(&beats, technique, TechniqueKind::PickStroke)
    }

    /// Down and up strokes by the place of each picked beat in its bar, counted in the
    /// shortest value among them, an eighth at most: down on the beat, up between.
    pub(super) fn alternate_picking(&self) -> Vec<Command> {
        let mut beats = self.beats(false);
        beats.retain(|beat| beat.value.is_picked());
        let lengths = beats.iter().map(|beat| beat.value.duration.length());
        let unit = lengths.fold(Fraction::new(1, 8), Fraction::min);
        let strokes: Vec<Strum> = beats
            .iter()
            .map(|beat| stroke_at(beat.at.pos, unit))
            .collect();
        let written = beats.iter().map(|beat| beat.value.marks.pick_stroke);
        if written.eq(strokes.iter().copied().map(Some)) {
            return beat_technique(&beats, None, TechniqueKind::PickStroke);
        }
        beats
            .iter()
            .zip(strokes)
            .flat_map(|(beat, direction)| {
                let technique = Some(Technique::PickStroke { direction });
                beat_technique(
                    std::slice::from_ref(beat),
                    technique,
                    TechniqueKind::PickStroke,
                )
            })
            .collect()
    }

    pub(super) fn hairpin(&self) -> Vec<Command> {
        let beats = self.beats(true);
        let next = match uniform(&beats, |beat| beat.marks.hairpin) {
            Some(Some(Hairpin::Crescendo)) => Some(Hairpin::Diminuendo),
            Some(Some(Hairpin::Diminuendo)) => None,
            _ => Some(Hairpin::Crescendo),
        };
        let mark = next.map(|direction| Mark::Hairpin { direction });
        beat_mark(&beats, mark, MarkKind::Hairpin)
    }

    pub(super) fn fermata(&self) -> Vec<Command> {
        let beats = self.beats(true);
        let mark = (!beats.iter().all(|beat| beat.value.marks.fermata)).then_some(Mark::Fermata);
        beat_mark(&beats, mark, MarkKind::Fermata)
    }
}

/// Down when `pos` is an even number of `unit`s into the bar.
fn stroke_at(pos: Fraction, unit: Fraction) -> Strum {
    let units = (pos.numer() * unit.denom()) / (pos.denom() * unit.numer());
    if units % 2 == 0 {
        Strum::Down
    } else {
        Strum::Up
    }
}

/// Set `technique` on every beat, or clear `kind` when it is None.
fn beat_technique(
    beats: &[Target<Beat>],
    technique: Option<Technique>,
    kind: TechniqueKind,
) -> Vec<Command> {
    beats
        .iter()
        .map(|beat| match &technique {
            Some(technique) => Command::SetTechnique(SetTechnique {
                at: beat.at,
                string: None,
                to: None,
                technique: technique.clone(),
            }),
            None => Command::ClearTechnique(ClearTechnique {
                at: beat.at,
                string: None,
                to: None,
                kind,
            }),
        })
        .collect()
}

fn beat_mark(beats: &[Target<Beat>], mark: Option<Mark>, kind: MarkKind) -> Vec<Command> {
    beats
        .iter()
        .map(|beat| match &mark {
            Some(mark) => Command::SetMark(SetMark {
                at: beat.at,
                to: None,
                mark: mark.clone(),
            }),
            None => Command::ClearMark(ClearMark {
                at: beat.at,
                to: None,
                kind,
            }),
        })
        .collect()
}
