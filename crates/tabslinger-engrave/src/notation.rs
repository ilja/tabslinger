//! Prepared notation for one bar: heads, ledgers, accidentals, dots and rests.

use tabslinger_core::{
    Address, Bar, Beat, BeatContent, Duration, Fraction, GraceNote, Key, NotatedNote, Note,
    TimeSignature, Tuning, Voice, notate_voice,
};

use crate::beams::{
    BeamGroupPlan, BeatBeam, Direction, FlagLayout, StemAnchor, StemLayout, TupletPlan, plan_bar,
    single_stem, stem_anchor, whole_address,
};
use crate::beat_spacing::mask_width;
use crate::bravura::{self, Glyph, Notehead, Rest};
use crate::draw_item::{DrawItem, LineRole, Point};
use crate::grace::{self, GraceHead};
use crate::metrics::{M, T};
use crate::note_layout::{
    DOT_WIDTH, RawHead, layout_accidentals, layout_head_dots, layout_ledgers, place_heads,
    rest_dots,
};
use crate::note_signs::{self, Sign};
use crate::techniques::extra_room;

/// Supported note values, from whole down to 128th, as fractions of a whole note.
const VALUES: [(i64, i64); 8] = [
    (1, 1),
    (1, 2),
    (1, 4),
    (1, 8),
    (1, 16),
    (1, 32),
    (1, 64),
    (1, 128),
];
/// Baseline of a whole rest.
const WHOLE_REST_Y: f64 = T + 1.0;

/// The prepared notation of one bar, one entry per real beat.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedBar {
    pub(crate) beats: Vec<PreparedBeat>,
    pub(crate) beam_groups: Vec<BeamGroupPlan>,
    pub(crate) tuplets: Vec<TupletPlan>,
}

