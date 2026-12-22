//! Beam groups, stem directions, stems, flags and beams.

use std::ops::Range;

use tabslinger_core::{
    Address, Beat, BeatContent, Fraction, TimeSignature, TupletGroup, Voice, tuplet_groups,
};

use crate::bravura;
use crate::metrics::M;
use crate::note_layout::PlacedHead;
use crate::note_signs;

/// The direction a stem points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Direction {
    Up,
    Down,
}

impl Direction {
    /// The vertical sign toward the stem tip.
    pub(crate) fn q(self) -> f64 {
        match self {
            Direction::Up => -1.0,
            Direction::Down => 1.0,
        }
    }
}

/// One beat's beam grouping data.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BeatBeam {
    pub(crate) direction: Option<Direction>,
    pub(crate) beam_count: usize,
    pub(crate) beamed: bool,
    /// Tremolo strokes on the stem.
    pub(crate) strokes: usize,
}

/// The beam plan of one bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BarBeamPlan {
    pub(crate) beats: Vec<BeatBeam>,
    pub(crate) groups: Vec<BeamGroupPlan>,
    pub(crate) tuplets: Vec<TupletPlan>,
}

/// One tuplet group and how its sign stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TupletPlan {
    pub(crate) group: TupletGroup,
    /// The stem side, where the number goes.
    pub(crate) direction: Direction,
    /// One beam covers exactly the group, so the number needs no bracket.
    pub(crate) beamed: bool,
}

/// What holds a run of beamed beats together.
#[derive(Clone, Copy, Eq, PartialEq)]
enum BeamKey {
    /// The innermost tuplet group, by index.
    Tuplet(usize),
    /// A unit of the meter.
    Unit(usize),
}

/// A beamed group of consecutive beats in one bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BeamGroupPlan {
    pub(crate) direction: Direction,
    pub(crate) beats: Range<usize>,
    pub(crate) max_beam_count: usize,
}

/// A single stem line, with x relative to its column when prepared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StemLayout {
    pub(crate) x: f64,
    pub(crate) from_y: f64,
    pub(crate) to_y: f64,
}

/// An isolated flagged note's flag glyph.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FlagLayout {
    pub(crate) codepoint: char,
    pub(crate) pen_x: f64,
    pub(crate) pen_y: f64,
    pub(crate) ink_width: f64,
}

/// The parts of a beamed beat that beam geometry needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct StemAnchor {
    pub(crate) centre_x: f64,
    pub(crate) start_y: f64,
    pub(crate) near_y: f64,
}

/// A single beat's stem and optional flag.
pub(crate) struct SingleStem {
    pub(crate) stem: StemLayout,
    pub(crate) flag: Option<FlagLayout>,
}

/// Group the beats of one voice of a bar into beam groups and choose each stem's direction.
/// `side` sets every direction, for a voice that shares its bar.
pub(crate) fn plan_bar(
    voice: &Voice,
    meter: TimeSignature,
    beat_steps: &[Vec<i16>],
    side: Option<Direction>,
) -> BarBeamPlan {
    let beats = voice.beats.as_slice();
    let tuplets = tuplet_groups(voice);
    let count = beats.len();
    let mut plans = vec![
        BeatBeam {
            direction: None,
            beam_count: 0,
            beamed: false,
            strokes: 0,
        };
        count
    ];
    if count == 0 {
        return BarBeamPlan {
            beats: plans,
            groups: Vec::new(),
            tuplets: Vec::new(),
        };
    }
    let mut starts = Vec::with_capacity(count);
    let mut elapsed = Fraction::ZERO;
    for (index, beat) in beats.iter().enumerate() {
        plans[index].beam_count = if matches!(beat.content, BeatContent::Rest) {
            0
        } else {
            beam_count(beat)
        };
        plans[index].strokes = note_signs::strokes(beat);
        starts.push(elapsed);
        elapsed = elapsed + beat.duration.length();
    }
    let unit = grouping_unit(meter);
    let mut keys: Vec<Option<BeamKey>> = vec![None; count];
    for index in 0..count {
        let beat = &beats[index];
        if matches!(beat.content, BeatContent::Rest) || plans[index].beam_count == 0 {
            continue;
        }
        let (unit_index, unit_end) = unit_containing(starts[index], unit);
        keys[index] = match innermost(&tuplets, index) {
            Some(group) => Some(BeamKey::Tuplet(group)),
            None => (starts[index] + beat.duration.length() <= unit_end)
                .then_some(BeamKey::Unit(unit_index)),
        };
    }
    let mut groups = Vec::new();
    let mut index = 0;
    while index < count {
        if matches!(beats[index].content, BeatContent::Rest) {
            index += 1;
            continue;
        }
        let mut end = index + 1;
        if let Some(key) = keys[index] {
            // No beam runs over the x's of a rake.
            while end < count && keys[end] == Some(key) && beats[end].raked_strings().is_empty() {
                end += 1;
            }
        }
        // All beats of a tuplet share their stem direction, so its sign has one side.
        let spanned = outermost(&tuplets, index).unwrap_or(index..end);
        let direction = side.unwrap_or_else(|| group_direction(beat_steps, spanned));
        for plan in &mut plans[index..end] {
            plan.direction = Some(direction);
        }
        if end - index >= 2 {
            let max_beam_count = plans[index..end]
                .iter()
                .map(|plan| plan.beam_count)
                .max()
                .unwrap_or(0);
            for plan in &mut plans[index..end] {
                plan.beamed = true;
            }
            groups.push(BeamGroupPlan {
                direction,
                beats: index..end,
                max_beam_count,
            });
        }
        index = end;
    }
    let tuplets = tuplets
        .iter()
        .map(|&group| plan_tuplet(group, &tuplets, beat_steps, &groups, side))
        .collect();
    BarBeamPlan {
        beats: plans,
        groups,
        tuplets,
    }
}

