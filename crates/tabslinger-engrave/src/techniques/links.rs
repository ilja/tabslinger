//! Which notes lead into which: hammer-ons, pull-offs and slides to a next note.

use tabslinger_core::{Bar, Fret, MAX_VOICES, Note, SlideOut, next_note};

/// A note of one voice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct NoteAt {
    pub(crate) bar: usize,
    pub(crate) beat: usize,
    pub(crate) string: u8,
    pub(crate) fret: Fret,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LinkKind {
    Hammer,
    Pull,
    ShiftSlide,
    LegatoSlide,
}

impl LinkKind {
    /// The notes are not picked again, so the staff joins them with a slur.
    pub(crate) fn is_slurred(self) -> bool {
        self != LinkKind::ShiftSlide
    }

    pub(crate) fn is_slide(self) -> bool {
        matches!(self, LinkKind::ShiftSlide | LinkKind::LegatoSlide)
    }
}

/// From a note to the next note on its string.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Link {
    pub(crate) voice: usize,
    pub(crate) from: NoteAt,
    pub(crate) to: NoteAt,
    pub(crate) kind: LinkKind,
}

/// Every link of one track, voice by voice in the order of the source notes. A mark whose
/// next note core does not find gives none.
pub(crate) fn note_links(bars: &[Bar]) -> Vec<Link> {
    let mut links = Vec::new();
    for voice in 0..MAX_VOICES as usize {
        for (bar, data) in bars.iter().enumerate() {
            let beats = data.voices.get(voice).map_or(&[][..], |voice| &voice.beats);
            for (beat, data) in beats.iter().enumerate() {
                for note in data.content.notes() {
                    let from = NoteAt {
                        bar,
                        beat,
                        string: note.string,
                        fret: note.fret,
                    };
                    links.extend(link_from(bars, voice, from, note));
                }
            }
        }
    }
    links
}

fn link_from(bars: &[Bar], voice: usize, from: NoteAt, note: Note) -> Option<Link> {
    if !note.marks.legato && note.marks.slide_out.is_none() {
        return None;
    }
    let (bar, beat) = next_note(bars, from.bar, voice, from.beat, from.string)?;
    let mut notes = bars[bar].voices[voice].beats[beat].content.notes();
    let to = notes.find(|to| to.string == from.string)?;
    Some(Link {
        voice,
        from,
        to: NoteAt {
            bar,
            beat,
            string: to.string,
            fret: to.fret,
        },
        kind: kind_of(note, to)?,
    })
}

/// How `from` leads into `to`, if it does.
fn kind_of(from: Note, to: Note) -> Option<LinkKind> {
    match from.marks.slide_out {
        Some(SlideOut::Shift) => return Some(LinkKind::ShiftSlide),
        Some(SlideOut::Legato) => return Some(LinkKind::LegatoSlide),
        Some(SlideOut::Down | SlideOut::Up) | None => {}
    }
    let pulls = match (from.fret, to.fret) {
        (Fret::Number(before), Fret::Number(after)) => after < before,
        _ => false,
    };
    from.marks.legato.then_some(if pulls {
        LinkKind::Pull
    } else {
        LinkKind::Hammer
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{Beat, BeatContent, Duration, Voice};

    fn bar(notes: &[(u8, u8, bool)]) -> Bar {
        let beats = notes
            .iter()
            .map(|&(string, fret, legato)| {
                let mut note = Note::new(string, Fret::Number(fret));
                note.marks.legato = legato;
                Beat {
                    duration: Duration::plain(4),
                    content: BeatContent::Notes {
                        first: note,
                        others: Vec::new(),
                    },
                    marks: Default::default(),
                }
            })
            .collect();
        Bar {
            voices: vec![Voice { beats }],
        }
    }

    #[test]
    fn a_legato_note_joins_only_the_note_in_the_beat_right_after_it() {
        // The first note on string 2 has another string's beat before the next one.
        let bars = [
            bar(&[(2, 5, true), (3, 4, true), (2, 7, true)]),
            bar(&[(2, 5, false)]),
        ];
        let links: Vec<(usize, usize, LinkKind)> = note_links(&bars)
            .iter()
            .map(|link| (link.from.beat, link.to.beat, link.kind))
            .collect();
        assert_eq!(links, [(2, 0, LinkKind::Pull)]);
    }
}
