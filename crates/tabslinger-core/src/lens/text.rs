//! What a lens says about its target: the place in its title, pitches along a curve and the
//! time axis under it.

use crate::readout::sounding_name;
use crate::{CurvePoint, CurveTab, Fraction, Fret, LensTargets, Song, TargetBeat, TargetNote};

const QUARTERS_PER_TONE: i16 = 4;
const TIME_STEPS: f64 = 12.0;

/// "string 2 · fret 10", or "5 notes" for a selection.
pub fn note_place(targets: &LensTargets) -> String {
    if targets.selection {
        return counted(targets.notes.len(), "note");
    }
    let Some(TargetNote { note, .. }) = targets.note() else {
        return String::new();
    };
    match note.fret {
        Fret::Number(fret) => format!("string {} · fret {fret}", note.string),
        Fret::Muted => format!("string {} · dead note", note.string),
    }
}

/// "bar 6 · beat 2", or "3 beats" for a selection.
pub fn beat_place(targets: &LensTargets, song: &Song) -> String {
    if targets.selection {
        return counted(targets.beats.len(), "beat");
    }
    shown_beat_place(targets, song)
}

/// "bar 6 · beat 2" of the beat the lens shows, for a lens that changes only that one.
pub fn shown_beat_place(targets: &LensTargets, song: &Song) -> String {
    let Some(TargetBeat { at, .. }) = targets.beat() else {
        return String::new();
    };
    let denominator = song
        .bars
        .get(at.bar as usize - 1)
        .map_or(4, |bar| i64::from(bar.meter.denominator));
    let beat = (at.pos * Fraction::new(denominator, 1)).as_f64().floor() as i64 + 1;
    format!("bar {} · beat {beat}", at.bar)
}

fn counted(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        _ => format!("{count} {thing}s"),
    }
}

/// A bend or whammy height: "0", "¼", "½", "Full", "1½", "−2".
pub fn pitch_label(tab: CurveTab, quarter_tones: i8) -> String {
    let quarters = i16::from(quarter_tones);
    if tab == CurveTab::Bend && quarters == QUARTERS_PER_TONE {
        return "Full".to_string();
    }
    let sign = if quarters < 0 { "−" } else { "" };
    let tones = quarters.abs() / QUARTERS_PER_TONE;
    let part = ["", "¼", "½", "¾"][(quarters.abs() % QUARTERS_PER_TONE) as usize];
    match (tones, part) {
        (0, "") => "0".to_string(),
        (0, part) => format!("{sign}{part}"),
        (tones, part) => format!("{sign}{tones}{part}"),
    }
}

/// The pitches the curve passes, such as "A4 → B4 → A4" for the sounding note, or the
/// heights in tones for the whammy bar.
pub fn curve_path(
    tab: CurveTab,
    points: &[CurvePoint],
    targets: &LensTargets,
    song: &Song,
) -> String {
    let mut heights: Vec<i8> = points.iter().map(|point| point.quarter_tones).collect();
    heights.dedup();
    let names: Vec<String> = heights
        .into_iter()
        .map(|height| match tab {
            CurveTab::Bend => {
                bent_pitch(targets, song, height).unwrap_or_else(|| pitch_label(tab, height))
            }
            CurveTab::Whammy => pitch_label(tab, height),
        })
        .collect();
    names.join(" → ")
}

/// The sounding name of the shown note raised by `quarter_tones`.
fn bent_pitch(targets: &LensTargets, song: &Song, quarter_tones: i8) -> Option<String> {
    let target = targets.note()?;
    let track = song.tracks.get(target.at.track as usize - 1)?;
    let key = song.bars.get(target.at.bar as usize - 1)?.key;
    let midi = i16::from(track.sounding_tuning().sounding_midi(target.note)?);
    let raised = u8::try_from(midi + i16::from(quarter_tones) / 2)
        .ok()
        .filter(|&midi| midi <= 127)?;
    let between = if quarter_tones % 2 == 0 { "" } else { "+¼" };
    Some(format!("{}{between}", sounding_name(key.spell(raised))))
}