/// Prepare a stem and, for an isolated flagged beat, its flag.
pub(crate) fn single_stem(
    heads: &[PlacedHead],
    direction: Direction,
    beam_count: usize,
    strokes: usize,
) -> Option<SingleStem> {
    let base = stem_anchor(heads, direction)?;
    let longer = note_signs::extra_stem(strokes, note_signs::flag_depth(beam_count));
    let tip = normal_tip(base.near_y, direction) + direction.q() * longer;
    let mut flag = None;
    let to_y = if beam_count > 0 {
        let spec = &bravura::FLAGS[beam_count - 1];
        let (codepoint, anchor_y, ink_width) = match direction {
            Direction::Up => (spec.up, spec.stem_up_nw_y, spec.up_ink_width),
            Direction::Down => (spec.down, spec.stem_down_sw_y, spec.down_ink_width),
        };
        let half_stem = bravura::STEM_THICKNESS / 2.0;
        flag = Some(FlagLayout {
            codepoint,
            pen_x: base.centre_x - half_stem,
            pen_y: tip,
            ink_width,
        });
        tip - anchor_y
    } else {
        tip
    };
    Some(SingleStem {
        stem: StemLayout {
            x: base.centre_x,
            from_y: base.start_y,
            to_y,
        },
        flag,
    })
}

/// The stem centre and start of a beat.
pub(crate) fn stem_anchor(heads: &[PlacedHead], direction: Direction) -> Option<StemAnchor> {
    let min_y = heads
        .iter()
        .map(|head| head.y)
        .fold(f64::INFINITY, f64::min);
    let max_y = heads
        .iter()
        .map(|head| head.y)
        .fold(f64::NEG_INFINITY, f64::max);
    let (near_y, far_y) = match direction {
        Direction::Up => (min_y, max_y),
        Direction::Down => (max_y, min_y),
    };
    let far = heads
        .iter()
        .find(|head| !head.displaced && (head.y - far_y).abs() < 1e-9)?;
    let anchor = match direction {
        Direction::Up => far.glyph.stem_up_se?,
        Direction::Down => far.glyph.stem_down_nw?,
    };
    let q = direction.q();
    Some(StemAnchor {
        near_y,
        centre_x: far.pen_x + anchor.0 + q * bravura::STEM_THICKNESS / 2.0,
        start_y: far_y - anchor.1,
    })
}

pub(crate) fn normal_tip(near_y: f64, direction: Direction) -> f64 {
    let tip = near_y + direction.q() * 3.5;
    match direction {
        Direction::Up => tip.min(M),
        Direction::Down => tip.max(M),
    }
}

fn beam_count(beat: &Beat) -> usize {
    crate::notation::graphics_index(beat.duration.base).saturating_sub(2)
}

/// The unit that beamed beats group into: three of the meter's denominator for compound
/// signatures, otherwise one of the denominator.
fn grouping_unit(meter: TimeSignature) -> Fraction {
    let denominator = i64::from(meter.denominator);
    if meter.numerator >= 6 && meter.numerator.is_multiple_of(3) && meter.denominator >= 8 {
        Fraction::new(3, denominator)
    } else {
        Fraction::new(1, denominator)
    }
}

