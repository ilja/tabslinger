//! Beam and stem geometry for one bar, placed at known column x positions.

use crate::beams::{BeamGroupPlan, Direction, beat_address, normal_tip};
use crate::bravura;
use crate::draw_item::{DrawItem, LineRole, Point};
use crate::notation::PreparedVoice;
use crate::note_signs;

/// The beams and stems of one bar, in paint layers.
pub(crate) struct BarBeams {
    pub(crate) primary: Vec<DrawItem>,
    pub(crate) secondary: Vec<DrawItem>,
    pub(crate) stems: Vec<DrawItem>,
}

/// Build the beams and stems of one voice of a bar from the x of each of its beats.
pub(crate) fn draw_bar(bar_index: usize, bar: &PreparedVoice, beat_x: &[f64]) -> BarBeams {
    let count = bar.beats.len();
    let mut stem_lines: Vec<Option<(f64, f64, f64)>> = vec![None; count];
    for (index, beat) in bar.beats.iter().enumerate() {
        if let Some(stem) = beat.stem {
            stem_lines[index] = Some((beat_x[index] + stem.x, stem.from_y, stem.to_y));
        }
    }
    let mut primary = Vec::new();
    let mut secondary = Vec::new();
    for group in &bar.beam_groups {
        draw_group(
            bar_index,
            bar,
            beat_x,
            group,
            &mut stem_lines,
            &mut primary,
            &mut secondary,
        );
    }
    let mut stems = Vec::with_capacity(count);
    for (index, line) in stem_lines.iter().enumerate() {
        if let Some((x, from_y, to_y)) = *line {
            stems.push(DrawItem::Line {
                from: Point { x, y: from_y },
                to: Point { x, y: to_y },
                role: LineRole::Stem,
                thickness: bravura::STEM_THICKNESS,
                address: Some(beat_address(bar.voice, bar_index, index)),
            });
        }
    }
    BarBeams {
        primary,
        secondary,
        stems,
    }
}

struct Member {
    beat: usize,
    x: f64,
    near_y: f64,
    start_y: f64,
    beam_count: usize,
    /// How much further the stem reaches to hold tremolo strokes.
    longer: f64,
}

