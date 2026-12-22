//! Laying out the beats that start together: each voice's heads, stem and rest, with the
//! accidentals and dots they share.

use std::collections::BTreeMap;

use tabslinger_core::{Beat, NotatedNote};

use crate::beams::{BeatBeam, Direction, single_stem, stem_anchor};
use crate::grace::add_grace;
use crate::note_layout::{
    DOT_WIDTH, DotHead, PlacedHead, layout_accidentals, layout_ledgers, layout_voice_dots,
    place_heads,
};
use crate::note_signs;
use crate::rake::add_rake;
use crate::techniques::{ARPEGGIO_ROOM, extra_room};

use super::collide::{self, Chord, Writing};
use super::raw::RawBeat;
use super::rests::rests;
use super::{AccidentalLayout, DotLayout, HeadLayout, LedgerLayout, PreparedBeat, RestLayout};

/// One voice's beat before its column is laid out.
pub(super) struct Member<'a> {
    /// The place of its voice among the bar's voices.
    pub(super) slot: usize,
    pub(super) voice: usize,
    pub(super) side: Option<Direction>,
    pub(super) data: &'a Beat,
    pub(super) raw: RawBeat,
    pub(super) plan: BeatBeam,
    pub(super) grace: Vec<NotatedNote>,
}

/// A member with its heads placed, and which way its stem goes.
pub(super) struct Placed<'a> {
    pub(super) member: Member<'a>,
    pub(super) heads: Vec<PlacedHead>,
    direction: Direction,
}

impl Placed<'_> {
    /// Where its stem points, or would point on a whole note, whose heads are placed as
    /// with a stem up.
    fn stem_direction(&self) -> Direction {
        self.member.plan.direction.unwrap_or(Direction::Down)
    }

    fn whole(&self) -> bool {
        self.member.raw.graphics == 0
    }

    /// The flags of its stem; beams carry them for a beamed beat.
    fn flags(&self) -> usize {
        if self.member.plan.beamed {
            0
        } else {
            self.member.plan.beam_count
        }
    }

    pub(super) fn chord(&self) -> Chord {
        let notes = self.member.data.content.notes();
        let ghosts: Vec<u8> = notes
            .filter(|note| note.marks.ghost)
            .map(|note| note.string)
            .collect();
        Chord::new(
            (&self.heads, &ghosts),
            Writing {
                direction: self.direction,
                stem_direction: self.stem_direction(),
                whole: self.whole(),
                flags: self.flags(),
                beamed: self.flags() == 0 && self.member.plan.beam_count > 0,
                strokes: self.member.plan.strokes,
                dots: self.member.raw.dots,
            },
        )
    }
}

