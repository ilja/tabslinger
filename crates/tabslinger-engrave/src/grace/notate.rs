//! The notation of a voice with its grace notes, and their places before their beats.

use tabslinger_core::{
    Beat, BeatContent, Duration, GraceNote, Key, NotatedNote, Note, Tuning, Voice, notate_voice,
};

use crate::beat_spacing::mask_width;
use crate::grace;
use crate::notation::PreparedBeat;
use crate::techniques::extra_room;

/// The notation of one beat's notes and grace notes.
pub(crate) struct Notated {
    pub(crate) grace: Vec<(GraceNote, NotatedNote)>,
    pub(crate) main: Vec<NotatedNote>,
}

/// Spell the voice with its grace notes in their places, so that the accidentals of the bar
/// count them.
pub(crate) fn notate_with_grace(voice: &Voice, tuning: Tuning, key: Key) -> Vec<Notated> {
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

pub(crate) fn add_grace(
    prepared: &mut PreparedBeat,
    beat: &Beat,
    notes: Vec<(GraceNote, NotatedNote)>,
) {
    let mask = beat
        .content
        .notes()
        .map(|note| mask_width(note.fret))
        .fold(0.0_f64, f64::max);
    let before = prepared.left.max(mask / 2.0 + extra_room(beat).0);
    (prepared.grace, prepared.grace_left) = grace::place(notes, before);
}
