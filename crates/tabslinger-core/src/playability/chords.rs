//! What sounds together: reach, fingers and two voices on one string.

use super::{FINGERS, Place, Report, STRETCH_LIMITS, held_fret, is_tapped, neck_fret};
use crate::{Bar, Barre, Fraction, Fret, Note, STRING_COUNT, Track};

/// A note of one bar with the time it is held.
#[derive(Clone, Copy)]
struct Held {
    voice: usize,
    start: Fraction,
    end: Fraction,
    note: Note,
}

pub(super) fn check(track: &Track, report: &mut Report<'_>) {
    for (index, bar) in track.bars.iter().enumerate() {
        if report.wants(index) {
            check_bar(track, index, bar, report);
        }
    }
}

/// Look at every moment a note starts, with what is still held then.
fn check_bar(track: &Track, bar_index: usize, bar: &Bar, report: &mut Report<'_>) {
    let notes = held_notes(bar);
    let mut onsets: Vec<Fraction> = notes.iter().map(|held| held.start).collect();
    onsets.sort_unstable();
    onsets.dedup();
    for onset in onsets {
        let sounding: Vec<Held> = notes
            .iter()
            .filter(|held| held.start <= onset && onset < held.end)
            .copied()
            .collect();
        let voice = sounding
            .iter()
            .filter(|held| held.start == onset)
            .map(|held| held.voice)
            .min()
            .expect("a note starts at its onset");
        let place = Place {
            bar: bar_index,
            voice,
            pos: onset,
        };
        // Two frets on one string make reach and fingering meaningless.
        if !check_strings(&sounding, onset, place, report) {
            let barre = bar.barre_at(onset);
            check_stretch(track, &sounding, barre, place, report);
            check_fingers(&sounding, barre, place, report);
        }
    }
}

fn held_notes(bar: &Bar) -> Vec<Held> {
    let mut notes = Vec::new();
    for (voice, line) in bar.voices.iter().enumerate() {
        let mut start = Fraction::ZERO;
        for beat in &line.beats {
            let end = start + beat.duration.length();
            notes.extend(beat.content.notes().map(|note| Held {
                voice,
                start,
                end,
                note,
            }));
            start = end;
        }
    }
    notes
}

/// Report the clashes that begin at `onset`; true when any string is wanted at two frets.
fn check_strings(
    sounding: &[Held],
    onset: Fraction,
    place: Place,
    report: &mut Report<'_>,
) -> bool {
    let mut clashed = false;
    for (index, first) in sounding.iter().enumerate() {
        for second in &sounding[index + 1..] {
            let (Fret::Number(a), Fret::Number(b)) = (first.note.fret, second.note.fret) else {
                continue;
            };
            let string = first.note.string;
            if first.voice == second.voice
                || string != second.note.string
                || a == b
                || is_tapped(first.note)
                || is_tapped(second.note)
            {
                continue;
            }
            clashed = true;
            if first.start == onset || second.start == onset {
                let message = format!(
                    "Voice {} needs fret {a} and voice {} needs fret {b} on string {string} at the \
                     same time. Move one note to another string, or shorten the earlier one.",
                    first.voice + 1,
                    second.voice + 1,
                );
                report.add("string_conflict", place, message);
            }
        }
    }
    clashed
}

fn check_stretch(
    track: &Track,
    sounding: &[Held],
    barre: Option<Barre>,
    place: Place,
    report: &mut Report<'_>,
) {
    // The hand of a barre stays on its fret.
    let held = sounding.iter().filter_map(|held| held_fret(held.note));
    let frets = held.chain(barre.map(|barre| barre.fret.get()));
    let (Some(low), Some(high)) = (frets.clone().min(), frets.max()) else {
        return;
    };
    let position = neck_fret(track, low);
    let reach = STRETCH_LIMITS
        .iter()
        .find(|(from, _)| position >= *from)
        .expect("a held fret is at least 1")
        .1;
    let covered = high - low + 1;
    if covered > reach {
        let message = format!(
            "Frets {low} to {high} are held together: {covered} frets, where a hand covers about \
             {reach}. Move a note to another string nearer the others, drop one, or play them one \
             after another."
        );
        report.add("stretch", place, message);
    }
}

fn check_fingers(sounding: &[Held], barre: Option<Barre>, place: Place, report: &mut Report<'_>) {
    // The fret on each string, 0 for open; tapped and muted strings are free.
    let mut strings = [None::<u8>; STRING_COUNT as usize];
    for held in sounding {
        if let Fret::Number(fret) = held.note.fret
            && !is_tapped(held.note)
        {
            strings[usize::from(held.note.string - 1)] = Some(fret);
        }
    }
    let thumb = strings[usize::from(STRING_COUNT - 1)].is_some_and(|fret| fret > 0);
    let available = FINGERS + usize::from(thumb);
    // The barring finger counts once, however many strings it holds.
    for (string, fret) in (1..).zip(&mut strings) {
        let barred =
            barre.is_some_and(|barre| barre.covers(string) && *fret == Some(barre.fret.get()));
        fret.take_if(|_| barred);
    }
    let needed = fingers_needed(&strings) + usize::from(barre.is_some());
    if needed > available {
        let message = format!(
            "This shape needs {needed} fingers, even with barres. Drop a note, use an open string, \
             or put notes on the same fret so one finger can bar them."
        );
        report.add("too_many_fingers", place, message);
    }
}

/// Fingers for the fretted strings when one finger bars notes on one fret, as long as no string
/// between them needs a lower fret.
fn fingers_needed(strings: &[Option<u8>]) -> usize {
    let mut needed = 0;
    for (index, &fret) in strings.iter().enumerate() {
        let Some(fret) = fret.filter(|&fret| fret > 0) else {
            continue;
        };
        let barred = strings[..index]
            .iter()
            .rev()
            .map_while(|&other| match other {
                Some(other) if other < fret => None,
                other => Some(other),
            })
            .any(|other| other == Some(fret));
        needed += usize::from(!barred);
    }
    needed
}