/// The unit index holding `start` and the exclusive end of that unit.
fn unit_containing(start: Fraction, unit: Fraction) -> (usize, Fraction) {
    let mut index = 0;
    let mut end = unit;
    while start >= end {
        end = end + unit;
        index += 1;
    }
    (index, end)
}

/// The index of the deepest tuplet group that holds beat `index`.
fn innermost(tuplets: &[TupletGroup], index: usize) -> Option<usize> {
    tuplets
        .iter()
        .enumerate()
        .filter(|(_, group)| beats_of(group).contains(&index))
        .max_by_key(|(_, group)| group.level)
        .map(|(position, _)| position)
}

/// The beats of the outermost tuplet group that holds beat `index`.
fn outermost(tuplets: &[TupletGroup], index: usize) -> Option<Range<usize>> {
    tuplets
        .iter()
        .find(|group| group.level == 0 && beats_of(group).contains(&index))
        .map(beats_of)
}

fn beats_of(group: &TupletGroup) -> Range<usize> {
    group.first_beat..group.last_beat + 1
}

fn plan_tuplet(
    group: TupletGroup,
    tuplets: &[TupletGroup],
    beat_steps: &[Vec<i16>],
    beams: &[BeamGroupPlan],
    side: Option<Direction>,
) -> TupletPlan {
    let spanned = outermost(tuplets, group.first_beat).unwrap_or_else(|| beats_of(&group));
    // A group of rests alone has its number above.
    let rests_only = beat_steps
        .get(spanned.clone())
        .is_none_or(|steps| steps.iter().all(Vec::is_empty));
    let direction = side.unwrap_or_else(|| {
        if rests_only {
            Direction::Up
        } else {
            group_direction(beat_steps, spanned)
        }
    });
    TupletPlan {
        group,
        direction,
        beamed: beams.iter().any(|beam| beam.beats == beats_of(&group)),
    }
}

fn group_direction(beat_steps: &[Vec<i16>], range: Range<usize>) -> Direction {
    let mut min_step = i16::MAX;
    let mut max_step = i16::MIN;
    for index in range {
        if let Some(steps) = beat_steps.get(index) {
            for &step in steps {
                min_step = min_step.min(step);
                max_step = max_step.max(step);
            }
        }
    }
    if min_step > max_step {
        return Direction::Down;
    }
    if i32::from(max_step) - 4 > 4 - i32::from(min_step) {
        Direction::Up
    } else {
        Direction::Down
    }
}