/// One beat's notation, with x offsets relative to its column centre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedBeat {
    pub(crate) rest: Option<RestLayout>,
    pub(crate) heads: Vec<HeadLayout>,
    pub(crate) ledgers: Vec<LedgerLayout>,
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) beam_count: usize,
    /// Tremolo strokes on the stem.
    pub(crate) strokes: usize,
    pub(crate) stem: Option<StemLayout>,
    pub(crate) flag: Option<FlagLayout>,
    pub(crate) stem_anchor: Option<StemAnchor>,
    pub(crate) grace: Vec<GraceHead>,
    /// The room the grace notes take left of the column, or zero without any.
    pub(crate) grace_left: f64,
    /// Staccato, accents, parentheses and fingers.
    pub(crate) signs: Vec<Sign>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RestLayout {
    pub(crate) glyph: Rest,
    pub(crate) pen_x: f64,
    pub(crate) y: f64,
    pub(crate) dots: Vec<DotLayout>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HeadLayout {
    pub(crate) string: u8,
    pub(crate) step: i16,
    pub(crate) glyph: Notehead,
    pub(crate) pen_x: f64,
    pub(crate) y: f64,
    pub(crate) accidental: Option<AccidentalLayout>,
    pub(crate) dots: Vec<DotLayout>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AccidentalLayout {
    pub(crate) glyph: Glyph,
    pub(crate) pen_x: f64,
    pub(crate) y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DotLayout {
    pub(crate) pen_x: f64,
    pub(crate) y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LedgerLayout {
    pub(crate) left: f64,
    pub(crate) right: f64,
    pub(crate) y: f64,
}

impl PreparedBeat {
    /// Paint this beat's ledger lines, before the tab masks.
    pub(crate) fn push_ledgers(
        &self,
        bar: usize,
        beat: usize,
        column_x: f64,
        out: &mut Vec<DrawItem>,
    ) {
        let address = Some(whole_address(bar, beat));
        for ledger in &self.ledgers {
            out.push(DrawItem::Line {
                from: Point {
                    x: column_x + ledger.left,
                    y: ledger.y,
                },
                to: Point {
                    x: column_x + ledger.right,
                    y: ledger.y,
                },
                role: LineRole::Ledger,
                thickness: bravura::LEGER_LINE_THICKNESS,
                address,
            });
        }
    }

    /// Paint this beat's glyphs: heads with their signs and dots, or a rest with dots.
    pub(crate) fn push_glyphs(
        &self,
        bar: usize,
        beat: usize,
        column_x: f64,
        out: &mut Vec<DrawItem>,
    ) {
        if let Some(rest) = &self.rest {
            let address = Some(whole_address(bar, beat));
            out.push(glyph(
                column_x + rest.pen_x,
                rest.y,
                rest.glyph.codepoint,
                address,
            ));
            for dot in &rest.dots {
                out.push(glyph(
                    column_x + dot.pen_x,
                    dot.y,
                    bravura::AUGMENTATION_DOT.codepoint,
                    address,
                ));
            }
            return;
        }
        for head in &self.heads {
            let address = Some(Address {
                track: 0,
                bar,
                voice: 0,
                beat,
                string: Some(head.string),
            });
            out.push(glyph(
                column_x + head.pen_x,
                head.y,
                head.glyph.glyph.codepoint,
                address,
            ));
            if let Some(accidental) = &head.accidental {
                out.push(glyph(
                    column_x + accidental.pen_x,
                    accidental.y,
                    accidental.glyph.codepoint,
                    address,
                ));
            }
            for dot in &head.dots {
                out.push(glyph(
                    column_x + dot.pen_x,
                    dot.y,
                    bravura::AUGMENTATION_DOT.codepoint,
                    address,
                ));
            }
        }
        if let Some(flag) = &self.flag {
            out.push(glyph(
                column_x + flag.pen_x,
                flag.pen_y,
                flag.codepoint,
                Some(whole_address(bar, beat)),
            ));
        }
    }
}

/// The graphics index 0..=7 (whole through 128th) for a note's base value. Unsupported
/// positive values round up to the smallest supported value, saturating at both ends.
pub(crate) fn graphics_index(base: Fraction) -> usize {
    let mut chosen = 0;
    for (index, &(numerator, denominator)) in VALUES.iter().enumerate() {
        if Fraction::new(numerator, denominator) >= base {
            chosen = index;
        }
    }
    chosen
}

/// Prepare one bar's notation from its first voice. A missing voice has no beats.
pub(crate) fn prepare_bar(
    bar: &Bar,
    meter: TimeSignature,
    tuning: Tuning,
    key: Key,
) -> PreparedBar {
    let Some(voice) = bar.voices.first() else {
        return PreparedBar {
            beats: Vec::new(),
            beam_groups: Vec::new(),
            tuplets: Vec::new(),
        };
    };
    let mut notated = notate_with_grace(voice, tuning, key);
    let mut raw = Vec::with_capacity(voice.beats.len());
    for (beat, notes) in voice.beats.iter().zip(&notated) {
        raw.push(prepare_raw(beat, &notes.main));
    }
    let steps: Vec<Vec<i16>> = raw.iter().map(RawBeat::steps).collect();
    let plan = plan_bar(bar, meter, &steps);
    let beats = raw
        .into_iter()
        .zip(plan.beats)
        .zip(voice.beats.iter().zip(&mut notated))
        .map(|((raw, beat_plan), (beat, notes))| {
            let direction = if raw.graphics == 0 {
                Direction::Up
            } else {
                beat_plan.direction.unwrap_or(Direction::Down)
            };
            let mut prepared = layout_beat(raw, beat_plan);
            note_signs::add(&mut prepared, beat, direction);
            add_grace(&mut prepared, beat, std::mem::take(&mut notes.grace));
            prepared
        })
        .collect();
    PreparedBar {
        beats,
        beam_groups: plan.groups,
        tuplets: plan.tuplets,
    }
}

/// The notation of one beat's notes and grace notes.
struct Notated {
    grace: Vec<(GraceNote, NotatedNote)>,
    main: Vec<NotatedNote>,
}

/// Spell the voice with its grace notes in their places, so that the accidentals of the bar
/// count them.
fn notate_with_grace(voice: &Voice, tuning: Tuning, key: Key) -> Vec<Notated> {
    let played = Voice {
        beats: voice.beats.iter().flat_map(with_grace_beats).collect(),
    };
    let mut notated = notate_voice(&played, tuning, key).into_iter();
    voice
        .beats
        .iter()
        .map(|beat| Notated {
            grace: beat
                .marks
                .grace
                .iter()
                .filter_map(|&note| Some((note, notated.next()?.pop()?)))
                .collect(),
            main: notated.next().unwrap_or_default(),
        })
        .collect()
}

/// Each grace note of a beat as a beat of its own, then the beat.
fn with_grace_beats(beat: &Beat) -> impl Iterator<Item = Beat> {
    let grace = beat.marks.grace.iter().map(|grace| Beat {
        duration: Duration::plain(32),
        content: BeatContent::Notes {
            first: Note::new(grace.string.get(), grace.fret),
            others: Vec::new(),
        },
        marks: Default::default(),
    });
    grace.chain([beat.clone()])
}

fn add_grace(prepared: &mut PreparedBeat, beat: &Beat, notes: Vec<(GraceNote, NotatedNote)>) {
    let mask = beat
        .content
        .notes()
        .map(|note| mask_width(note.fret))
        .fold(0.0_f64, f64::max);
    let before = prepared.left.max(mask / 2.0 + extra_room(beat).0);
    (prepared.grace, prepared.grace_left) = grace::place(notes, before);
}

struct RawBeat {
    graphics: usize,
    dots: u8,
    kind: RawKind,
}

enum RawKind {
    Rest,
    Notes(Vec<RawHead>),
}

impl RawBeat {
    fn steps(&self) -> Vec<i16> {
        match &self.kind {
            RawKind::Rest => Vec::new(),
            RawKind::Notes(heads) => heads.iter().map(|head| head.step).collect(),
        }
    }
}

fn prepare_raw(beat: &Beat, notated: &[NotatedNote]) -> RawBeat {
    let graphics = graphics_index(beat.duration.base);
    let kind = match &beat.content {
        BeatContent::Rest => RawKind::Rest,
        BeatContent::Notes { .. } => RawKind::Notes(
            notated
                .iter()
                .map(|note| {
                    let harmonic = beat
                        .content
                        .notes()
                        .any(|own| own.string == note.string && own.marks.harmonic.is_some());
                    raw_head(*note, graphics, harmonic)
                })
                .collect(),
        ),
    };
    RawBeat {
        graphics,
        dots: beat.duration.dots,
        kind,
    }
}

fn raw_head(note: NotatedNote, graphics: usize, harmonic: bool) -> RawHead {
    match note.pitch {
        None => RawHead {
            string: note.string,
            step: 8,
            glyph: bravura::NOTEHEAD_X_BLACK,
            printed: None,
            alteration: None,
        },
        Some(pitch) => {
            let glyph = match (graphics, harmonic) {
                (0, false) => bravura::NOTEHEAD_WHOLE,
                (1, false) => bravura::NOTEHEAD_HALF,
                (_, false) => bravura::NOTEHEAD_BLACK,
                (0, true) => bravura::NOTEHEAD_DIAMOND_WHOLE,
                (1, true) => bravura::NOTEHEAD_DIAMOND_HALF,
                (_, true) => bravura::NOTEHEAD_DIAMOND_BLACK,
            };
            RawHead {
                string: note.string,
                step: pitch.staff_step(),
                glyph,
                printed: note.accidental,
                alteration: Some(pitch.alteration),
            }
        }
    }
}

fn layout_beat(raw: RawBeat, plan: BeatBeam) -> PreparedBeat {
    match raw.kind {
        RawKind::Rest => layout_rest(raw.graphics, raw.dots),
        RawKind::Notes(mut heads) => {
            let direction = plan.direction.unwrap_or(Direction::Down);
            let stem_direction = if raw.graphics == 0 {
                Direction::Up
            } else {
                direction
            };
            heads.sort_by_key(|head| (head.step, head.string));
            let placed = place_heads(&heads, stem_direction, raw.graphics == 0);
            let ledgers = layout_ledgers(&placed);
            let accidentals = layout_accidentals(&placed, &ledgers);
            let (stem, flag, prepared_anchor) = if raw.graphics == 0 {
                (None, None, None)
            } else if plan.beamed {
                (None, None, stem_anchor(&placed, direction))
            } else {
                match single_stem(&placed, direction, plan.beam_count, plan.strokes) {
                    Some(single) => (Some(single.stem), single.flag, None),
                    None => (None, None, None),
                }
            };
            let flag_right = flag.map(|flag| flag.pen_x + flag.ink_width);
            let dots = layout_head_dots(&placed, raw.dots, flag_right);
            let mut layouts = Vec::with_capacity(placed.len());
            let mut extents = Extents::default();
            for (index, head) in placed.into_iter().enumerate() {
                let width = head.glyph.glyph.ink_width;
                extents.include(head.pen_x, head.pen_x + width);
                if let Some(accidental) = accidentals[index] {
                    extents.include(
                        accidental.pen_x,
                        accidental.pen_x + accidental.glyph.ink_width,
                    );
                }
                for dot in &dots[index] {
                    extents.include(dot.pen_x, dot.pen_x + DOT_WIDTH);
                }
                layouts.push(HeadLayout {
                    string: head.raw.string,
                    step: head.raw.step,
                    glyph: head.glyph,
                    pen_x: head.pen_x,
                    y: head.y,
                    accidental: accidentals[index],
                    dots: dots[index].clone(),
                });
            }
            if let Some(flag) = flag {
                extents.include(flag.pen_x, flag.pen_x + flag.ink_width);
            }
            for ledger in ledgers.values() {
                extents.include(ledger.left, ledger.right);
            }
            PreparedBeat {
                rest: None,
                heads: layouts,
                ledgers: ledgers.into_values().collect(),
                left: extents.left(),
                right: extents.right(),
                beam_count: plan.beam_count,
                strokes: plan.strokes,
                stem,
                flag,
                stem_anchor: prepared_anchor,
                grace: Vec::new(),
                grace_left: 0.0,
                signs: Vec::new(),
            }
        }
    }
}

fn layout_rest(graphics: usize, dots: u8) -> PreparedBeat {
    let glyph = bravura::RESTS[graphics];
    let pen_x = -glyph.ink_centre;
    let y = if graphics == 0 { WHOLE_REST_Y } else { M };
    let ink_right = pen_x + 2.0 * glyph.ink_centre;
    let dot_layouts = rest_dots(ink_right, dots);
    let mut extents = Extents::default();
    extents.include(pen_x, ink_right);
    for dot in &dot_layouts {
        extents.include(dot.pen_x, dot.pen_x + DOT_WIDTH);
    }
    PreparedBeat {
        rest: Some(RestLayout {
            glyph,
            pen_x,
            y,
            dots: dot_layouts,
        }),
        heads: Vec::new(),
        ledgers: Vec::new(),
        left: extents.left(),
        right: extents.right(),
        beam_count: 0,
        strokes: 0,
        stem: None,
        flag: None,
        stem_anchor: None,
        grace: Vec::new(),
        grace_left: 0.0,
        signs: Vec::new(),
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

fn glyph(x: f64, y: f64, codepoint: char, address: Option<Address>) -> DrawItem {
    DrawItem::Glyph {
        origin: Point { x, y },
        codepoint,
        em: bravura::EM,
        address,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::note_layout::{DOT_GAP, DOT_STEP, REST_DOT_Y};
    use tabslinger_core::{
        Bar, Beat, BeatContent, Duration, Fret, Key, Note, TimeSignature, Tuning, Voice,
    };

    fn note(string: u8, fret: u8) -> Note {
        Note::new(string, Fret::Number(fret))
    }

    fn beat(duration: Duration, content: BeatContent) -> Beat {
        Beat {
            duration,
            content,
            marks: Default::default(),
        }
    }

    fn single(string: u8, fret: u8, duration: Duration) -> Beat {
        beat(
            duration,
            BeatContent::Notes {
                first: note(string, fret),
                others: Vec::new(),
            },
        )
    }

    fn bar(beats: Vec<Beat>) -> Bar {
        Bar {
            voices: vec![Voice { beats }],
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn graphics_round_unsupported_values_up_and_saturate() {
        assert_eq!(graphics_index(Fraction::new(1, 1)), 0);
        assert_eq!(graphics_index(Fraction::new(1, 2)), 1);
        assert_eq!(graphics_index(Fraction::new(1, 4)), 2);
        assert_eq!(graphics_index(Fraction::new(1, 8)), 3);
        assert_eq!(graphics_index(Fraction::new(1, 128)), 7);
        // Triplet eighths use eighth graphics.
        assert_eq!(graphics_index(Fraction::new(1, 12)), 3);
        // Three sixteenths round up to a quarter; tiny values saturate at 128th.
        assert_eq!(graphics_index(Fraction::new(3, 16)), 2);
        assert_eq!(graphics_index(Fraction::new(1, 256)), 7);
        assert_eq!(graphics_index(Fraction::new(4, 1)), 0);
    }

    #[test]
    fn open_low_e_needs_three_ledgers_below_the_staff() {
        let prepared = prepare_bar(
            &bar(vec![single(6, 0, Duration::plain(4))]),
            TimeSignature::COMMON,
            Tuning::STANDARD,
            Key::E_MINOR,
        );
        let prepared = &prepared.beats[0];
        assert_eq!(prepared.heads.len(), 1);
        let head = &prepared.heads[0];
        assert_eq!(head.step, 15);
        assert_eq!(head.glyph.glyph.codepoint, '\u{E0A4}');
        assert_close(head.y, T + 7.5);
        assert_close(head.pen_x, -0.59);
        let levels: Vec<f64> = prepared.ledgers.iter().map(|ledger| ledger.y).collect();
        assert_eq!(levels, vec![T + 5.0, T + 6.0, T + 7.0]);
        for ledger in &prepared.ledgers {
            assert_close(ledger.left, -0.99);
            assert_close(ledger.right, 0.99);
        }
        assert_close(prepared.left, 0.99);
        assert_close(prepared.right, 0.99);
    }

    #[test]
    fn whole_half_black_and_muted_heads_follow_the_value() {
        let prepared = prepare_bar(
            &bar(vec![
                single(1, 0, Duration::plain(1)),
                single(1, 0, Duration::plain(2)),
                single(1, 0, Duration::plain(4)),
                beat(
                    Duration::plain(8),
                    BeatContent::Notes {
                        first: Note::new(6, Fret::Muted),
                        others: Vec::new(),
                    },
                ),
            ]),
            TimeSignature::COMMON,
            Tuning::STANDARD,
            Key::E_MINOR,
        );
        let codes: Vec<char> = prepared
            .beats
            .iter()
            .map(|beat| beat.heads[0].glyph.glyph.codepoint)
            .collect();
        assert_eq!(codes, vec!['\u{E0A2}', '\u{E0A3}', '\u{E0A4}', '\u{E0A9}']);
        let muted = &prepared.beats[3].heads[0];
        assert_eq!(muted.step, 8);
        assert_close(muted.y, T + 4.0);
        assert_close(muted.pen_x, -0.58);
    }

    #[test]
    fn accidentals_are_emitted_with_the_head_address() {
        let prepared = prepare_bar(
            &bar(vec![single(3, 8, Duration::plain(4))]),
            TimeSignature::COMMON,
            Tuning::STANDARD,
            Key::E_MINOR,
        );
        let mut items = Vec::new();
        prepared.beats[0].push_glyphs(0, 0, 10.0, &mut items);
        assert_eq!(items.len(), 2);
        for item in &items {
            let DrawItem::Glyph {
                origin, address, ..
            } = item
            else {
                panic!("expected a glyph");
            };
            assert_eq!(
                *address,
                Some(Address {
                    track: 0,
                    bar: 0,
                    voice: 0,
                    beat: 0,
                    string: Some(3),
                })
            );
            assert_close(origin.y, T + 1.0);
        }
        let DrawItem::Glyph { codepoint, .. } = items[1] else {
            panic!();
        };
        // String 3 fret 8 sounds D4, spelled D♯4 in E minor.
        assert_eq!(codepoint, '\u{E262}');
    }

    #[test]
    fn rests_map_values_and_carry_dots_at_rest_height() {
        let durations = [
            Duration::plain(1),
            Duration::plain(2),
            Duration::plain(4),
            Duration::plain(8),
            Duration::plain(16),
            Duration::plain(32),
            Duration::plain(64),
            Duration::plain(128),
            Duration::plain(12),
            Duration {
                base: Fraction::new(3, 16),
                dots: 2,
                tuplets: Default::default(),
            },
        ];
        let beats: Vec<Beat> = durations
            .iter()
            .map(|&duration| beat(duration, BeatContent::Rest))
            .collect();
        let prepared = prepare_bar(
            &bar(beats),
            TimeSignature::COMMON,
            Tuning::STANDARD,
            Key::E_MINOR,
        );
        let expected = [0, 1, 2, 3, 4, 5, 6, 7, 3, 2];
        for (index, (&rest_index, prepared)) in expected.iter().zip(&prepared.beats).enumerate() {
            let rest = prepared.rest.as_ref().unwrap();
            let glyph = bravura::RESTS[rest_index];
            assert_eq!(rest.glyph.codepoint, glyph.codepoint, "beat {index}");
            assert_close(rest.pen_x, -glyph.ink_centre);
            let expected_y = if rest_index == 0 { T + 1.0 } else { M };
            assert_close(rest.y, expected_y);
            assert_close(prepared.left, glyph.ink_centre);
            if index == 9 {
                assert_eq!(rest.dots.len(), 2);
                let ink_right = glyph.ink_centre;
                assert_close(rest.dots[0].pen_x, ink_right + DOT_GAP);
                assert_close(rest.dots[1].pen_x, ink_right + DOT_GAP + DOT_STEP);
                assert_close(rest.dots[0].y, REST_DOT_Y);
                assert_close(prepared.right, ink_right + DOT_GAP + DOT_STEP + DOT_WIDTH);
            } else {
                assert!(rest.dots.is_empty());
                assert_close(prepared.right, glyph.ink_centre);
            }
        }
    }

    #[test]
    fn missing_voice_has_no_prepared_beats() {
        let bar = Bar { voices: Vec::new() };
        let prepared = prepare_bar(&bar, TimeSignature::COMMON, Tuning::STANDARD, Key::E_MINOR);
        assert!(prepared.beats.is_empty());
    }
}
