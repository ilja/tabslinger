//! Which notes lead into which: hammer-ons, pull-offs and slides to a next note.

use std::collections::HashMap;

use tabslinger_core::{Bar, Fret, Note, SlideOut};

/// A note of the first voice.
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
    pub(crate) from: NoteAt,
    pub(crate) to: NoteAt,
    pub(crate) kind: LinkKind,
}

/// Every link of one track, in the order of the target notes. A mark without a next note on
/// its string gives none.
pub(crate) fn note_links(bars: &[Bar]) -> Vec<Link> {
    let mut links = Vec::new();
    let mut waiting: HashMap<u8, (NoteAt, Note)> = HashMap::new();
    for (bar, data) in bars.iter().enumerate() {
        let beats = data.voices.first().map_or(&[][..], |voice| &voice.beats);
        for (beat, data) in beats.iter().enumerate() {
            for note in data.content.notes() {
                let to = NoteAt {
                    bar,
                    beat,
                    string: note.string,
                    fret: note.fret,
                };
                if let Some((from, source)) = waiting.remove(&note.string)
                    && let Some(kind) = kind_of(source, note)
                {
                    links.push(Link { from, to, kind });
                }
                waiting.insert(note.string, (to, note));
            }
        }
    }
    links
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
    fn a_legato_note_joins_the_next_note_on_its_string_also_over_a_barline() {
        let bars = [
            bar(&[(2, 5, true), (3, 4, true), (2, 7, true)]),
            bar(&[(2, 5, false)]),
        ];
        let links: Vec<(usize, usize, LinkKind)> = note_links(&bars)
            .iter()
            .map(|link| (link.from.beat, link.to.beat, link.kind))
            .collect();
        // String 3 has no next note, so it gives no link.
        assert_eq!(links, [(0, 2, LinkKind::Hammer), (2, 0, LinkKind::Pull)]);
    }
}