/// The address of a whole beat. The layout stamps the track on every item at its end.
pub(crate) fn beat_address(voice: usize, bar: usize, beat: usize) -> Address {
    Address {
        track: 0,
        bar,
        voice,
        beat,
        string: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw_item::DrawItem;
    use crate::notation::PreparedVoice;
    use crate::notation::prepare_voice;
    use crate::note_layout::{RawHead, place_heads};
    use tabslinger_core::{
        Accidental, Address, Bar, Beat, BeatContent, Duration, Fret, Key, Note, TimeSignature,
        Tuning, Voice,
    };

    fn beat(denominator: i64, content: BeatContent) -> Beat {
        Beat {
            duration: Duration::plain(denominator),
            content,
            marks: Default::default(),
        }
    }

    fn note_beat(denominator: i64) -> Beat {
        beat(
            denominator,
            BeatContent::Notes {
                first: Note::new(1, Fret::Number(0)),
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

    fn steps(values: &[&[i16]]) -> Vec<Vec<i16>> {
        values.iter().map(|row| row.to_vec()).collect()
    }

    fn meter(numerator: u8, denominator: u8) -> TimeSignature {
        TimeSignature {
            numerator,
            denominator,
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

    fn directions(bar: &Bar, beat_steps: &[Vec<i16>]) -> Vec<Option<Direction>> {
        plan_bar(&bar.voices[0], TimeSignature::COMMON, beat_steps, None)
            .beats
            .into_iter()
            .map(|beat| beat.direction)
            .collect()
    }

    #[test]
    fn direction_compares_distance_from_the_middle_line() {
        let beats = vec![note_beat(8), note_beat(8)];
        let bar = bar(beats);
        // Steps 7 and 5 extend further below the middle than above: up.
        let up = directions(&bar, &steps(&[&[7], &[5]]));
        assert_eq!(up, vec![Some(Direction::Up), Some(Direction::Up)]);
        // Steps 3 and 0 extend further above the middle: down.
        let down = directions(&bar, &steps(&[&[3], &[0]]));
        assert_eq!(down, vec![Some(Direction::Down), Some(Direction::Down)]);
        // A tie points down.
        let tied = directions(&bar, &steps(&[&[2], &[6]]));
        assert_eq!(tied, vec![Some(Direction::Down), Some(Direction::Down)]);
    }

    #[test]
    fn rests_and_long_notes_break_groups() {
        let beats = vec![note_beat(8), rest_beat(8), note_beat(8), note_beat(8)];
        let rest_bar = bar(beats);
        let plan = plan_bar(
            &rest_bar.voices[0],
            TimeSignature::COMMON,
            &steps(&[&[7], &[], &[7], &[7]]),
            None,
        );
        let directions: Vec<Option<Direction>> =
            plan.beats.iter().map(|beat| beat.direction).collect();
        assert_eq!(directions[0], Some(Direction::Up));
        assert_eq!(directions[1], None);
        assert_eq!(directions[2], Some(Direction::Up));
        assert_eq!(directions[3], Some(Direction::Up));
        // The rest breaks the run: only beats 2 and 3 share a unit and beam count.
        assert_eq!(plan.groups.len(), 1);
        assert_eq!(plan.groups[0].beats, 2..4);

        let beats = vec![
            note_beat(8),
            note_beat(8),
            note_beat(4),
            note_beat(8),
            note_beat(8),
        ];
        let long_bar = bar(beats);
        let plan = plan_bar(
            &long_bar.voices[0],
            TimeSignature::COMMON,
            &steps(&[&[7], &[7], &[7], &[7], &[7]]),
            None,
        );
        assert_eq!(plan.groups.len(), 2);
        assert_eq!(plan.groups[0].beats, 0..2);
        assert_eq!(plan.groups[1].beats, 3..5);
    }

    #[test]
    fn compound_meters_group_by_three() {
        let beats: Vec<Beat> = (0..6).map(|_| note_beat(8)).collect();
        let compound = bar(beats);
        // First group sits low (up); second group sits high (down).
        let plan = plan_bar(
            &compound.voices[0],
            meter(6, 8),
            &steps(&[&[7], &[7], &[7], &[1], &[1], &[1]]),
            None,
        );
        let directions: Vec<Option<Direction>> =
            plan.beats.iter().map(|beat| beat.direction).collect();
        assert_eq!(directions.len(), 6);
        assert_eq!(
            directions,
            vec![
                Some(Direction::Up),
                Some(Direction::Up),
                Some(Direction::Up),
                Some(Direction::Down),
                Some(Direction::Down),
                Some(Direction::Down),
            ]
        );
        assert_eq!(plan.groups.len(), 2);
        assert_eq!(plan.groups[0].beats, 0..3);
        assert_eq!(plan.groups[1].beats, 3..6);
        // In 7/8 each eighth is its own unit, so no pair shares a beam.
        let seven = bar((0..7).map(|_| note_beat(8)).collect());
        let plan = plan_bar(
            &seven.voices[0],
            meter(7, 8),
            &steps(&[&[7], &[1], &[1], &[1], &[1], &[1], &[1]]),
            None,
        );
        assert!(plan.groups.is_empty());
        assert_eq!(plan.beats[0].direction, Some(Direction::Up));
        assert_eq!(plan.beats[1].direction, Some(Direction::Down));
    }

    #[test]
    fn a_crossing_note_stays_isolated() {
        let beats = vec![note_beat(4), note_beat(8), note_beat(8)];
        let bar = bar(beats);
        // The quarter crosses no boundary; the two eighths lie in the next beat together.
        let plan = plan_bar(
            &bar.voices[0],
            TimeSignature::COMMON,
            &steps(&[&[7], &[1], &[1]]),
            None,
        );
        assert_eq!(plan.beats[0].direction, Some(Direction::Up));
        assert_eq!(plan.beats[1].direction, Some(Direction::Down));
        assert_eq!(plan.beats[2].direction, Some(Direction::Down));
        assert_eq!(plan.groups.len(), 1);
        assert_eq!(plan.groups[0].beats, 1..3);
    }

    #[test]
    fn an_up_stem_anchors_on_the_undisplaced_same_step_head() {
        // F♮5 and F♯5 share step 0. Up stems walk the places top-down, so the
        // natural head is displaced right and the sharp head stays in the column.
        let heads = vec![
            RawHead {
                string: 1,
                step: 0,
                glyph: crate::bravura::NOTEHEAD_BLACK,
                printed: Some(Accidental::Natural),
                alteration: Some(Accidental::Natural),
            },
            RawHead {
                string: 2,
                step: 0,
                glyph: crate::bravura::NOTEHEAD_BLACK,
                printed: Some(Accidental::Sharp),
                alteration: Some(Accidental::Sharp),
            },
        ];
        let placed = place_heads(&heads, Direction::Up, false);
        assert_close(placed[0].pen_x, -0.59 + 1.06);
        assert_close(placed[1].pen_x, -0.59);
        let stem = single_stem(&placed, Direction::Up, 0, 0).unwrap();
        assert_close(stem.stem.x, 0.53);
    }

    #[test]
    fn isolated_notes_get_up_and_down_flags_with_anchor_adjusted_stems() {
        let up = prepared(vec![note_at(6, 0, 8)]);
        let beat = &up.beats[0];
        assert_eq!(beat.beam_count, 1);
        assert!(beat.stem_anchor.is_none());
        let flag = beat.flag.unwrap();
        assert_eq!(flag.codepoint, '\u{E240}');
        assert_eq!(flag.ink_width, 1.056);
        // Low E2 is written E3 (step 15): near y = T + 7.5, tip extends up to M = T + 2.
        assert_close(flag.pen_y, M);
        let stem = beat.stem.unwrap();
        assert_close(stem.x, 0.53);
        assert_close(stem.from_y, crate::metrics::T + 7.5 - 0.168);
        assert_close(stem.to_y, M + 0.040);
        assert_close(flag.pen_x, stem.x - 0.06);
        assert_close(beat.right, 0.47 + 1.056);
        let mut glyphs = Vec::new();
        beat.push_glyphs(0, 0, 10.0, &mut glyphs);
        match glyphs.last().unwrap() {
            DrawItem::Glyph {
                origin,
                codepoint,
                address,
                ..
            } => {
                assert_eq!(*codepoint, '\u{E240}');
                assert_close(origin.x, 10.0 + flag.pen_x);
                assert_close(origin.y, M);
                assert_eq!(*address, Some(whole(0, 0)));
            }
            _ => panic!("expected a flag glyph"),
        }

        let down = prepared(vec![note_at(1, 0, 8)]);
        let beat = &down.beats[0];
        let flag = beat.flag.unwrap();
        assert_eq!(flag.codepoint, '\u{E241}');
        assert_eq!(flag.ink_width, 1.224);
        // Open high e is written E5 (step 1): near y = T + 0.5, down tip = T + 4.
        assert_close(flag.pen_y, crate::metrics::T + 4.0);
        let stem = beat.stem.unwrap();
        assert_close(stem.x, -0.53);
        assert_close(stem.from_y, crate::metrics::T + 0.5 + 0.168);
        assert_close(stem.to_y, crate::metrics::T + 4.0 - 0.132);
        assert_close(flag.pen_x, -0.59);
        assert_close(beat.right, -0.59 + 1.224);

        // A quarter note has a stem but no flag, still reaching M when needed.
        let quarter = prepared(vec![note_at(6, 0, 4)]);
        assert!(quarter.beats[0].flag.is_none());
        assert_close(quarter.beats[0].stem.unwrap().to_y, M);

        // A dot clears the isolated flag's right edge by the usual gap.
        let dotted = prepared(vec![Beat {
            duration: Duration {
                base: Fraction::new(1, 8),
                dots: 1,
                tuplets: Default::default(),
            },
            content: BeatContent::Notes {
                first: Note::new(6, Fret::Number(0)),
                others: Vec::new(),
            },
            marks: Default::default(),
        }]);
        let beat = &dotted.beats[0];
        let flag = beat.flag.unwrap();
        let flag_right = flag.pen_x + flag.ink_width;
        assert_close(beat.heads[0].dots[0].pen_x, flag_right + 0.30);
        assert_close(beat.right, flag_right + 0.30 + 0.40);
    }

    #[test]
    fn isolated_sixteenths_use_the_composite_flag_glyphs() {
        let up = prepared(vec![note_at(6, 0, 16)]);
        let flag = up.beats[0].flag.unwrap();
        assert_eq!(flag.codepoint, '\u{E242}');
        assert_eq!(flag.ink_width, 1.116);
        let stem = up.beats[0].stem.unwrap();
        assert_close(stem.to_y, M + 0.088);

        let down = prepared(vec![note_at(1, 0, 16)]);
        let flag = down.beats[0].flag.unwrap();
        assert_eq!(flag.codepoint, '\u{E243}');
        assert_eq!(flag.ink_width, 1.164);
        let stem = down.beats[0].stem.unwrap();
        assert_close(stem.to_y, crate::metrics::T + 4.0 - 0.128);
    }
}
