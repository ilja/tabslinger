//! Prepared notation for one bar: heads, ledgers, accidentals, dots and rests of every
//! voice, on the columns that the voices share.

use tabslinger_core::{
    Address, Bar, Fraction, Key, MAX_VOICES, STRING_COUNT, TimeSignature, Tuning, Voice,
    notate_voices,
};

use crate::beams::{
    BarBeamPlan, BeamGroupPlan, Direction, FlagLayout, StemAnchor, StemLayout, TupletPlan,
    beat_address, plan_bar,
};
use crate::bravura::{self, Glyph, Notehead, Rest};
use crate::draw_item::{DrawItem, LineRole, Point};
use crate::grace::GraceHead;
use crate::note_signs::Sign;
use crate::rake::RakeHead;

mod collide;
mod column;
mod ghost;
mod raw;
mod rests;

use column::Member;
pub(crate) use ghost::{bar_rest, ghost_rest};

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

/// The prepared notation of one bar: its voices on shared time columns.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedBar {
    /// The voices that have beats, in their order.
    pub(crate) voices: Vec<PreparedVoice>,
    /// The time of every column: where beats start and where short voices end.
    pub(crate) times: Vec<Fraction>,
    /// The width of the tab numbers of every column.
    pub(crate) masks: Vec<f64>,
}

impl PreparedBar {
    pub(crate) fn voice(&self, voice: usize) -> Option<&PreparedVoice> {
        self.voices.iter().find(|prepared| prepared.voice == voice)
    }

    pub(crate) fn beat(&self, voice: usize, beat: usize) -> Option<&PreparedBeat> {
        self.voice(voice)?.beats.get(beat)
    }

    /// The column at `time`, or the last one before it.
    pub(crate) fn column_at(&self, time: Fraction) -> usize {
        self.times
            .iter()
            .rposition(|&column| column <= time)
            .unwrap_or(0)
    }
}

/// The prepared notation of one voice of a bar, one entry per beat.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedVoice {
    pub(crate) voice: usize,
    pub(crate) beats: Vec<PreparedBeat>,
    /// The time column of each beat.
    pub(crate) columns: Vec<usize>,
    pub(crate) beam_groups: Vec<BeamGroupPlan>,
    pub(crate) tuplets: Vec<TupletPlan>,
}

/// One beat's notation, with x offsets relative to its column centre.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PreparedBeat {
    pub(crate) voice: usize,
    /// The side of the voice when voices share the bar: where its stems, ties, slurs and
    /// tuplets go. None for a voice alone.
    pub(crate) side: Option<Direction>,
    /// Where its stem points, or would point on a whole note.
    pub(crate) stem_direction: Direction,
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
    pub(crate) rake: Vec<RakeHead>,
    /// The room the grace notes or the rake take left of the column, or zero without either.
    pub(crate) lead_left: f64,
    /// Staccato, accents, parentheses and fingers.
    pub(crate) signs: Vec<Sign>,
    /// Where the number of each string stands from the column.
    pub(crate) tab_dx: [f64; STRING_COUNT as usize],
}