fn draw_group(
    bar_index: usize,
    bar: &PreparedVoice,
    beat_x: &[f64],
    group: &BeamGroupPlan,
    stem_lines: &mut [Option<(f64, f64, f64)>],
    primary: &mut Vec<DrawItem>,
    secondary: &mut Vec<DrawItem>,
) {
    let members: Vec<Member> = group
        .beats
        .clone()
        .map(|index| {
            let beat = &bar.beats[index];
            let anchor = beat.stem_anchor.expect("beamed beat has a stem anchor");
            Member {
                beat: index,
                x: beat_x[index] + anchor.centre_x,
                near_y: anchor.near_y,
                start_y: anchor.start_y,
                beam_count: beat.beam_count,
                longer: note_signs::extra_stem(
                    beat.strokes,
                    note_signs::beam_depth(beat.beam_count),
                ),
            }
        })
        .collect();
    if members.len() < 2 {
        return;
    }
    let direction = group.direction;
    let q = direction.q();
    let x0 = members[0].x;
    let xn = members[members.len() - 1].x;
    let span = xn - x0;
    let near_rise = 0.5 * (members[members.len() - 1].near_y - members[0].near_y);
    let slope = if span.abs() < 1e-12 {
        0.0
    } else {
        near_rise.clamp(-1.0, 1.0) / span
    };
    let extra =
        q * 0.75 * f64::from(u32::try_from(group.max_beam_count.saturating_sub(2)).unwrap_or(0));
    let candidates: Vec<f64> = members
        .iter()
        .map(|member| {
            normal_tip(member.near_y, direction) + extra + q * member.longer
                - slope * (member.x - x0)
        })
        .collect();
    let c = match direction {
        Direction::Up => candidates.iter().copied().fold(f64::INFINITY, f64::min),
        Direction::Down => candidates.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    };
    for member in &members {
        let tip = c + slope * (member.x - x0);
        stem_lines[member.beat] = Some((member.x, member.start_y, tip));
    }
    let half_stem = bravura::STEM_THICKNESS / 2.0;
    let x_left = x0 - half_stem;
    let x_right = xn + half_stem;
    primary.push(beam_item(
        bar.voice,
        bar_index,
        members[0].beat,
        c,
        slope,
        x0,
        x_left,
        x_right,
        0,
        direction,
    ));
    for level in 1..group.max_beam_count {
        let mut pos = 0;
        while pos < members.len() {
            if members[pos].beam_count <= level {
                pos += 1;
                continue;
            }
            let start = pos;
            let mut end = pos;
            while end + 1 < members.len() && members[end + 1].beam_count > level {
                end += 1;
            }
            if end > start {
                let x_left = members[start].x - half_stem;
                let x_right = members[end].x + half_stem;
                secondary.push(beam_item(
                    bar.voice,
                    bar_index,
                    members[start].beat,
                    c,
                    slope,
                    x0,
                    x_left,
                    x_right,
                    level,
                    direction,
                ));
            } else {
                let owner = &members[pos];
                let (neighbour, points_left) = if pos > 0 {
                    (&members[pos - 1], true)
                } else {
                    (&members[pos + 1], false)
                };
                let distance = (neighbour.x - owner.x).abs();
                let length = (0.5 * distance).min(1.0);
                let (x_left, x_right) = if points_left {
                    let outer = owner.x + half_stem;
                    (outer - length, outer)
                } else {
                    let outer = owner.x - half_stem;
                    (outer, outer + length)
                };
                secondary.push(beam_item(
                    bar.voice, bar_index, owner.beat, c, slope, x0, x_left, x_right, level,
                    direction,
                ));
            }
            pos = end + 1;
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "one beam polygon is defined by its group line, span, level and direction"
)]
fn beam_item(
    voice: usize,
    bar_index: usize,
    beat: usize,
    c: f64,
    slope: f64,
    x0: f64,
    x_left: f64,
    x_right: f64,
    level: usize,
    direction: Direction,
) -> DrawItem {
    let q = direction.q();
    let level_step = bravura::BEAM_THICKNESS + bravura::BEAM_SPACING;
    let thickness = bravura::BEAM_THICKNESS;
    let outer = |x: f64| {
        c + slope * (x - x0) - q * level_step * f64::from(u32::try_from(level).unwrap_or(0))
    };
    let outer_left = outer(x_left);
    let outer_right = outer(x_right);
    let inner_left = outer_left - q * thickness;
    let inner_right = outer_right - q * thickness;
    let corners = [
        Point {
            x: x_left,
            y: outer_left.min(inner_left),
        },
        Point {
            x: x_right,
            y: outer_right.min(inner_right),
        },
        Point {
            x: x_right,
            y: outer_right.max(inner_right),
        },
        Point {
            x: x_left,
            y: outer_left.max(inner_left),
        },
    ];
    DrawItem::Beam {
        corners,
        address: Some(beat_address(voice, bar_index, beat)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notation::{PreparedVoice, prepare_voice};
    use tabslinger_core::{
        Address, Bar, Beat, BeatContent, Duration, Fret, Key, Note, TimeSignature, Tuning, Voice,
    };

    fn beat(denominator: i64, content: BeatContent) -> Beat {
        Beat {
            duration: Duration::plain(denominator),
            content,
            marks: Default::default(),
        }
    }

    fn note_at(string: u8, fret: u8, denominator: i64) -> Beat {
        beat(
            denominator,
            BeatContent::Notes {
                first: Note::new(string, Fret::Number(fret)),
                others: Vec::new(),
            },
        )
    }

    fn rest_beat(denominator: i64) -> Beat {
        beat(denominator, BeatContent::Rest)
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            voices: vec![Voice { beats }],
        }
    }

    fn meter(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
        }
    }

    fn prepared(beats: Vec<Beat>) -> PreparedVoice {
        prepare_voice(
            &bar(beats),
            TimeSignature::COMMON,
            Tuning::STANDARD,
            Key::E_MINOR,
        )
    }

    fn whole(bar: usize, beat: usize) -> Address {
        Address {
            track: 0,
            bar,
            voice: 0,
            beat,
            string: None,
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    fn line_x(item: &DrawItem) -> f64 {
        match item {
            DrawItem::Line { from, .. } => from.x,
            _ => panic!("expected a line"),
        }
    }

    fn beam_corners(item: &DrawItem) -> ([Point; 4], Address) {
        match item {
            DrawItem::Beam { corners, address } => (*corners, address.unwrap()),
            _ => panic!("expected a beam"),
        }
    }

    #[test]
    fn mixed_sixteenths_get_stubs_toward_their_neighbour() {
        // 1/16 + 1/8 + 1/16 = 1/4, one unit.
        let bar_prepared = prepared(vec![note_at(6, 0, 16), note_at(6, 0, 8), note_at(6, 0, 16)]);
        assert_eq!(bar_prepared.beam_groups.len(), 1);
        assert_eq!(bar_prepared.beam_groups[0].beats, 0..3);
        let beat_x = [10.0, 20.0, 30.0];
        let drawing = draw_bar(0, &bar_prepared, &beat_x);
        assert_eq!(drawing.primary.len(), 1);
        assert_eq!(drawing.secondary.len(), 2);
        assert_eq!(drawing.stems.len(), 3);
        let stem_x: Vec<f64> = drawing.stems.iter().map(line_x).collect();
        assert!(bar_prepared.beats.iter().all(|beat| beat.flag.is_none()));

        let (primary, primary_address) = beam_corners(&drawing.primary[0]);
        assert_eq!(primary_address, whole(0, 0));
        assert_close(primary[0].x, stem_x[0] - 0.06);
        assert_close(primary[1].x, stem_x[2] + 0.06);
        assert_close(primary[3].y - primary[0].y, 0.50);
        assert_close(primary[2].y - primary[1].y, 0.50);
        let slope = (primary[1].y - primary[0].y) / (primary[1].x - primary[0].x);

        // Beat 0 points right toward beat 1; start at the outer (left) side of its stem.
        let (right_stub, right_address) = beam_corners(&drawing.secondary[0]);
        assert_eq!(right_address, whole(0, 0));
        assert_close(right_stub[0].x, stem_x[0] - 0.06);
        assert_close(right_stub[1].x, right_stub[0].x + 1.0);
        assert_close(
            (right_stub[1].y - right_stub[0].y) / (right_stub[1].x - right_stub[0].x),
            slope,
        );
        assert_close(right_stub[0].y, primary[0].y + 0.75);
        assert_close(right_stub[3].y, primary[0].y + 1.25);

        // Beat 2 points left toward beat 1; start at the outer (right) side of its stem.
        let (left_stub, left_address) = beam_corners(&drawing.secondary[1]);
        assert_eq!(left_address, whole(0, 2));
        assert_close(left_stub[1].x, stem_x[2] + 0.06);
        assert_close(left_stub[0].x, left_stub[1].x - 1.0);

        // A nearby neighbour caps the stub at half the neighbour distance.
        let near_x = [10.0, 10.8, 20.0];
        let capped = draw_bar(0, &bar_prepared, &near_x);
        let capped_x: Vec<f64> = capped.stems.iter().map(line_x).collect();
        let (stub, address) = beam_corners(&capped.secondary[0]);
        assert_eq!(address, whole(0, 0));
        assert_close(stub[0].x, capped_x[0] - 0.06);
        assert_close(stub[1].x - stub[0].x, 0.4);
    }

    #[test]
    fn compound_groups_beam_three_and_rest_breaks_stop_beams() {
        let six = bar((0..6).map(|_| note_at(6, 0, 8)).collect());
        let prepared = prepare_voice(&six, meter(6, 8), Tuning::STANDARD, Key::E_MINOR);
        assert_eq!(prepared.beam_groups.len(), 2);
        assert_eq!(prepared.beam_groups[0].beats, 0..3);
        assert_eq!(prepared.beam_groups[1].beats, 3..6);
        let beat_x = [10.0, 12.0, 14.0, 20.0, 22.0, 24.0];
        let drawing = draw_bar(0, &prepared, &beat_x);
        assert_eq!(drawing.primary.len(), 2);
        assert!(drawing.secondary.is_empty());
        assert_eq!(drawing.stems.len(), 6);
        assert!(prepared.beats.iter().all(|beat| beat.flag.is_none()));
        for (index, expected_beat) in [0usize, 3].into_iter().enumerate() {
            let (corners, address) = beam_corners(&drawing.primary[index]);
            assert_eq!(address, whole(0, expected_beat));
            let first_x = line_x(&drawing.stems[expected_beat]);
            let last_x = line_x(&drawing.stems[expected_beat + 2]);
            assert_close(corners[0].x, first_x - 0.06);
            assert_close(corners[1].x, last_x + 0.06);
        }

        let resting = bar(vec![
            note_at(6, 0, 8),
            note_at(6, 0, 8),
            rest_beat(8),
            note_at(6, 0, 8),
        ]);
        let prepared = prepare_voice(
            &resting,
            TimeSignature::COMMON,
            Tuning::STANDARD,
            Key::E_MINOR,
        );
        assert_eq!(prepared.beam_groups.len(), 1);
        assert_eq!(prepared.beam_groups[0].beats, 0..2);
        let drawing = draw_bar(0, &prepared, &[10.0, 14.0, 18.0, 22.0]);
        assert_eq!(drawing.primary.len(), 1);
        assert_eq!(drawing.stems.len(), 3);
        assert_eq!(beam_corners(&drawing.primary[0]).1, whole(0, 0));
        assert!(prepared.beats[2].stem.is_none());
        assert!(prepared.beats[2].rest.is_some());
        // The isolated eighth after the rest gets a flag, not a beam.
        assert_eq!(prepared.beats[3].flag.unwrap().codepoint, '\u{E240}');
        assert!(prepared.beats[0].flag.is_none());
        assert!(prepared.beats[1].flag.is_none());
    }
}
