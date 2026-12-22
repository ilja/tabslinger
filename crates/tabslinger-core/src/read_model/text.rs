//! The get_bars text format: one line per item, every mark after what it belongs to.

use serde::Serialize;

use super::{BarView, BarsView, BeatView, NoteView, beat_view};
use crate::Sign;
use crate::{
    Accent, Attack, Beat, BeatMarks, CurvePoint, Fraction, Hairpin, Harmonic, LeftFinger, Mix,
    NoteMarks, RightFinger, SlideIn, SlideOut, Strum, TrackSound, Tremolo, TrillSpeed, Vibrato,
    Volume,
};

/// The get_bars text format, every line ends in "\n".
pub fn bars_text(view: &BarsView) -> String {
    let mut text = track_line(view);
    for bar in &view.bars {
        text.push_str(&bar_line(bar));
        for voice in &bar.voices {
            text.push_str(&format!("voice {}", voice.voice));
            if let Some(delta) = voice.fill {
                if delta < Fraction::ZERO {
                    text.push_str(&format!(" short {}", Fraction::ZERO - delta));
                } else if delta > Fraction::ZERO {
                    text.push_str(&format!(" long {delta}"));
                }
            }
            text.push('\n');
            for beat in &voice.beats {
                text.push_str(&format!("pos {} {}\n", beat.pos, beat_view_text(beat)));
            }
        }
    }
    text
}

/// "track 2 Rhythm sound distorted double-take volume 60 muted solo", with only the playback
/// settings that differ from a new track's.
fn track_line(view: &BarsView) -> String {
    let Mix {
        sound,
        double_take,
        volume,
        muted,
        solo,
    } = view.mix;
    let mut line = format!("track {} {}", view.track, view.name);
    if sound == TrackSound::Distorted {
        line.push_str(" sound distorted");
    }
    if double_take {
        line.push_str(" double-take");
    }
    if volume != Volume::default() {
        line.push_str(&format!(" volume {volume}"));
    }
    if muted {
        line.push_str(" muted");
    }
    if solo {
        line.push_str(" solo");
    }
    line.push('\n');
    line
}

/// One beat after its "pos": "length 1/4 notes 2:8 3:7", "length 1/8 tuplet 3:2 rest",
/// "duration 1/10 notes 1:0{pm}". Also the `was` text of a replaced beat.
pub fn beat_text(beat: &Beat) -> String {
    beat_view_text(&beat_view(beat, Fraction::ZERO))
}

/// "bar 1 meter 4/4 key E minor tempo 96 section Intro", with only what the view holds.
fn bar_line(bar: &BarView) -> String {
    let mut line = format!("bar {}", bar.bar);
    if let Some(meter) = bar.meter {
        line.push_str(&format!(" meter {}/{}", meter.numerator, meter.denominator));
    }
    if let Some(key) = &bar.key {
        line.push_str(&format!(" key {key}"));
    }
    if let Some(tempo) = bar.tempo_bpm {
        line.push_str(&format!(" tempo {tempo}"));
    }
    if bar.repeat_start {
        line.push_str(" repeat-start");
    }
    if let Some(count) = bar.repeat_end {
        line.push_str(&format!(" repeat-end x{count}"));
    }
    if !bar.ending.is_empty() {
        let numbers: Vec<String> = bar.ending.numbers().map(|n| n.to_string()).collect();
        line.push_str(&format!(" ending {}", numbers.join(",")));
    }
    if let Some(swing) = bar.swing {
        line.push_str(&format!(" swing {}", swing.name()));
    }
    for sign in [bar.start_sign.map(Sign::from), bar.end_sign.map(Sign::from)]
        .into_iter()
        .flatten()
    {
        line.push_str(&format!(" sign {}", sign.name()));
    }
    if let Some(section) = &bar.section {
        line.push_str(&format!(" section {section}"));
    }
    line.push('\n');
    line
}

fn beat_view_text(beat: &BeatView) -> String {
    let mut text = match beat.length {
        Some(length) => {
            let mut text = format!("length {length}");
            if beat.dots > 0 {
                text.push_str(&format!(" dots {}", beat.dots));
            }
            if !beat.tuplet.is_empty() {
                text.push_str(&format!(" tuplet {}", beat.tuplet));
            }
            text
        }
        None => format!("duration {}", beat.duration),
    };
    if beat.notes.is_empty() {
        text.push_str(" rest");
    } else {
        text.push_str(" notes");
        for note in &beat.notes {
            text.push(' ');
            text.push_str(&note_text(note));
        }
    }
    let marks = beat_marks(&beat.marks);
    if !marks.is_empty() {
        text.push_str(&format!(" beat{}", braced(&marks)));
    }
    text
}