impl PreparedBeat {
    pub(crate) fn tab_x(&self, column: f64, string: u8) -> f64 {
        column + self.tab_dx[usize::from(string.saturating_sub(1)).min(5)]
    }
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
        let address = Some(beat_address(self.voice, bar, beat));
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
            let address = Some(beat_address(self.voice, bar, beat));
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
                string: Some(head.string),
                ..beat_address(self.voice, bar, beat)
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
                Some(beat_address(self.voice, bar, beat)),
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

/// The side a voice writes to when voices share a bar: 1 and 3 up, 2 and 4 down.
pub(crate) fn voice_side(voice: usize) -> Direction {
    if voice.is_multiple_of(2) {
        Direction::Up
    } else {
        Direction::Down
    }
}

/// Prepare one bar's notation from every voice that has beats.
pub(crate) fn prepare_bar(
    bar: &Bar,
    meter: TimeSignature,
    tuning: Tuning,
    key: Key,
) -> PreparedBar {
    let voices: Vec<(usize, &Voice)> = bar
        .voices
        .iter()
        .take(MAX_VOICES as usize)
        .enumerate()
        .filter(|(_, voice)| !voice.beats.is_empty())
        .collect();
    let times = column_times(&voices, meter);
    let shared = voices.len() > 1;
    let mut notated = notate_voices(bar, tuning, key);
    let mut members: Vec<Vec<Member<'_>>> = times.iter().map(|_| Vec::new()).collect();
    let mut prepared = Vec::with_capacity(voices.len());
    for (index, &(voice, data)) in voices.iter().enumerate() {
        let side = shared.then(|| voice_side(voice));
        let notation = std::mem::take(&mut notated[voice]);
        let raws: Vec<_> = data
            .beats
            .iter()
            .zip(&notation)
            .map(|(beat, spelled)| raw::raw_beat(beat, &spelled.notes))
            .collect();
        let steps: Vec<Vec<i16>> = raws.iter().map(raw::RawBeat::steps).collect();
        let BarBeamPlan {
            beats: plans,
            groups,
            tuplets,
        } = plan_bar(data, meter, &steps, side);
        let mut columns = Vec::with_capacity(data.beats.len());
        let beats = data.starts().into_iter().zip(&data.beats);
        for (((start, beat), raw), (plan, spelled)) in
            beats.zip(raws).zip(plans.into_iter().zip(notation))
        {
            let column = times.binary_search(&start).expect("a column per start");
            columns.push(column);
            members[column].push(Member {
                slot: index,
                voice,
                side,
                data: beat,
                raw,
                plan,
                grace: spelled.grace,
            });
        }
        prepared.push(PreparedVoice {
            voice,
            beats: Vec::with_capacity(data.beats.len()),
            columns,
            beam_groups: groups,
            tuplets,
        });
    }
    let mut masks = Vec::with_capacity(times.len());
    for members in members {
        let (beats, mask) = column::lay_out(members);
        masks.push(mask);
        for (slot, beat) in beats {
            prepared[slot].beats.push(beat);
        }
    }
    PreparedBar {
        voices: prepared,
        times,
        masks,
    }
}

/// Where the columns stand: every beat's start and the end of every short voice. A bar
/// without beats has one column.
fn column_times(voices: &[(usize, &Voice)], meter: TimeSignature) -> Vec<Fraction> {
    let meter = meter.length();
    let mut times = Vec::new();
    for (_, voice) in voices {
        times.extend(voice.starts());
        if voice.length() < meter {
            times.push(voice.length());
        }
    }
    times.sort_unstable();
    times.dedup();
    if times.is_empty() {
        times.push(Fraction::ZERO);
    }
    times
}

/// The prepared first voice of a bar with one voice.
#[cfg(test)]
pub(crate) fn prepare_voice(
    bar: &Bar,
    meter: TimeSignature,
    tuning: Tuning,
    key: Key,
) -> PreparedVoice {
    let prepared = prepare_bar(bar, meter, tuning, key);
    let first = prepared.voices.into_iter().next();
    first.unwrap_or_else(|| PreparedVoice {
        voice: 0,
        beats: Vec::new(),
        columns: Vec::new(),
        beam_groups: Vec::new(),
        tuplets: Vec::new(),
    })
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
    use crate::metrics::{M, T};
    use crate::note_layout::{DOT_GAP, DOT_STEP, DOT_WIDTH, REST_DOT_Y};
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
        let prepared = prepare_voice(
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
        let prepared = prepare_voice(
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
        let prepared = prepare_voice(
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
        let prepared = prepare_voice(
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
        let prepared = prepare_voice(&bar, TimeSignature::COMMON, Tuning::STANDARD, Key::E_MINOR);
        assert!(prepared.beats.is_empty());
    }
}
