//! The tones on the strings: each starts with a pick, and hammer-ons, slides, ties and bends
//! carry it on.

use tabslinger_core::{Fret, Note, Strum, Track};

use super::attack::{mute_depth, picked, strength};
use super::offset::Line;
use super::strikes::{Lead, Strike};
use super::strokes::{Stroke, strokes};
use super::tone::Tone;
use crate::feel::{HAMMER_SCALE, SLIDE_GLIDE_S, STACCATO_SHARE, UP_STROKE_SCALE};
use crate::time_map::SAME_TIME_S;
use crate::{EventKind, STRINGS};

/// Where a voice left a string.
#[derive(Clone, Copy)]
struct Left {
    tone: usize,
    strike: usize,
    lead: Option<Lead>,
}

/// Which stroke of its strike a note is played by.
#[derive(Clone, Copy)]
struct Place {
    first: bool,
    last: bool,
    /// When the first stroke reaches the note: bend and vibrato run from here.
    from: f64,
}

struct Player<'a> {
    open: [f64; STRINGS],
    voices: &'a [Vec<Strike<'a>>],
    /// Per voice and strike, where let ring lets go.
    ring_ends: Vec<Vec<f64>>,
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
        ring_ends: voices.iter().map(|strikes| ring_ends(strikes)).collect(),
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
        let strokes = strokes(strike);
        let ring_until = self.ring_ends[voice][index];
        for (number, stroke) in strokes.iter().enumerate() {
            for &(note, delay) in &stroke.notes {
                let first = &strokes[0];
                let reached = first
                    .notes
                    .iter()
                    .find(|(struck, _)| struck.string == note.string);
                let place = Place {
                    first: number == 0,
                    last: number + 1 == strokes.len(),
                    from: first.start + reached.map_or(0.0, |&(_, delay)| delay),
                };
                self.note(voice, index, place, stroke, note, delay, ring_until);
            }
        }
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one note of one stroke of a strike"
    )]
    fn note(
        &mut self,
        voice: usize,
        index: usize,
        place: Place,
        stroke: &Stroke,
        mut note: Note,
        delay: f64,
        ring_until: f64,
    ) {
        // Tremolo and rasgueado strokes are one note: it slides in once and out once.
        if !place.first {
            note.marks.slide_in = None;
        }
        let strike = &self.voices[voice][index];
        let string = usize::from(note.string - 1);
        let at = stroke.start + delay;
        let pick = match strike.marks.played_pick_stroke() {
            Some(Strum::Up) if place.first => UP_STROKE_SCALE,
            _ => 1.0,
        };
        let velocity = (strength(strike.velocity, note) * pick).clamp(0.05, 1.0);
        // A scrape lasts its beat.
        let scraped = note.marks.pick_scrape.is_some() && !note.tied;
        let end = if note.marks.let_ring && !scraped {
            ring_until.max(stroke.end)
        } else if note.marks.staccato {
            at + (stroke.end - at) * STACCATO_SHARE
        } else {
            stroke.end
        };

        // Only the first stroke can carry a note on.
        let from = self.left[voice][string]
            .filter(|_| place.first && !scraped)
            .filter(|left| self.holder[string] == Some(left.tone))
            .filter(|left| self.follows(voice, left.strike, index, note));
        let raked = strike.raked;
        let carried = from.and_then(|left| self.carry(left, note, raked, at, velocity, end));
        let tone = carried.unwrap_or_else(|| {
            let tone = picked(self.open[string], string, voice, note, at, velocity);
            self.tones.push(tone);
            self.tones.len() - 1
        });
        self.holder[string] = Some(tone);
        let vibrato = self.left[voice][string]
            .filter(|_| !place.first)
            .and_then(|before| self.tones[before.tone].vibrato);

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
            .or(tone.slide_out.filter(|_| note.tied))
            .filter(|_| place.last);
        tone.vibrato = vibrato.or(tone.vibrato);
        let shaken_until = if place.last { tone.end } else { strike.end };
        tone.shake(note, at, shaken_until);
        if let Some(bend) = note.marks.bend {
            // From the pick as played, so the curve starts where it says.
            let curve = Line::of_curve(bend.points(), place.from, strike.end);
            tone.offsets.bends.push(curve.raised(tone.raised));
        }
        if let Some(trill) = note.marks.trill {
            tone.trill(trill, self.open[string], stroke, strike.whole, velocity);
        }
    }

    /// True when nothing but grace notes lies between the two strikes. A tie also holds over
    /// beats that leave its string alone.
    fn follows(&self, voice: usize, before: usize, index: usize, note: Note) -> bool {
        self.voices[voice][before..=index].windows(2).all(|pair| {
            let [earlier, later] = pair else { return true };
            later.played <= earlier.played + 1
        }) && self.voices[voice][before + 1..index].iter().all(|between| {
            let leaves_the_string = !between.notes.is_empty()
                && between
                    .notes
                    .iter()
                    .all(|other| other.string != note.string);
            between.grace || (note.tied && leaves_the_string)
        })
    }

    /// Carry the tone the voice left into `note`, when it leads there or is tied. None when the
    /// note is picked.
    fn carry(
        &mut self,
        left: Left,
        note: Note,
        raked: bool,
        at: f64,
        velocity: f64,
        end: f64,
    ) -> Option<usize> {
        let tone = &mut self.tones[left.tone];
        let string = tone.string;
        let (pitch, fret) = match note.fret {
            Fret::Number(fret) => (self.open[string] + f64::from(fret), fret),
            Fret::Muted => (self.open[string], 0),
        };
        if !note.tied {
            // A rake ends on a picked note: nothing hammers or slides into it unpicked.
            let lead = left.lead.filter(|&lead| !raked || lead == Lead::ShiftSlide);
            // A ringing note is still there when the next one comes.
            let arrival = tone.end.min(at);
            match lead? {
                Lead::ShiftSlide => {
                    tone.slide(pitch, SLIDE_GLIDE_S, arrival);
                    return None;
                }
                Lead::LegatoSlide => tone.slide(pitch, SLIDE_GLIDE_S, arrival),
                Lead::Hammer => {
                    let velocity = velocity * HAMMER_SCALE;
                    tone.hammer(at, pitch, velocity);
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
        if note.tied {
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
        let sounding = Sounding::of(&self.tones);
        for strike in self.voices.iter().flatten() {
            let Some(curve) = &strike.marks.whammy else {
                continue;
            };
            let line = Line::of_curve(curve.points(), strike.start, strike.end);
            for tone in sounding.during(&self.tones, strike.start, strike.end) {
                self.tones[tone].offsets.added.push(line.clone());
            }
        }
    }
}

/// The tones of each string in time order, each heard until the next one takes the string.
struct Sounding([Vec<(f64, usize)>; STRINGS]);

impl Sounding {
    /// `(heard until, tone)` of each string.
    fn of(tones: &[Tone]) -> Self {
        let mut strings: [Vec<(f64, usize)>; STRINGS] = Default::default();
        for (index, tone) in tones.iter().enumerate() {
            strings[tone.string].push((tone.end, index));
        }
        for string in &mut strings {
            string.sort_by(|a, b| tones[a.1].start.total_cmp(&tones[b.1].start));
            let mut next = f64::INFINITY;
            for (until, index) in string.iter_mut().rev() {
                // Tones picked at one time are all heard until the string's next pick.
                *until = until.min(next);
                let start = tones[*index].start;
                if next - start >= SAME_TIME_S {
                    next = start;
                }
            }
        }
        Self(strings)
    }

    fn during(&self, tones: &[Tone], start: f64, end: f64) -> Vec<usize> {
        let mut found = Vec::new();
        for string in &self.0 {
            let first = string.partition_point(|&(until, _)| until <= start + SAME_TIME_S);
            found.extend(
                string[first..]
                    .iter()
                    .take_while(|&&(_, tone)| tones[tone].start < end - SAME_TIME_S)
                    .map(|&(_, tone)| tone),
            );
        }
        found
    }
}

/// For each strike, the start of the voice's next beat without let ring, or else the end of the
/// voice.
fn ring_ends(strikes: &[Strike]) -> Vec<f64> {
    let last = strikes.iter().map(|strike| strike.end).fold(0.0, f64::max);
    let mut next = last;
    let mut ends: Vec<f64> = strikes
        .iter()
        .rev()
        .map(|strike| {
            let end = next;
            if !strike.grace && !strike.notes.iter().any(|note| note.marks.let_ring) {
                next = strike.start;
            }
            end
        })
        .collect();
    ends.reverse();
    ends
}
