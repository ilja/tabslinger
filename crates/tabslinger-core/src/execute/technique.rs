//! set_technique and clear_technique on notes.

use super::range::{range_beats, target};
use super::{Applied, validate_fret, validate_string};
use crate::{
    Arpeggio, Beat, BeatContent, BeatMarks, BeatPosition, ClearTechnique, CommandError, Fret, Note,
    NoteMarks, Rake, RangeEnd, SetTechnique, SlideOut, Song, Technique, TechniqueKind, next_note,
};

/// What a command does to the marks.
#[derive(Clone, Copy)]
enum Change<'a> {
    Set(&'a Technique),
    Clear(TechniqueKind),
}

impl Change<'_> {
    fn kind(self) -> TechniqueKind {
        match self {
            Change::Set(technique) => technique.kind(),
            Change::Clear(kind) => kind,
        }
    }
}

pub(super) fn execute_set_technique(
    song: &mut Song,
    command: &SetTechnique,
) -> Result<Applied, CommandError> {
    if let Technique::Grace { notes, .. } = &command.technique {
        for note in notes {
            validate_fret(note.fret)?;
        }
    }
    let change = Change::Set(&command.technique);
    apply(song, command.at, command.string, command.to, change)
}

pub(super) fn execute_clear_technique(
    song: &mut Song,
    command: &ClearTechnique,
) -> Result<Applied, CommandError> {
    let change = Change::Clear(command.kind);
    apply(song, command.at, command.string, command.to, change)
}

/// Change the note on `string` of the beat at `at`, or every matching note up to `to`.
fn apply(
    song: &mut Song,
    at: BeatPosition,
    string: Option<u8>,
    to: Option<RangeEnd>,
    change: Change,
) -> Result<Applied, CommandError> {
    let target = target(song, at)?;
    string.map(validate_string).transpose()?;
    if change.kind().is_beat() && string.is_some() {
        return Err(CommandError::StringNotAllowed);
    }
    // A hammer-on or slide is a pair of notes; `to` may name the second one.
    let pair = string.is_some() && leads_to_a_note(change.kind());
    if to.is_some() && !pair {
        if !change.kind().takes_range() {
            return Err(CommandError::RangeNotAllowed);
        }
        for (bar, beat) in range_beats(song, &target, to)? {
            let beat = &mut song.tracks[target.track].bars[bar].voices[target.voice].beats[beat];
            if change.kind().is_beat() {
                change_beat(beat, change);
                continue;
            }
            for note in notes_mut(&mut beat.content) {
                // A range passes over the notes that cannot take the mark.
                let wanted = string.is_none_or(|string| string == note.string);
                if wanted && check_fret(note.fret, change).is_ok() {
                    change_marks(&mut note.marks, change);
                }
            }
        }
        return Ok(Applied::default());
    }
    if change.kind().is_beat() {
        let beat =
            &mut song.tracks[target.track].bars[target.bar].voices[target.voice].beats[target.beat];
        if matches!(change, Change::Set(_)) && beat.content == BeatContent::Rest {
            return Err(CommandError::RestBeat {
                bar: at.bar,
                pos: at.pos,
            });
        }
        if let Change::Set(&Technique::Rake { direction, .. }) = change
            && beat.rake_room(direction) == 0
        {
            return Err(CommandError::NoRakeString {
                bar: at.bar,
                pos: at.pos,
                direction,
            });
        }
        change_beat(beat, change);
        return Ok(Applied::default());
    }
    let Some(string) = string else {
        return Err(CommandError::StringRequired);
    };
    let bars = &song.tracks[target.track].bars;
    let note = bars[target.bar].voices[target.voice].beats[target.beat]
        .content
        .notes()
        .find(|note| note.string == string)
        .ok_or(CommandError::NoNoteAt {
            bar: at.bar,
            pos: at.pos,
            voice: at.voice,
            string,
        })?;
    let scrape = matches!(change, Change::Set(Technique::PickScrape { .. }));
    if scrape && string < NoteMarks::FIRST_WOUND_STRING {
        return Err(CommandError::ScrapeString { string });
    }
    check_fret(note.fret, change).map_err(|()| {
        let (bar, pos) = (at.bar, at.pos);
        if scrape {
            CommandError::ScrapeNeedsDeadNote { bar, pos, string }
        } else {
            CommandError::MutedNote { bar, pos, string }
        }
    })?;
    if let Some(to) = to {
        let end = self::target(
            song,
            BeatPosition {
                bar: to.bar,
                pos: to.pos,
                ..at
            },
        )?;
        if next_note(bars, target.bar, target.voice, target.beat, string)
            != Some((end.bar, end.beat))
        {
            return Err(CommandError::NotNextNote {
                bar: to.bar,
                pos: to.pos,
                string,
            });
        }
    }
    let mut marks = note.marks;
    change_marks(&mut marks, change);
    if leads_on(change) && next_note(bars, target.bar, target.voice, target.beat, string).is_none()
    {
        return Err(CommandError::NoNextNote {
            bar: at.bar,
            pos: at.pos,
            string,
        });
    }
    let beat =
        &mut song.tracks[target.track].bars[target.bar].voices[target.voice].beats[target.beat];
    for note in notes_mut(&mut beat.content) {
        if note.string == string {
            note.marks = marks;
        }
    }
    // The pick that scrapes does nothing else with the beat.
    if scrape {
        beat.marks.strum = None;
        beat.marks.tremolo = None;
        beat.marks.rasgueado = None;
        beat.marks.pick_stroke = None;
        beat.marks.rake = None;
        beat.marks.arpeggio = None;
    }
    Ok(Applied::default())
}