/// Where a note lies in its bar, to name the times of a curve over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeAxis {
    /// Beats from the bar's start to the note's start and end, counted from beat 1.
    start: f64,
    end: f64,
}

impl TimeAxis {
    pub fn of(targets: &LensTargets, song: &Song) -> Self {
        let span = targets.beat().and_then(|target| {
            let meter = song.bars.get(target.at.bar as usize - 1)?.meter;
            let beats = Fraction::new(i64::from(meter.denominator), 1);
            let start = (target.at.pos * beats).as_f64() + 1.0;
            let end = start + (target.beat.duration.length() * beats).as_f64();
            Some(Self { start, end })
        });
        span.unwrap_or(Self {
            start: 1.0,
            end: 2.0,
        })
    }

    /// "beat 3.25" at `time` twelfths of the note.
    pub fn beat_text(&self, time: f64) -> String {
        let beat = self.start + (self.end - self.start) * time / TIME_STEPS;
        let rounded = (beat * 100.0).round() / 100.0;
        format!("beat {rounded}")
    }

    /// The labels under the curve, each at its time in twelfths: the start, the beats that
    /// begin inside the note, and the end.
    pub fn marks(&self) -> Vec<(f64, String)> {
        let first = self.start.floor() as i64 + 1;
        let inside = (first..)
            .take_while(|&beat| (beat as f64) < self.end)
            .map(|beat| {
                let time = (beat as f64 - self.start) / (self.end - self.start) * TIME_STEPS;
                (time, format!("beat {beat}"))
            });
        let mut marks = vec![(0.0, self.beat_text(0.0))];
        marks.extend(inside);
        marks.push((TIME_STEPS, "end of note".to_string()));
        marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BendCurve;
    use crate::lens::test_song::session_at;
    use crate::sample_song;

    fn half_note() -> LensTargets {
        LensTargets::of(&session_at(5, Fraction::new(1, 4), 2))
    }

    #[test]
    fn the_title_names_the_note_and_the_pitches_of_its_bend() {
        let targets = half_note();
        assert_eq!(note_place(&targets), "string 2 · fret 10");
        assert_eq!(beat_place(&targets, &sample_song()), "bar 6 · beat 2");
        let points = BendCurve::bend_release();
        let path = curve_path(CurveTab::Bend, points.points(), &targets, &sample_song());
        assert_eq!(path, "A4 → B4 → A4");
        let half = BendCurve::half();
        let path = curve_path(CurveTab::Bend, half.points(), &targets, &sample_song());
        assert_eq!(path, "A4 → B♭4");
    }

    #[test]
    fn a_one_beat_lens_names_its_beat_within_a_selection() {
        let mut session = session_at(5, Fraction::ZERO, 3);
        let anchor = session.cursor();
        session.select_range(anchor, session.cursor_at(5, 1, None));
        let targets = LensTargets::of(&session);
        assert_eq!(beat_place(&targets, &sample_song()), "2 beats");
        assert_eq!(shown_beat_place(&targets, &sample_song()), "bar 6 · beat 2");
    }

    #[test]
    fn the_time_axis_names_the_beats_the_note_covers() {
        let axis = TimeAxis::of(&half_note(), &sample_song());
        let marks: Vec<(f64, String)> = axis.marks();
        assert_eq!(
            marks,
            [
                (0.0, "beat 2".to_string()),
                (6.0, "beat 3".to_string()),
                (12.0, "end of note".to_string()),
            ]
        );
        assert_eq!(axis.beat_text(9.0), "beat 3.5");
    }

    #[test]
    fn heights_read_as_parts_of_a_tone() {
        let label = |quarters| pitch_label(CurveTab::Bend, quarters);
        assert_eq!(
            [label(0), label(1), label(4), label(6), label(8)],
            ["0", "¼", "Full", "1½", "2"]
        );
        assert_eq!(pitch_label(CurveTab::Whammy, -4), "−1");
        assert_eq!(pitch_label(CurveTab::Whammy, -2), "−½");
    }
}
