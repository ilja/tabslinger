//! How the picking hand goes through a beat: once, as a strum, as the strokes of a rasgueado,
//! or again and again for tremolo picking.

use tabslinger_core::{ArpeggioSpeed, Note, Rasgueado, Strum, Tremolo};

use super::strikes::Strike;
use crate::feel::{
    ARPEGGIO_LEAST_STEP_S, ARPEGGIO_MAX_SHARE, RASGUEADO_STEP_S, STRUM_MAX_SHARE, STRUM_STEP_S,
};

/// One stroke of the picking hand.
pub struct Stroke {
    pub start: f64,
    pub end: f64,
    /// The notes it sounds, in the order the hand reaches them, with each one's delay.
    pub notes: Vec<(Note, f64)>,
}

/// The strokes of `strike`, in time order.
pub fn strokes(strike: &Strike) -> Vec<Stroke> {
    let length = strike.end - strike.start;
    if let Some(pattern) = strike.marks.rasgueado {
        let (directions, shares) = rasgueado(pattern);
        let whole: f64 = shares.iter().sum();
        let mut at = strike.start;
        return directions
            .iter()
            .zip(shares)
            .map(|(&direction, share)| {
                let end = at + length * share / whole;
                let spread = (RASGUEADO_STEP_S, STRUM_MAX_SHARE);
                let stroke = stroke(strike, (at, end), Some(direction), spread);
                at = end;
                stroke
            })
            .collect();
    }
    if let Some(arpeggio) = strike.marks.arpeggio {
        let parts = match arpeggio.speed {
            ArpeggioSpeed::Sixteenth => 16.0,
            ArpeggioSpeed::ThirtySecond => 32.0,
            ArpeggioSpeed::SixtyFourth => 64.0,
        };
        let step = (strike.whole / parts).max(ARPEGGIO_LEAST_STEP_S);
        let times = (strike.start, strike.end);
        let direction = Some(arpeggio.direction);
        return vec![stroke(strike, times, direction, (step, ARPEGGIO_MAX_SHARE))];
    }
    let repeats = strike.marks.tremolo.map_or(1, |speed| {
        let parts = match speed {
            Tremolo::Eighth => 8.0,
            Tremolo::Sixteenth => 16.0,
            Tremolo::ThirtySecond => 32.0,
        };
        (length / strike.stretch * parts / strike.whole)
            .round()
            .max(1.0) as usize
    });
    let step = length / repeats as f64;
    (0..repeats)
        .map(|index| {
            let start = strike.start + step * index as f64;
            stroke(
                strike,
                (start, start + step),
                strike.marks.strum,
                (STRUM_STEP_S, STRUM_MAX_SHARE),
            )
        })
        .collect()
}

fn stroke(
    strike: &Strike,
    (start, end): (f64, f64),
    direction: Option<Strum>,
    (step, share): (f64, f64),
) -> Stroke {
    let mut notes = strike.notes.clone();
    let Some(direction) = direction else {
        let notes = notes.into_iter().map(|note| (note, 0.0)).collect();
        return Stroke { start, end, notes };
    };
    // A down stroke meets the lowest string, number 6, first.
    notes.sort_by_key(|note| note.string);
    if direction == Strum::Down {
        notes.reverse();
    }
    let gaps = notes.len().saturating_sub(1).max(1) as f64;
    let step = step.min((end - start) * share / gaps);
    let notes = notes
        .into_iter()
        .enumerate()
        .map(|(index, note)| (note, step * index as f64))
        .collect();
    Stroke { start, end, notes }
}

/// The directions of a pattern's strokes and the share of the beat each one takes.
fn rasgueado(pattern: Rasgueado) -> (&'static [Strum], &'static [f64]) {
    use Rasgueado as R;
    use Strum::{Down as D, Up as U};

    const TWO: &[f64] = &[1.0, 1.0];
    const THREE: &[f64] = &[1.0, 1.0, 1.0];
    const ANAPAEST: &[f64] = &[1.0, 1.0, 2.0];
    const FOUR: &[f64] = &[1.0, 1.0, 1.0, 1.0];
    const FIVE: &[f64] = &[1.0, 1.0, 1.0, 1.0, 1.0];
    // The thumb goes up when it leads into the fingers; a finger goes down, and up again when
    // it closes the pattern a second time.
    match pattern {
        R::Ii => (&[D, U], TWO),
        R::Mi => (&[D, D], TWO),
        R::MiiTriplet => (&[D, D, U], THREE),
        R::MiiAnapaest => (&[D, D, U], ANAPAEST),
        R::PmpTriplet => (&[U, D, D], THREE),
        R::PmpAnapaest => (&[U, D, D], ANAPAEST),
        R::PeiTriplet | R::PaiTriplet => (&[U, D, D], THREE),
        R::PeiAnapaest | R::PaiAnapaest => (&[U, D, D], ANAPAEST),
        R::AmiTriplet => (&[D, D, D], THREE),
        R::AmiAnapaest => (&[D, D, D], ANAPAEST),
        R::Ppp => (&[D, U, D], THREE),
        R::Amii => (&[D, D, D, U], FOUR),
        R::Amip => (&[D, D, D, D], FOUR),
        R::Eami => (&[D, D, D, D], FOUR),
        R::Eamii => (&[D, D, D, D, U], FIVE),
        R::Peami => (&[U, D, D, D, D], FIVE),
    }
}
