//! How a technique stands on the targets: whether they carry it, and why it cannot be put on.

use crate::{
    Accent, EditorKey, LensKind, LensTargets, NoteMarks, Strum, TargetBeat, TargetNote, Toggle,
};

const NO_NOTE: &str = "No note on this string";
const NO_BEAT: &str = "No beat here";
const SILENT: &str = "A rest plays nothing";
const NO_CHORD: &str = "An arpeggio needs a chord";
const NOT_WOUND: &str = "A pick scrape is on strings 4, 5 or 6";
const NO_RAKE_ROOM: &str = "No string beside the note to rake";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TechniqueStatus {
    /// Every note or beat the key works on has the technique.
    pub lit: bool,
    /// Why the key cannot put it on. A lit technique can always be taken off.
    pub blocked: Option<&'static str>,
}

/// The status of the technique that `key` sets, on `targets`.
pub fn technique_status(key: EditorKey, targets: &LensTargets) -> TechniqueStatus {
    match key {
        EditorKey::Toggle(toggle) => toggle_status(toggle, targets),
        EditorKey::Lens(lens) => lens_status(lens, targets),
        _ => TechniqueStatus::default(),
    }
}

fn toggle_status(toggle: Toggle, targets: &LensTargets) -> TechniqueStatus {
    match toggle {
        Toggle::HammerPull => {
            let status = pitched(
                targets,
                |marks| marks.legato,
                "A dead note takes no hammer-on",
            );
            let leads = targets
                .notes
                .iter()
                .any(|note| note.pitched() && note.next_note);
            let no_next = (!leads).then_some("No next note on this string");
            unless_lit(status.lit, status.blocked.or(no_next))
        }
        Toggle::Vibrato => pitched(
            targets,
            |marks| marks.vibrato.is_some(),
            "A dead note takes no vibrato",
        ),
        Toggle::Trill => pitched(
            targets,
            |marks| marks.trill.is_some(),
            "A dead note takes no trill",
        ),
        Toggle::Attack(attack) => notes(targets, |note| note.note.marks.attack == Some(attack)),
        Toggle::PalmMute => notes(targets, |note| note.note.marks.palm_mute),
        Toggle::LetRing => notes(targets, |note| note.note.marks.let_ring),
        Toggle::Ghost => notes(targets, |note| note.note.marks.ghost),
        Toggle::Staccato => notes(targets, |note| note.note.marks.staccato),
        Toggle::Accent => notes(targets, |note| {
            matches!(note.note.marks.accent, Some(Accent::Normal | Accent::Heavy))
        }),
        Toggle::Dead => {
            let lit = all(&targets.notes, |note| !note.pitched());
            let nothing = targets.selection && targets.notes.is_empty();
            unless_lit(lit, nothing.then_some(NO_NOTE))
        }
        Toggle::TremoloPicking => playing(targets, |beat| beat.beat.marks.tremolo.is_some()),
        Toggle::Strum => playing(targets, |beat| beat.beat.marks.strum.is_some()),
        Toggle::Hairpin => beats(targets, |beat| beat.beat.marks.hairpin.is_some()),
        Toggle::Fermata => beats(targets, |beat| beat.beat.marks.fermata),
        Toggle::PickStroke | Toggle::AlternatePicking => {
            playing(targets, |beat| beat.beat.marks.pick_stroke.is_some())
        }
    }
}

fn lens_status(lens: LensKind, targets: &LensTargets) -> TechniqueStatus {
    match lens {
        LensKind::Slide => notes(targets, |note| {
            note.note.marks.slide_in.is_some() || note.note.marks.slide_out.is_some()
        }),
        LensKind::Bend => pitched(
            targets,
            |marks| marks.bend.is_some(),
            "A dead note takes no bend",
        ),
        LensKind::Harmonic => pitched(
            targets,
            |marks| marks.harmonic.is_some(),
            "A dead note takes no harmonic",
        ),
        LensKind::LeftFinger => notes(targets, |note| note.note.marks.left_finger.is_some()),
        LensKind::RightFinger => notes(targets, |note| note.note.marks.right_finger.is_some()),
        LensKind::Whammy => playing(targets, |beat| beat.beat.marks.whammy.is_some()),
        LensKind::Grace => playing(targets, |beat| !beat.beat.marks.grace.is_empty()),
        LensKind::Rasgueado => playing(targets, |beat| beat.beat.marks.rasgueado.is_some()),
        LensKind::Rake => rake_status(targets),
        LensKind::Arpeggio => arpeggio_status(targets),
        LensKind::Scrape => scrape_status(targets),
        LensKind::Swell => beats(targets, |beat| beat.beat.marks.swell.is_some()),
        LensKind::Wah => beats(targets, |beat| beat.beat.marks.wah.is_some()),
        LensKind::Dynamic => beats(targets, |beat| beat.beat.marks.dynamic.is_some()),
        LensKind::Sound => beats(targets, |beat| beat.sound_mark.is_some()),
        LensKind::Barre => beats(targets, |beat| beat.beat.marks.barre.is_some()),
        LensKind::Octave => beats(targets, |beat| beat.beat.marks.octave.is_some()),
        LensKind::Tuplet => beats(targets, |beat| !beat.beat.duration.tuplets.is_empty()),
        LensKind::ChordName => beats(targets, |beat| beat.beat.marks.chord_name.is_some()),
        LensKind::Text => beats(targets, |beat| beat.beat.marks.text.is_some()),
    }
}

