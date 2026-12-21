//! What follows what in a voice: fast jumps, cut let-ring notes and bends.

use super::{
    BEND_LIMIT, HEAVY_BEND_FRET, HEAVY_BEND_LIMIT, HEAVY_STRINGS_FROM, MAX_SHIFT_FRETS,
    MIN_SHIFT_SECONDS, Place, Report, is_tapped, neck_fret,
};
use crate::{BarFill, Beat, Fraction, Fret, Harmonic, MAX_VOICES, Note, STRING_COUNT, Song, Track};

/// Where the fretting hand is for one beat, and what it takes to leave.
struct Hand {
    bar: usize,
    low: u8,
    high: u8,
    /// Time from the beat's start until the next one.
    held: Fraction,
    slides_away: bool,
}

/// The fret each string still rings at in a let-ring run, and the bar it was struck in.
type Ringing = [Option<(u8, usize)>; STRING_COUNT as usize];

pub(super) fn check(song: &Song, track: &Track, report: &mut Report<'_>) {
    for voice in 0..MAX_VOICES as usize {
        check_voice(song, track, voice, report);
    }
}

fn check_voice(song: &Song, track: &Track, voice: usize, report: &mut Report<'_>) {
    let mut hand = None::<Hand>;
    let mut ringing = Ringing::default();
    for (index, (bar, master)) in track.bars.iter().zip(&song.bars).enumerate() {
        let beats = bar.voices.get(voice).map_or(&[][..], |line| &line.beats);
        let mut pos = Fraction::ZERO;
        for beat in beats {
            let place = Place {
                bar: index,
                voice,
                pos,
            };
            check_bends(track, beat, place, report);
            check_let_ring(&mut ringing, beat, place, report);
            check_shift(song, &mut hand, beat, place, report);
            pos = pos + beat.duration.length();
        }
        // The missing time of a short bar is a rest.
        if matches!(bar.fill(voice, master.meter), BarFill::Short(_)) {
            hand = None;
            ringing = Ringing::default();
        }
    }
}

fn check_bends(track: &Track, beat: &Beat, place: Place, report: &mut Report<'_>) {
    if !report.wants(place.bar) {
        return;
    }
    for note in beat.content.notes() {
        let (Fret::Number(fret), Some(bend)) = (note.fret, note.marks.bend) else {
            continue;
        };
        let top = bend
            .points()
            .iter()
            .map(|point| point.quarter_tones)
            .max()
            .expect("a curve has points");
        let heavy = note.string >= HEAVY_STRINGS_FROM && neck_fret(track, fret) < HEAVY_BEND_FRET;
        let why = if top > BEND_LIMIT {
            "is more than 3 semitones"
        } else if heavy && top > HEAVY_BEND_LIMIT {
            "is more than a whole tone on a low string near the nut"
        } else {
            continue;
        };
        let message = format!(
            "The bend of fret {fret} on string {} {why}. Bend less, or play the note higher up \
             on a thinner string.",
            note.string
        );
        report.add("bend_range", place, message);
    }
}

fn check_let_ring(ringing: &mut Ringing, beat: &Beat, place: Place, report: &mut Report<'_>) {
    if !beat.content.notes().any(|note| note.marks.let_ring) {
        *ringing = Ringing::default();
        return;
    }
    for note in beat.content.notes() {
        let slot = &mut ringing[usize::from(note.string - 1)];
        if let (Some((before, struck)), Fret::Number(fret)) = (*slot, note.fret)
            && before != fret
            && !note.tied
            && (report.wants(struck) || report.wants(place.bar))
        {
            let message = format!(
                "Fret {fret} on string {} cuts the let-ring fret {before} on that string. Move one \
                 of them to another string, or end let ring before this beat.",
                note.string
            );
            report.add("let_ring_conflict", place, message);
        }
        *slot = ringing_fret(note).map(|fret| (fret, place.bar));
    }
}

/// The fret a note leaves ringing; a note that leads into the next one is meant to change.
fn ringing_fret(note: Note) -> Option<u8> {
    let leads_on = note.marks.legato || note.marks.slide_out.is_some();
    match note.fret {
        Fret::Number(fret) if note.marks.let_ring && !leads_on => Some(fret),
        _ => None,
    }
}

fn check_shift(
    song: &Song,
    hand: &mut Option<Hand>,
    beat: &Beat,
    place: Place,
    report: &mut Report<'_>,
) {
    let tied_on = beat.content.notes().next().is_some() && beat.content.notes().all(|n| n.tied);
    if tied_on {
        if let Some(hand) = hand {
            hand.held = hand.held + beat.duration.length();
        }
        return;
    }
    let next = hand_of(beat, place.bar);
    let slides_in = beat
        .content
        .notes()
        .any(|note| note.marks.slide_in.is_some());
    if let (Some(from), Some(to)) = (hand.as_ref(), next.as_ref())
        && !from.slides_away
        && !slides_in
        && (report.wants(from.bar) || report.wants(to.bar))
    {
        let jump = to
            .low
            .saturating_sub(from.high)
            .max(from.low.saturating_sub(to.high));
        let tempo = f64::from(song.bars[from.bar].tempo_bpm);
        // A whole note is four quarter beats.
        let seconds = from.held.as_f64() * 240.0 / tempo;
        if jump > MAX_SHIFT_FRETS && seconds < MIN_SHIFT_SECONDS {
            let message = format!(
                "The hand jumps {jump} frets in {:.0} ms. Play one of the notes on another \
                 string closer by, lengthen the note before, or join them with a slide.",
                seconds * 1000.0
            );
            report.add("fast_shift", place, message);
        }
    }
    *hand = next;
}

/// None when the beat leaves the hand free to move: a rest, an open string, a natural harmonic
/// or a tap.
fn hand_of(beat: &Beat, bar: usize) -> Option<Hand> {
    let mut frets = Vec::new();
    for note in beat.content.notes() {
        let natural = note.marks.harmonic == Some(Harmonic::Natural);
        match note.fret {
            Fret::Number(0) => return None,
            _ if natural || is_tapped(note) => return None,
            Fret::Number(fret) => frets.push(fret),
            Fret::Muted => {}
        }
    }
    Some(Hand {
        bar,
        low: frets.iter().copied().min()?,
        high: frets.iter().copied().max()?,
        held: beat.duration.length(),
        slides_away: beat
            .content
            .notes()
            .any(|note| note.marks.slide_out.is_some()),
    })
}