/// A beat technique on one beat; a rest takes none.
fn change_beat(beat: &mut Beat, change: Change) {
    match change {
        Change::Set(_) if beat.content == BeatContent::Rest => {}
        // A range passes over the beats with no string to rake.
        Change::Set(&Technique::Rake { direction, .. }) if beat.rake_room(direction) == 0 => {}
        Change::Set(technique) => {
            set_beat_mark(&mut beat.marks, technique);
            if picks_the_beat(technique.kind()) {
                for note in notes_mut(&mut beat.content) {
                    note.marks.pick_scrape = None;
                }
            }
        }
        Change::Clear(kind) => clear_beat_mark(&mut beat.marks, kind),
    }
}

/// A way the picking hand plays the whole beat, which takes the place of a scrape.
fn picks_the_beat(kind: TechniqueKind) -> bool {
    matches!(
        kind,
        TechniqueKind::Strum
            | TechniqueKind::TremoloPicking
            | TechniqueKind::Rasgueado
            | TechniqueKind::PickStroke
            | TechniqueKind::Rake
            | TechniqueKind::Arpeggio
    )
}

fn set_beat_mark(marks: &mut BeatMarks, technique: &Technique) {
    match technique {
        Technique::Whammy { points } => marks.whammy = Some(*points),
        Technique::Grace { notes, on_beat } => {
            marks.grace.clone_from(notes);
            marks.grace_on_beat = *on_beat && !notes.is_empty();
            if !notes.is_empty() {
                marks.rake = None;
            }
        }
        Technique::TremoloPicking { speed } => {
            marks.tremolo = Some(*speed);
            marks.arpeggio = None;
        }
        // The picking hand starts a beat in one way.
        Technique::Strum { direction } => {
            marks.strum = Some(*direction);
            marks.pick_stroke = marks.pick_stroke.filter(|pick| pick == direction);
            marks.rake = None;
            marks.arpeggio = None;
        }
        Technique::Rasgueado { pattern } => {
            marks.rasgueado = Some(*pattern);
            marks.pick_stroke = None;
            marks.rake = None;
            marks.arpeggio = None;
        }
        // One stroke, one direction.
        Technique::PickStroke { direction } => {
            marks.pick_stroke = Some(*direction);
            marks.strum = marks.strum.filter(|strum| strum == direction);
            marks.rasgueado = None;
            marks.rake = None;
            marks.arpeggio = None;
        }
        &Technique::Rake { direction, strings } => {
            marks.rake = Some(Rake { direction, strings });
            marks.strum = None;
            marks.rasgueado = None;
            marks.pick_stroke = None;
            marks.grace.clear();
            marks.grace_on_beat = false;
            marks.arpeggio = None;
        }
        &Technique::Arpeggio { direction, speed } => {
            marks.arpeggio = Some(Arpeggio { direction, speed });
            marks.strum = None;
            marks.tremolo = None;
            marks.rasgueado = None;
            marks.pick_stroke = None;
            marks.rake = None;
        }
        _ => {}
    }
}

fn clear_beat_mark(marks: &mut BeatMarks, kind: TechniqueKind) {
    match kind {
        TechniqueKind::Whammy => marks.whammy = None,
        TechniqueKind::Grace => {
            marks.grace.clear();
            marks.grace_on_beat = false;
        }
        TechniqueKind::TremoloPicking => marks.tremolo = None,
        TechniqueKind::Strum => marks.strum = None,
        TechniqueKind::Rasgueado => marks.rasgueado = None,
        TechniqueKind::PickStroke => marks.pick_stroke = None,
        TechniqueKind::Rake => marks.rake = None,
        TechniqueKind::Arpeggio => marks.arpeggio = None,
        _ => {}
    }
}

