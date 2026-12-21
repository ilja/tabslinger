//! The tones on the strings: each starts with a pick, and hammer-ons, slides, ties and bends
//! carry it on.

use tabslinger_core::{Fret, Note, Track};

use super::attack::{mute_depth, picked, strength};
use super::offset::Line;
use super::strikes::{Lead, Strike};
use super::strokes::{Stroke, strokes};
use super::tone::Tone;
use crate::feel::{HAMMER_SCALE, SLIDE_GLIDE_S, STACCATO_SHARE};
use crate::time_map::SAME_TIME_S;
use crate::{EventKind, STRINGS};

/// Where a voice left a string.
#[derive(Clone, Copy)]
struct Left {
    tone: usize,
    strike: usize,
    lead: Option<Lead>,
}

struct Player<'a> {
    open: [f64; STRINGS],
    voices: &'a [Vec<Strike<'a>>],
    tones: Vec<Tone>,
    /// The newest tone of each string.
    holder: [Option<usize>; STRINGS],
    /// Per voice, where it left each string.
    left: Vec<[Option<Left>; STRINGS]>,
}

/// The tones of the strikes of all voices.
pub fn tones(track: &Track, voices: &[Vec<Strike>]) -> Vec<Tone> {
    let mut player = Player {
        open: track.sounding_tuning().open_midi.map(f64::from),
        voices,
        tones: Vec::new(),
        holder: [None; STRINGS],
        left: vec![[None; STRINGS]; voices.len()],
    };
    let mut order: Vec<(usize, usize)> = voices
        .iter()
        .enumerate()
        .flat_map(|(voice, strikes)| (0..strikes.len()).map(move |index| (voice, index)))
        .collect();
    order.sort_by(|&(a, i), &(b, j)| {
        voices[a][i]
            .start
            .total_cmp(&voices[b][j].start)
            .then(a.cmp(&b))
    });
    for (voice, index) in order {
        player.strike(voice, index);
    }
    player.tones.iter_mut().for_each(Tone::finish);
    player.whammy();
    player.tones
}

