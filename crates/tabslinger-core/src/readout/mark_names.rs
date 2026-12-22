//! The techniques of one note and its beat, in words.

use crate::{
    Accent, Attack, Beat, BendCurve, Dynamic, Fret, Hairpin, Harmonic, LeftFinger, Note,
    RightFinger, SlideIn, SlideOut, Strum, Swell, TrackSound, Vibrato, Wah,
};

/// Names of the note's techniques, then the beat's. `next_fret` is the fret of the next note
/// on the string, which tells a hammer-on from a pull-off.
pub(super) fn mark_names(note: Option<Note>, beat: &Beat, next_fret: Option<Fret>) -> Vec<String> {
    let mut names = Vec::new();
    if let Some(note) = note {
        note_names(note, next_fret, &mut names);
    }
    beat_names(beat, &mut names);
    names
}

fn note_names(note: Note, next_fret: Option<Fret>, names: &mut Vec<String>) {
    let marks = note.marks;
    let mut add = |name: &str| names.push(name.to_string());
    if marks.legato {
        add(match (note.fret, next_fret) {
            (Fret::Number(from), Some(Fret::Number(to))) if to < from => "pull-off",
            _ => "hammer-on",
        });
    }
    if let Some(slide) = marks.slide_in {
        add(match slide {
            SlideIn::Below => "slide in from below",
            SlideIn::Above => "slide in from above",
        });
    }
    if let Some(slide) = marks.slide_out {
        add(match slide {
            SlideOut::Shift => "shift slide",
            SlideOut::Legato => "legato slide",
            SlideOut::Down => "slide out down",
            SlideOut::Up => "slide out up",
        });
    }
    if let Some(curve) = marks.bend {
        add(bend_name(curve));
    }
    if let Some(harmonic) = marks.harmonic {
        add(match harmonic {
            Harmonic::Natural => "natural harmonic",
            Harmonic::Artificial { .. } => "artificial harmonic",
            Harmonic::Pinch => "pinch harmonic",
            Harmonic::Tapped { .. } => "tapped harmonic",
            Harmonic::Semi => "semi harmonic",
            Harmonic::Feedback => "feedback",
        });
    }
    if let Some(width) = marks.vibrato {
        add(match width {
            Vibrato::Slight => "vibrato",
            Vibrato::Wide => "wide vibrato",
        });
    }
    if let Some(trill) = marks.trill {
        add(&format!("trill to {}", trill.fret));
    }
    if let Some(direction) = marks.pick_scrape {
        add(match direction {
            Strum::Down => "pick scrape down",
            Strum::Up => "pick scrape up",
        });
    }
    let flags = [
        (marks.palm_mute, "palm mute"),
        (marks.let_ring, "let ring"),
        (marks.ghost, "ghost note"),
        (marks.staccato, "staccato"),
    ];
    for (_, name) in flags.into_iter().filter(|(on, _)| *on) {
        add(name);
    }
    if let Some(accent) = marks.accent {
        add(match accent {
            Accent::Normal => "accent",
            Accent::Heavy => "heavy accent",
        });
    }
    if let Some(attack) = marks.attack {
        add(match attack {
            Attack::Tap => "tap",
            Attack::Slap => "slap",
            Attack::Pop => "pop",
        });
    }
    if let Some(finger) = marks.left_finger {
        add(match finger {
            LeftFinger::Thumb => "left thumb",
            LeftFinger::Index => "left finger 1",
            LeftFinger::Middle => "left finger 2",
            LeftFinger::Ring => "left finger 3",
            LeftFinger::Little => "left finger 4",
        });
    }
    if let Some(finger) = marks.right_finger {
        add(match finger {
            RightFinger::P => "right hand p",
            RightFinger::I => "right hand i",
            RightFinger::M => "right hand m",
            RightFinger::A => "right hand a",
            RightFinger::C => "right hand c",
        });
    }
}

/// "bend", "bend and release", "pre-bend" or "pre-bend and release".
fn bend_name(curve: BendCurve) -> &'static str {
    let points = curve.points();
    let pre = points[0].quarter_tones > 0;
    let releases = points
        .windows(2)
        .any(|pair| pair[1].quarter_tones < pair[0].quarter_tones);
    match (pre, releases) {
        (false, false) => "bend",
        (false, true) => "bend and release",
        (true, false) => "pre-bend",
        (true, true) => "pre-bend and release",
    }
}

fn beat_names(beat: &Beat, names: &mut Vec<String>) {
    let marks = &beat.marks;
    let mut add = |name: &str| names.push(name.to_string());
    match marks.grace.len() {
        0 => {}
        1 => add("grace note"),
        _ => add("grace notes"),
    }
    if marks.whammy.is_some() {
        add("whammy bar");
    }
    if marks.tremolo.is_some() {
        add("tremolo picking");
    }
    if let Some(strum) = marks.strum {
        add(match strum {
            Strum::Down => "strum down",
            Strum::Up => "strum up",
        });
    }
    if marks.rasgueado.is_some() {
        add("rasgueado");
    }
    if let Some(direction) = marks.pick_stroke {
        add(match direction {
            Strum::Down => "down stroke",
            Strum::Up => "up stroke",
        });
    }
    if let Some(rake) = marks.rake {
        add(match rake.direction {
            Strum::Down => "rake down",
            Strum::Up => "rake up",
        });
    }
    if let Some(arpeggio) = marks.arpeggio {
        add(match arpeggio.direction {
            Strum::Down => "arpeggio down",
            Strum::Up => "arpeggio up",
        });
    }
    if let Some(level) = marks.dynamic {
        add(match level {
            Dynamic::Ppp => "ppp",
            Dynamic::Pp => "pp",
            Dynamic::P => "p",
            Dynamic::Mp => "mp",
            Dynamic::Mf => "mf",
            Dynamic::F => "f",
            Dynamic::Ff => "ff",
            Dynamic::Fff => "fff",
        });
    }
    if let Some(hairpin) = marks.hairpin {
        add(match hairpin {
            Hairpin::Crescendo => "crescendo",
            Hairpin::Diminuendo => "diminuendo",
        });
    }
    if marks.fermata {
        add("fermata");
    }
    if let Some(barre) = marks.barre {
        add(&barre.label());
    }
    if let Some(sign) = marks.octave {
        add(sign.name());
    }
    if let Some(swell) = marks.swell {
        add(match swell {
            Swell::In => "volume swell in",
            Swell::Out => "volume swell out",
            Swell::Both => "volume swell in and out",
        });
    }
    if let Some(wah) = marks.wah {
        add(match wah {
            Wah::Open => "wah open",
            Wah::Closed => "wah closed",
            Wah::Off => "wah off",
        });
    }
    if let Some(sound) = marks.sound {
        add(match sound {
            TrackSound::Clean => "clean sound",
            TrackSound::Distorted => "distorted sound",
        });
    }
}