fn notes_mut(content: &mut BeatContent) -> impl Iterator<Item = &mut Note> {
    let (first, others) = match content {
        BeatContent::Rest => (None, Default::default()),
        BeatContent::Notes { first, others } => (Some(first), others.as_mut_slice()),
    };
    first.into_iter().chain(others)
}

/// A muted string takes no mark that needs a pitch.
fn check_fret(fret: Fret, change: Change) -> Result<(), ()> {
    let mut marks = NoteMarks::default();
    change_marks(&mut marks, change);
    if marks.fits(fret) { Ok(()) } else { Err(()) }
}

fn leads_to_a_note(kind: TechniqueKind) -> bool {
    matches!(kind, TechniqueKind::Legato | TechniqueKind::SlideOut)
}

/// True when the change makes a note lead into the next one on its string.
fn leads_on(change: Change) -> bool {
    let mut marks = NoteMarks::default();
    change_marks(&mut marks, change);
    marks.needs_next_note()
}

fn change_marks(marks: &mut NoteMarks, change: Change) {
    match change {
        Change::Set(technique) => set_mark(marks, technique),
        Change::Clear(kind) => clear_mark(marks, kind),
    }
}

fn set_mark(marks: &mut NoteMarks, technique: &Technique) {
    match *technique {
        Technique::Legato => {
            marks.legato = true;
            // A note leads into the next one in one way.
            marks.slide_out = marks.slide_out.filter(|slide| !slide.needs_next_note());
        }
        Technique::SlideOut { slide } => {
            marks.pick_scrape = None;
            marks.slide_out = Some(slide);
            marks.legato &= !SlideOut::needs_next_note(slide);
        }
        Technique::SlideIn { from } => {
            marks.pick_scrape = None;
            marks.slide_in = Some(from);
        }
        Technique::Vibrato { width } => marks.vibrato = Some(width),
        Technique::PalmMute => {
            marks.pick_scrape = None;
            marks.palm_mute = true;
        }
        Technique::LetRing => marks.let_ring = true,
        Technique::Ghost => marks.ghost = true,
        Technique::Staccato => marks.staccato = true,
        Technique::Accent { strength } => marks.accent = Some(strength),
        Technique::Attack { attack } => {
            marks.pick_scrape = None;
            marks.attack = Some(attack);
        }
        Technique::PickScrape { direction } => {
            marks.pick_scrape = Some(direction);
            marks.slide_in = None;
            marks.slide_out = None;
            marks.palm_mute = false;
            marks.attack = None;
        }
        Technique::Trill { fret, speed } => marks.trill = Some(crate::Trill { fret, speed }),
        Technique::Harmonic(harmonic) => marks.harmonic = Some(harmonic),
        Technique::Bend { points } => marks.bend = Some(points),
        // The beat techniques leave the notes alone.
        Technique::Whammy { .. }
        | Technique::Grace { .. }
        | Technique::TremoloPicking { .. }
        | Technique::Strum { .. }
        | Technique::Rasgueado { .. }
        | Technique::PickStroke { .. }
        | Technique::Rake { .. }
        | Technique::Arpeggio { .. } => {}
        Technique::LeftFinger { finger } => marks.left_finger = Some(finger),
        Technique::RightFinger { finger } => marks.right_finger = Some(finger),
    }
}

fn clear_mark(marks: &mut NoteMarks, kind: TechniqueKind) {
    match kind {
        TechniqueKind::Legato => marks.legato = false,
        TechniqueKind::SlideOut => marks.slide_out = None,
        TechniqueKind::SlideIn => marks.slide_in = None,
        TechniqueKind::Vibrato => marks.vibrato = None,
        TechniqueKind::PalmMute => marks.palm_mute = false,
        TechniqueKind::LetRing => marks.let_ring = false,
        TechniqueKind::Ghost => marks.ghost = false,
        TechniqueKind::Staccato => marks.staccato = false,
        TechniqueKind::Accent => marks.accent = None,
        TechniqueKind::Attack => marks.attack = None,
        TechniqueKind::Trill => marks.trill = None,
        TechniqueKind::Harmonic => marks.harmonic = None,
        TechniqueKind::Bend => marks.bend = None,
        TechniqueKind::PickScrape => marks.pick_scrape = None,
        TechniqueKind::Whammy
        | TechniqueKind::Grace
        | TechniqueKind::TremoloPicking
        | TechniqueKind::Strum
        | TechniqueKind::Rasgueado
        | TechniqueKind::PickStroke
        | TechniqueKind::Rake
        | TechniqueKind::Arpeggio => {}
        TechniqueKind::LeftFinger => marks.left_finger = None,
        TechniqueKind::RightFinger => marks.right_finger = None,
    }
}
