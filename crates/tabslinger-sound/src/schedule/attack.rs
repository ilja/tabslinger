//! How a pick starts a tone: its pitch, strength, mute, attack and harmonic.

use tabslinger_core::{Accent, Attack, Fret, Harmonic as Written, Note, SlideIn};

use super::offset::Offsets;
use super::tone::Tone;
use crate::feel::{
    ACCENT_BOOST, GHOST_SCALE, HEAVY_ACCENT_BOOST, PALM_MUTE_DEPTH, SLIDE_IN_FRETS, SLIDE_IN_S,
};
use crate::{EventKind, Harmonic, Pick, PickStyle};

/// A tone that starts with a pick. `open` is the pitch of the open string.
pub fn picked(open: f64, string: usize, voice: usize, note: Note, at: f64, velocity: f64) -> Tone {
    let (fret, dead) = match note.fret {
        Fret::Number(fret) => (fret, false),
        Fret::Muted => (0, true),
    };
    let fretted = open + f64::from(fret);
    let harmonic = note
        .marks
        .harmonic
        .and_then(|written| harmonic(written, fret));
    let style = match note.marks.attack {
        Some(Attack::Tap) => PickStyle::Tap,
        Some(Attack::Slap) => PickStyle::Slap,
        Some(Attack::Pop) => PickStyle::Pop,
        None if matches!(note.marks.harmonic, Some(Written::Tapped { .. })) => PickStyle::Tap,
        None => PickStyle::Pick,
    };
    let mut pick = Pick {
        // A natural harmonic rings on the whole open string.
        pitch: match note.marks.harmonic {
            Some(Written::Natural) => open,
            _ => fretted,
        },
        velocity,
        mute: mute_depth(note),
        style,
        dead,
        harmonic,
    };
    let mut changes = Vec::new();
    let slide_from = match note.marks.slide_in {
        Some(SlideIn::Below) => -f64::from(SLIDE_IN_FRETS.min(fret)),
        Some(SlideIn::Above) => f64::from(SLIDE_IN_FRETS),
        None => 0.0,
    };
    if slide_from != 0.0 && !dead {
        pick.pitch = fretted + slide_from;
        changes.push((
            at,
            EventKind::Slide {
                pitch: fretted,
                over: SLIDE_IN_S,
            },
        ));
    }
    Tone {
        string,
        voice,
        start: at,
        end: at,
        pick,
        changes,
        hammered: None,
        offsets: Offsets::default(),
        fretted,
        raised: 0.0,
        fret,
        mute: pick.mute,
        vibrato: None,
        slide_out: None,
        scrape: note.marks.pick_scrape.filter(|_| !note.tied),
    }
}

/// The velocity of `note` where a plain one has `plain`.
pub fn strength(plain: f64, note: Note) -> f64 {
    let accent = match note.marks.accent {
        Some(Accent::Normal) => ACCENT_BOOST,
        Some(Accent::Heavy) => HEAVY_ACCENT_BOOST,
        None => 0.0,
    };
    let ghost = if note.marks.ghost { GHOST_SCALE } else { 1.0 };
    (plain + accent) * ghost
}

pub fn mute_depth(note: Note) -> f64 {
    if note.marks.palm_mute {
        PALM_MUTE_DEPTH
    } else {
        0.0
    }
}

/// The harmonic of a note on fret `fret`.
fn harmonic(written: Written, fret: u8) -> Option<Harmonic> {
    let touched = |above: u8| Harmonic::Touched { node: node(above) };
    match written {
        Written::Natural => (fret > 0).then(|| touched(fret)),
        Written::Artificial { touch } => Some(touched(touch.get())),
        Written::Tapped { fret: tapped } => tapped
            .get()
            .checked_sub(fret)
            .filter(|&above| above > 0)
            .map(touched),
        Written::Pinch => Some(Harmonic::Pinch),
        Written::Semi => Some(Harmonic::Semi),
        Written::Feedback => Some(Harmonic::Feedback),
    }
}

/// The node a finger touches `frets` above the sounding end, as a part of the length from the
/// bridge. The usual frets lie a little off their node; the finger finds it.
fn node(frets: u8) -> f64 {
    match frets {
        3 => 5.0 / 6.0,
        4 => 4.0 / 5.0,
        5 => 3.0 / 4.0,
        7 => 2.0 / 3.0,
        9 => 3.0 / 5.0,
        12 => 1.0 / 2.0,
        16 => 2.0 / 5.0,
        19 => 1.0 / 3.0,
        24 => 1.0 / 4.0,
        other => 2.0_f64.powf(-f64::from(other) / 12.0),
    }
}