impl Player<'_> {
    fn strike(&mut self, voice: usize, index: usize) {
        let strike = &self.voices[voice][index];
        let ring_until = self.ring_end(voice, index);
        for (number, stroke) in strokes(strike).iter().enumerate() {
            for &(note, delay) in &stroke.notes {
                self.note(voice, index, number, stroke, note, delay, ring_until);
            }
        }
    }

    /// Where let ring lets go: the start of the voice's next beat without it.
    fn ring_end(&self, voice: usize, index: usize) -> f64 {
        let strikes = &self.voices[voice];
        let after = strikes[index + 1..]
            .iter()
            .find(|strike| !strike.grace && !strike.notes.iter().any(|note| note.marks.let_ring));
        after.map_or_else(
            || strikes.iter().map(|strike| strike.end).fold(0.0, f64::max),
            |strike| strike.start,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one note of one stroke of a strike"
    )]
    fn note(
        &mut self,
        voice: usize,
        index: usize,
        number: usize,
        stroke: &Stroke,
        note: Note,
        delay: f64,
        ring_until: f64,
    ) {
        let strike = &self.voices[voice][index];
        let string = usize::from(note.string - 1);
        let at = stroke.start + delay;
        let velocity = strength(strike.velocity, note).clamp(0.05, 1.0);
        let end = if note.marks.let_ring {
            ring_until.max(stroke.end)
        } else if note.marks.staccato {
            at + (stroke.end - at) * STACCATO_SHARE
        } else {
            stroke.end
        };

        // Only the first stroke can carry a note on.
        let from = self.left[voice][string]
            .filter(|_| number == 0)
            .filter(|left| self.holder[string] == Some(left.tone))
            .filter(|left| self.follows(voice, left.strike, index));
        let carried = from.and_then(|left| self.carry(left, note, at, velocity, end));
        let tone = carried.unwrap_or_else(|| {
            let tone = picked(self.open[string], string, voice, note, at, velocity);
            self.tones.push(tone);
            self.tones.len() - 1
        });
        self.holder[string] = Some(tone);

        let lead = match from {
            // A tied note passes on how the first one leads.
            Some(left) if note.tied => strike.lead(note).or(left.lead),
            _ => strike.lead(note),
        };
        self.left[voice][string] = Some(Left {
            tone,
            strike: index,
            lead,
        });

        let tone = &mut self.tones[tone];
        tone.end = end.max(tone.start);
        tone.slide_out = note
            .marks
            .slide_out
            .or(tone.slide_out.filter(|_| note.tied));
        tone.shake(note, at, tone.end);
        if let Some(bend) = note.marks.bend {
            // From the pick as played, so the curve starts where it says.
            let curve = Line::of_curve(bend.points(), at, stroke.end);
            tone.offsets.bends.push(curve.raised(tone.raised));
        }
        if let Some(trill) = note.marks.trill {
            tone.trill(trill, self.open[string], stroke, strike.whole, velocity);
        }
    }

    /// True when nothing but grace notes of other strings lies between the two strikes.
    fn follows(&self, voice: usize, before: usize, index: usize) -> bool {
        let strikes = &self.voices[voice];
        strikes[before + 1..index].iter().all(|strike| strike.grace)
            && strikes[index].played <= strikes[before].played + 1
    }

    /// Carry the tone the voice left into `note`, when it leads there or is tied. None when the
    /// note is picked.
    fn carry(&mut self, left: Left, note: Note, at: f64, velocity: f64, end: f64) -> Option<usize> {
        let tone = &mut self.tones[left.tone];
        let string = tone.string;
        let (pitch, fret) = match note.fret {
            Fret::Number(fret) => (self.open[string] + f64::from(fret), fret),
            Fret::Muted => (self.open[string], 0),
        };
        if !note.tied {
            // A ringing note is still there when the next one comes.
            let arrival = tone.end.min(at);
            match left.lead? {
                Lead::ShiftSlide => {
                    tone.slide(pitch, SLIDE_GLIDE_S, arrival);
                    return None;
                }
                Lead::LegatoSlide => tone.slide(pitch, SLIDE_GLIDE_S, arrival),
                Lead::Hammer => {
                    let velocity = velocity * HAMMER_SCALE;
                    tone.changes
                        .push((at, EventKind::Hammer { pitch, velocity }));
                }
                Lead::Bend => {
                    tone.raised = pitch - tone.fretted;
                    let halfway = at + (end - at) / 2.0;
                    tone.offsets
                        .bends
                        .push(Line::rise(tone.raised, at, halfway));
                }
            }
            // A bend of the note before ends here.
            if left.lead != Some(Lead::Bend) {
                if !tone.offsets.bends.is_empty() {
                    tone.offsets.bends.push(Line::rise(0.0, at, at));
                }
                tone.fretted = pitch;
                tone.fret = fret;
                tone.raised = 0.0;
            }
        }
        if note.tied && note.marks.trill.is_none() {
            tone.end_trill(at, velocity);
        }
        let mute = mute_depth(note);
        if mute != tone.mute {
            tone.mute = mute;
            tone.changes.push((at, EventKind::Mute { depth: mute }));
        }
        Some(left.tone)
    }

    /// The bar moves every string that sounds while it moves.
    fn whammy(&mut self) {
        for strike in self.voices.iter().flatten() {
            let Some(curve) = &strike.marks.whammy else {
                continue;
            };
            let sounding = self.tones.iter_mut().filter(|tone| {
                tone.start < strike.end - SAME_TIME_S && tone.end > strike.start + SAME_TIME_S
            });
            for tone in sounding {
                let line = Line::of_curve(curve.points(), strike.start, strike.end);
                tone.offsets.added.push(line);
            }
        }
    }
}