fn rake_status(targets: &LensTargets) -> TechniqueStatus {
    let status = playing(targets, |beat| !beat.beat.raked_strings().is_empty());
    let room = targets.beats.iter().any(|target| {
        [Strum::Down, Strum::Up]
            .into_iter()
            .any(|direction| target.beat.rake_room(direction) > 0)
    });
    let no_room = (!room).then_some(NO_RAKE_ROOM);
    unless_lit(status.lit, status.blocked.or(no_room))
}

fn arpeggio_status(targets: &LensTargets) -> TechniqueStatus {
    let status = playing(targets, |beat| beat.beat.marks.arpeggio.is_some());
    let chord = targets
        .beats
        .iter()
        .any(|target| target.beat.content.notes().nth(1).is_some());
    let single = (!chord).then_some(NO_CHORD);
    unless_lit(status.lit, status.blocked.or(single))
}

fn scrape_status(targets: &LensTargets) -> TechniqueStatus {
    let wound = |string: u8| string >= NoteMarks::FIRST_WOUND_STRING;
    // Without a selection the scrape writes its note on the cursor's string.
    let possible = if targets.selection {
        targets.notes.iter().any(|target| wound(target.note.string))
    } else {
        wound(targets.cursor_string())
    };
    let notes: Vec<&TargetNote> = targets
        .notes
        .iter()
        .filter(|target| !targets.selection || wound(target.note.string))
        .collect();
    let lit = all(&notes, |target| target.note.marks.pick_scrape.is_some());
    let missing = targets.beats.is_empty().then_some(NO_BEAT);
    unless_lit(lit, missing.or((!possible).then_some(NOT_WOUND)))
}

fn all<T>(targets: &[T], has: impl Fn(&T) -> bool) -> bool {
    !targets.is_empty() && targets.iter().all(has)
}

fn unless_lit(lit: bool, blocked: Option<&'static str>) -> TechniqueStatus {
    TechniqueStatus {
        lit,
        blocked: blocked.filter(|_| !lit),
    }
}

fn notes(targets: &LensTargets, has: impl Fn(&TargetNote) -> bool) -> TechniqueStatus {
    let missing = targets.notes.is_empty().then_some(NO_NOTE);
    unless_lit(all(&targets.notes, has), missing)
}

/// A mark that needs a pitch; muted strings are passed over.
fn pitched(
    targets: &LensTargets,
    has: impl Fn(NoteMarks) -> bool,
    muted: &'static str,
) -> TechniqueStatus {
    let pitched: Vec<&TargetNote> = targets.notes.iter().filter(|note| note.pitched()).collect();
    let blocked = if targets.notes.is_empty() {
        Some(NO_NOTE)
    } else {
        pitched.is_empty().then_some(muted)
    };
    unless_lit(all(&pitched, |note| has(note.note.marks)), blocked)
}

fn beats(targets: &LensTargets, has: impl Fn(&TargetBeat) -> bool) -> TechniqueStatus {
    let missing = targets.beats.is_empty().then_some(NO_BEAT);
    unless_lit(all(&targets.beats, has), missing)
}

/// A mark of beats that play something; rests are passed over.
fn playing(targets: &LensTargets, has: impl Fn(&TargetBeat) -> bool) -> TechniqueStatus {
    let playing: Vec<&TargetBeat> = targets.beats.iter().filter(|beat| beat.plays()).collect();
    let blocked = if targets.beats.is_empty() {
        Some(NO_BEAT)
    } else {
        playing.is_empty().then_some(SILENT)
    };
    unless_lit(all(&playing, |beat| has(beat)), blocked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lens::test_song::session_at;
    use crate::{Attack, Fraction};

    fn status(bar: usize, pos: Fraction, string: u8, key: EditorKey) -> TechniqueStatus {
        technique_status(key, &LensTargets::of(&session_at(bar, pos, string)))
    }

    #[test]
    fn a_technique_is_lit_when_the_note_has_it() {
        let bend = EditorKey::Lens(LensKind::Bend);
        assert!(status(5, Fraction::new(1, 4), 2, bend).lit);
        assert!(!status(5, Fraction::ZERO, 3, bend).lit);
        let tap = EditorKey::Toggle(Toggle::Attack(Attack::Tap));
        assert_eq!(
            status(5, Fraction::ZERO, 3, tap),
            TechniqueStatus::default()
        );
    }

    #[test]
    fn a_rake_needs_a_string_beside_the_note() {
        let rake = EditorKey::Lens(LensKind::Rake);
        assert_eq!(status(5, Fraction::new(1, 4), 2, rake), Default::default());
    }

    #[test]
    fn a_technique_says_why_it_cannot_go_on() {
        let blocked = |bar, pos, string, key| status(bar, pos, string, key).blocked;
        let hammer = EditorKey::Toggle(Toggle::HammerPull);
        assert_eq!(
            blocked(7, Fraction::ZERO, 5, hammer),
            Some("No next note on this string")
        );
        assert_eq!(blocked(5, Fraction::ZERO, 6, hammer), Some(NO_NOTE));
        let bend = EditorKey::Lens(LensKind::Bend);
        assert_eq!(
            blocked(4, Fraction::new(3, 8), 5, bend),
            Some("A dead note takes no bend")
        );
        let hairpin = EditorKey::Toggle(Toggle::Hairpin);
        assert_eq!(blocked(5, Fraction::ZERO, 3, hairpin), None);
    }
}