fn beat_marks(marks: &BeatMarks) -> Vec<String> {
    [
        grace_text(marks),
        marks
            .whammy
            .map(|curve| format!("whammy {}", curve_text(curve.points()))),
        marks.tremolo.map(|speed| {
            let speed = match speed {
                Tremolo::Eighth => "1/8",
                Tremolo::Sixteenth => "1/16",
                Tremolo::ThirtySecond => "1/32",
            };
            format!("trem {speed}")
        }),
        marks.strum.map(|strum| match strum {
            Strum::Down => "strum down".to_string(),
            Strum::Up => "strum up".to_string(),
        }),
        marks
            .rasgueado
            .map(|pattern| format!("rasg {}", serde_name(&pattern))),
        marks
            .pick_stroke
            .map(|direction| format!("pick {}", serde_name(&direction))),
        marks
            .rake
            .map(|rake| format!("rake {} {}", serde_name(&rake.direction), rake.strings)),
        marks.arpeggio.map(|arpeggio| {
            let direction = serde_name(&arpeggio.direction);
            format!("arpeggio {direction} {}", serde_name(&arpeggio.speed))
        }),
        marks.dynamic.map(|level| serde_name(&level)),
        marks.hairpin.map(|hairpin| match hairpin {
            Hairpin::Crescendo => "cresc".to_string(),
            Hairpin::Diminuendo => "dim".to_string(),
        }),
        marks.fermata.then(|| "fermata".to_string()),
        marks.barre.map(|barre| {
            let half = if barre.half { "half " } else { "" };
            format!("{half}barre {}", barre.fret.get())
        }),
        marks.octave.map(|sign| sign.name().to_string()),
        marks.swell.map(|shape| {
            let joined = if marks.swell_joined { " joined" } else { "" };
            format!("swell {}{joined}", serde_name(&shape))
        }),
        marks.wah.map(|pedal| format!("wah {}", serde_name(&pedal))),
        marks
            .sound
            .map(|sound| format!("sound {}", serde_name(&sound))),
        marks
            .chord_name
            .as_ref()
            .map(|name| format!("chord {:?}", name.as_str())),
        marks
            .text
            .as_ref()
            .map(|text| format!("text {:?}", text.as_str())),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// "grace 3:5 1/32 legato, 3:7 1/32", with " on-beat" when they start on the beat.
fn grace_text(marks: &BeatMarks) -> Option<String> {
    if marks.grace.is_empty() {
        return None;
    }
    let notes: Vec<String> = marks
        .grace
        .iter()
        .map(|note| {
            let mut text = format!("{}:{} {}", note.string, note.fret, serde_name(&note.length));
            if let Some(transition) = note.transition {
                text.push(' ');
                text.push_str(&serde_name(&transition));
            }
            text
        })
        .collect();
    let on_beat = if marks.grace_on_beat { " on-beat" } else { "" };
    Some(format!("grace {}{on_beat}", notes.join(", ")))
}

/// The name a plain enum value has in the file and in MCP calls.
fn serde_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .expect("a plain enum serializes to text")
}

/// "0@0 4@6 4@12": quarter tones at twelfths of the note.
fn curve_text(points: &[CurvePoint]) -> String {
    points
        .iter()
        .map(|point| format!("{}@{}", point.quarter_tones, point.time))
        .collect::<Vec<_>>()
        .join(" ")
}

/// "2:8", tied "2:8~", marked "2:8~{pm; vib wide}".
fn note_text(note: &NoteView) -> String {
    let fret = note.fret.to_string();
    let tie = if note.tied { "~" } else { "" };
    format!(
        "{}:{fret}{tie}{}",
        note.string,
        braced(&note_marks(note.marks))
    )
}

fn braced(marks: &[String]) -> String {
    if marks.is_empty() {
        String::new()
    } else {
        format!("{{{}}}", marks.join("; "))
    }
}

fn note_marks(marks: NoteMarks) -> Vec<String> {
    let flag = |set: bool, name: &str| set.then(|| name.to_string());
    [
        flag(marks.legato, "legato"),
        marks
            .pick_scrape
            .map(|direction| format!("scrape {}", serde_name(&direction))),
        marks.slide_out.map(|slide| {
            let kind = match slide {
                SlideOut::Shift => "shift",
                SlideOut::Legato => "legato",
                SlideOut::Down => "down",
                SlideOut::Up => "up",
            };
            format!("slide {kind}")
        }),
        marks.slide_in.map(|slide| match slide {
            SlideIn::Below => "slide-in below".to_string(),
            SlideIn::Above => "slide-in above".to_string(),
        }),
        marks.vibrato.map(|width| match width {
            Vibrato::Slight => "vib slight".to_string(),
            Vibrato::Wide => "vib wide".to_string(),
        }),
        flag(marks.palm_mute, "pm"),
        flag(marks.let_ring, "let-ring"),
        flag(marks.ghost, "ghost"),
        flag(marks.staccato, "staccato"),
        marks.accent.map(|accent| match accent {
            Accent::Normal => "accent".to_string(),
            Accent::Heavy => "accent heavy".to_string(),
        }),
        marks.attack.map(|attack| match attack {
            Attack::Tap => "tap".to_string(),
            Attack::Slap => "slap".to_string(),
            Attack::Pop => "pop".to_string(),
        }),
        marks.trill.map(|trill| {
            let speed = match trill.speed {
                TrillSpeed::Sixteenth => "1/16",
                TrillSpeed::ThirtySecond => "1/32",
                TrillSpeed::SixtyFourth => "1/64",
            };
            format!("trill {} {speed}", trill.fret)
        }),
        marks.harmonic.map(|harmonic| match harmonic {
            Harmonic::Natural => "harm natural".to_string(),
            Harmonic::Artificial { touch } => format!("harm artificial {touch}"),
            Harmonic::Pinch => "harm pinch".to_string(),
            Harmonic::Tapped { fret } => format!("harm tapped {fret}"),
            Harmonic::Semi => "harm semi".to_string(),
            Harmonic::Feedback => "harm feedback".to_string(),
        }),
        marks
            .bend
            .map(|curve| format!("bend {}", curve_text(curve.points()))),
        marks.left_finger.map(|finger| {
            let name = match finger {
                LeftFinger::Thumb => "T",
                LeftFinger::Index => "1",
                LeftFinger::Middle => "2",
                LeftFinger::Ring => "3",
                LeftFinger::Little => "4",
            };
            format!("lh {name}")
        }),
        marks.right_finger.map(|finger| {
            let name = match finger {
                RightFinger::P => "p",
                RightFinger::I => "i",
                RightFinger::M => "m",
                RightFinger::A => "a",
                RightFinger::C => "c",
            };
            format!("rh {name}")
        }),
    ]
    .into_iter()
    .flatten()
    .collect()
}