fn place(member: Member<'_>) -> Placed<'_> {
    let direction = member.plan.direction.unwrap_or(Direction::Down);
    // A whole note has no stem; its seconds are placed as with a stem up.
    let direction = if member.raw.graphics == 0 {
        Direction::Up
    } else {
        direction
    };
    let heads = member.raw.heads.as_ref().map_or_else(Vec::new, |heads| {
        let mut heads = heads.clone();
        heads.sort_by_key(|head| (head.step, head.string));
        place_heads(&heads, direction, member.raw.graphics == 0)
    });
    Placed {
        member,
        heads,
        direction,
    }
}

/// Lay out the beats of one column, in voice order. Returns each with its voice's slot, and
/// the width of the column's tab numbers.
pub(super) fn lay_out(members: Vec<Member<'_>>) -> (Vec<(usize, PreparedBeat)>, f64) {
    let data: Vec<&Beat> = members.iter().map(|member| member.data).collect();
    let (tab_dx, mask) = collide::tab_offsets(&data);
    let mut placed: Vec<Placed<'_>> = members.into_iter().map(place).collect();
    if placed.len() > 1 {
        step_aside(&mut placed);
    }
    let ledgers: Vec<BTreeMap<i16, LedgerLayout>> = placed
        .iter()
        .map(|placed| layout_ledgers(&placed.heads))
        .collect();
    let accidentals = shared_accidentals(&placed, &ledgers);
    let dots = shared_dots(&placed);
    let rests = rests(&placed);
    let mut beats = Vec::with_capacity(placed.len());
    for ((((placed, ledgers), accidentals), dots), (rest, tab_dx)) in placed
        .into_iter()
        .zip(ledgers)
        .zip(accidentals)
        .zip(dots)
        .zip(rests.into_iter().zip(tab_dx))
    {
        let mut beat = match rest {
            Some((rest, ledger)) => prepared_rest(&placed, rest, ledger),
            None => prepared_notes(&placed, ledgers, accidentals, dots),
        };
        beat.tab_dx = tab_dx;
        beats.push((placed.member, beat));
    }
    // A ghost note's parentheses need their room in every voice of the column.
    let ghosted = beats.iter().any(|(member, _)| {
        let mut notes = member.data.content.notes();
        notes.any(|note| note.marks.ghost)
    });
    if ghosted {
        for (_, beat) in &mut beats {
            note_signs::make_way_for_parentheses(beat);
        }
    }
    // Fingers and grace notes stand left of everything in the column, one voice's left of
    // the voice's before.
    let mut left = beats
        .iter()
        .fold(0.0_f64, |left, (_, beat)| left.max(beat.left));
    if beats.len() > 1 {
        // And left of the numbers that stand side by side, with their signs.
        let signs = beats.iter().fold(0.0_f64, |room, (member, ..)| {
            room.max(extra_room(member.data).0)
        });
        left = left.max(mask / 2.0 + signs);
        // And of tremolo strokes, on a stem that may stand left of the column.
        if beats.iter().any(|(_, beat)| beat.strokes > 0) {
            let heads = beats.iter().flat_map(|(_, beat)| &beat.heads);
            left = heads.fold(left.max(note_signs::STROKE_REACH), |left, head| {
                left.max(note_signs::STROKE_REACH / 2.0 - head.pen_x)
            });
        }
        if ghosted {
            let heads = beats.iter().flat_map(|(_, beat)| &beat.heads);
            left = heads.fold(left, |left, head| {
                left.max(note_signs::PAREN_ROOM - head.pen_x)
            });
        }
    }
    // The room the grace notes of the voices before take, which stand nearer the column.
    let mut graced = None;
    let beats = beats
        .into_iter()
        .map(|(member, mut beat)| {
            beat.left = left;
            note_signs::add(&mut beat, member.data);
            add_arpeggio(&mut beat, member.data, mask);
            add_grace(&mut beat, member.data, member.grace, graced);
            add_rake(&mut beat, member.data);
            if beat.lead_left > 0.0 {
                graced = Some(beat.lead_left);
            }
            left = beat.left.max(beat.lead_left);
            (member.slot, beat)
        })
        .collect();
    (beats, mask)
}

/// Move the heads of the voices that would meet the voices before them.
fn step_aside(placed: &mut [Placed<'_>]) {
    let chords = placed
        .iter()
        .filter(|placed| !placed.heads.is_empty())
        .map(Placed::chord)
        .collect();
    let mut offsets = collide::offsets(chords).into_iter();
    for placed in placed.iter_mut().filter(|placed| !placed.heads.is_empty()) {
        let dx = offsets.next().expect("an offset per chord");
        for head in &mut placed.heads {
            head.pen_x += dx;
        }
    }
}

/// The accidentals of all heads of the column, packed together and split by member again.
fn shared_accidentals(
    placed: &[Placed<'_>],
    ledgers: &[BTreeMap<i16, LedgerLayout>],
) -> Vec<Vec<Option<AccidentalLayout>>> {
    let heads: Vec<PlacedHead> = placed
        .iter()
        .flat_map(|placed| placed.heads.iter().cloned())
        .collect();
    let mut all = BTreeMap::new();
    for (&level, ledger) in ledgers.iter().flatten() {
        let entry: &mut LedgerLayout = all.entry(level).or_insert(*ledger);
        entry.left = entry.left.min(ledger.left);
    }
    let mut laid = layout_accidentals(&heads, &all).into_iter();
    placed
        .iter()
        .map(|placed| laid.by_ref().take(placed.heads.len()).collect())
        .collect()
}

/// The dots of the column: in one row of columns right of every head and flag.
fn shared_dots(placed: &[Placed<'_>]) -> Vec<Vec<Vec<DotLayout>>> {
    let mut flag_right: Option<f64> = None;
    let mut heads = Vec::new();
    for placed in placed {
        if !placed.heads.is_empty() && !placed.whole() && !placed.member.plan.beamed {
            let flag = single_stem(
                &placed.heads,
                placed.direction,
                placed.flags(),
                placed.member.plan.strokes,
            )
            .and_then(|single| single.flag);
            if let Some(flag) = flag {
                let right = flag.pen_x + flag.ink_width;
                flag_right = Some(flag_right.map_or(right, |other| other.max(right)));
            }
        }
        heads.extend(placed.heads.iter().map(|head| DotHead {
            head,
            dots: placed.member.raw.dots,
            below: placed.member.side == Some(Direction::Down),
        }));
    }
    let mut laid = layout_voice_dots(&heads, flag_right).into_iter();
    placed
        .iter()
        .map(|placed| laid.by_ref().take(placed.heads.len()).collect())
        .collect()
}

fn blank(placed: &Placed<'_>) -> PreparedBeat {
    PreparedBeat {
        voice: placed.member.voice,
        side: placed.member.side,
        stem_direction: placed.stem_direction(),
        rest: None,
        heads: Vec::new(),
        ledgers: Vec::new(),
        left: 0.0,
        right: 0.0,
        beam_count: 0,
        strokes: 0,
        stem: None,
        flag: None,
        stem_anchor: None,
        grace: Vec::new(),
        rake: Vec::new(),
        lead_left: 0.0,
        signs: Vec::new(),
        tab_dx: Default::default(),
    }
}

fn prepared_rest(
    placed: &Placed<'_>,
    rest: RestLayout,
    ledger: Option<LedgerLayout>,
) -> PreparedBeat {
    let mut extents = Extents::default();
    extents.include(rest.pen_x, rest.pen_x + 2.0 * rest.glyph.ink_centre);
    for dot in &rest.dots {
        extents.include(dot.pen_x, dot.pen_x + DOT_WIDTH);
    }
    if let Some(ledger) = &ledger {
        extents.include(ledger.left, ledger.right);
    }
    PreparedBeat {
        rest: Some(rest),
        ledgers: ledger.into_iter().collect(),
        left: extents.left(),
        right: extents.right(),
        ..blank(placed)
    }
}

fn prepared_notes(
    placed: &Placed<'_>,
    ledgers: BTreeMap<i16, LedgerLayout>,
    accidentals: Vec<Option<AccidentalLayout>>,
    dots: Vec<Vec<DotLayout>>,
) -> PreparedBeat {
    let plan = placed.member.plan;
    let (stem, flag, anchor) = if placed.whole() {
        (None, None, None)
    } else if plan.beamed {
        (None, None, stem_anchor(&placed.heads, placed.direction))
    } else {
        match single_stem(
            &placed.heads,
            placed.direction,
            plan.beam_count,
            plan.strokes,
        ) {
            Some(single) => (Some(single.stem), single.flag, None),
            None => (None, None, None),
        }
    };
    let mut layouts = Vec::with_capacity(placed.heads.len());
    let mut extents = Extents::default();
    for ((head, accidental), dots) in placed.heads.iter().zip(accidentals).zip(dots) {
        extents.include(head.pen_x, head.pen_x + head.glyph.glyph.ink_width);
        if let Some(accidental) = accidental {
            extents.include(
                accidental.pen_x,
                accidental.pen_x + accidental.glyph.ink_width,
            );
        }
        for dot in &dots {
            extents.include(dot.pen_x, dot.pen_x + DOT_WIDTH);
        }
        layouts.push(HeadLayout {
            string: head.raw.string,
            step: head.raw.step,
            glyph: head.glyph,
            pen_x: head.pen_x,
            y: head.y,
            accidental,
            dots,
        });
    }
    if let Some(flag) = flag {
        extents.include(flag.pen_x, flag.pen_x + flag.ink_width);
    }
    for ledger in ledgers.values() {
        extents.include(ledger.left, ledger.right);
    }
    PreparedBeat {
        heads: layouts,
        ledgers: ledgers.into_values().collect(),
        left: extents.left(),
        right: extents.right(),
        beam_count: plan.beam_count,
        strokes: plan.strokes,
        stem,
        flag,
        stem_anchor: anchor,
        ..blank(placed)
    }
}

#[derive(Default)]
struct Extents {
    min: f64,
    max: f64,
}

impl Extents {
    fn include(&mut self, left: f64, right: f64) {
        self.min = self.min.min(left);
        self.max = self.max.max(right);
    }

    fn left(&self) -> f64 {
        (-self.min).max(0.0)
    }

    fn right(&self) -> f64 {
        self.max.max(0.0)
    }
}

/// Room for the arrow of an arpeggio, left of the heads and their accidentals.
fn add_arpeggio(beat: &mut PreparedBeat, data: &Beat, mask: f64) {
    if data.marks.arpeggio.is_some() {
        let numbers = mask / 2.0 + extra_room(data).0 - ARPEGGIO_ROOM;
        beat.left = beat.left.max(numbers) + ARPEGGIO_ROOM;
    }
}
