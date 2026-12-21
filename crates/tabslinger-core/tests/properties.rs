//! Properties over sequences of editing commands and undo/redo.

use proptest::prelude::*;
use tabslinger_core::{
    Author, BeatContent, BeatPosition, ClearRange, Command, DeleteBars, DeleteBeat, DeleteNote,
    Document, Fraction, InsertBars, NoteInput, NotePosition, NoteValue, SetDuration, SetNote,
    SetTie, Song, Tuplet, WriteBeat, sample_song,
};

#[derive(Clone, Debug)]
enum Op {
    Command(Command),
    Undo,
    Redo,
}

fn pos_strategy() -> impl Strategy<Value = Fraction> {
    (0u8..11).prop_map(|index| match index {
        0 => Fraction::ZERO,
        1 => Fraction::new(1, 16),
        2 => Fraction::new(1, 8),
        3 => Fraction::new(1, 4),
        4 => Fraction::new(3, 8),
        5 => Fraction::new(1, 2),
        6 => Fraction::new(5, 8),
        7 => Fraction::new(3, 4),
        8 => Fraction::new(7, 8),
        9 => Fraction::new(1, 12),
        _ => Fraction::new(1, 1),
    })
}

fn note_value_strategy() -> impl Strategy<Value = NoteValue> {
    (0u8..5, 0u8..=2, any::<bool>()).prop_map(|(power, dots, triplet)| NoteValue {
        length: Fraction::new(1, 1_i64 << power),
        dots,
        tuplet: triplet.then_some(Tuplet { n: 3, m: 2 }),
    })
}

fn beat_position_strategy() -> impl Strategy<Value = BeatPosition> {
    (1u32..=10, 1u32..=2, pos_strategy()).prop_map(|(bar, voice, pos)| BeatPosition {
        track: 1,
        bar,
        voice,
        pos,
    })
}

fn note_position_strategy() -> impl Strategy<Value = NotePosition> {
    (beat_position_strategy(), 1u8..=7).prop_map(|(beat, string)| NotePosition { beat, string })
}

fn note_input_strategy() -> impl Strategy<Value = NoteInput> {
    (1u8..=7, 0u8..=25).prop_map(|(string, fret)| NoteInput { string, fret })
}

fn command_strategy() -> impl Strategy<Value = Command> {
    prop_oneof![
        (
            beat_position_strategy(),
            note_value_strategy(),
            prop::collection::vec(note_input_strategy(), 0..=3),
        )
            .prop_map(|(at, value, notes)| Command::WriteBeat(WriteBeat {
                at,
                value,
                notes
            })),
        (note_position_strategy(), 0u8..=25)
            .prop_map(|(at, fret)| Command::SetNote(SetNote { at, fret })),
        note_position_strategy().prop_map(|at| Command::DeleteNote(DeleteNote { at })),
        (beat_position_strategy(), note_value_strategy())
            .prop_map(|(at, value)| Command::SetDuration(SetDuration { at, value })),
        beat_position_strategy().prop_map(|at| Command::DeleteBeat(DeleteBeat { at })),
        (note_position_strategy(), any::<bool>())
            .prop_map(|(at, tied)| Command::SetTie(SetTie { at, tied })),
        (1u32..=10, 0u32..=3)
            .prop_map(|(bar, count)| Command::InsertBars(InsertBars { bar, count })),
        (1u32..=10, 0u32..=3)
            .prop_map(|(bar, count)| Command::DeleteBars(DeleteBars { bar, count })),
        (1u32..=2, 1u32..=2, 1u32..=10, 1u32..=10).prop_map(
            |(track, voice, first_bar, last_bar)| {
                Command::ClearRange(ClearRange {
                    track,
                    voice,
                    first_bar,
                    last_bar,
                })
            },
        ),
    ]
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => command_strategy().prop_map(Op::Command),
        1 => Just(Op::Undo),
        1 => Just(Op::Redo),
    ]
}

fn apply_op(doc: &mut Document, op: &Op) -> Result<(), ()> {
    match op {
        Op::Command(command) => doc
            .apply(Author::User, "property", command)
            .map(|_| ())
            .map_err(|_| ()),
        Op::Undo => doc.undo().map(|_| ()).map_err(|_| ()),
        Op::Redo => doc.redo().map(|_| ()).map_err(|_| ()),
    }
}

fn check_voices(song: &Song) {
    for track in &song.tracks {
        for bar in &track.bars {
            for voice in &bar.voices {
                let starts = voice.starts();
                let mut ends = Vec::with_capacity(voice.beats.len());
                for beat in &voice.beats {
                    assert!(
                        beat.duration.dots <= 3,
                        "dots {} out of range",
                        beat.duration.dots
                    );
                    let length = beat.duration.length();
                    assert!(length > Fraction::ZERO, "beat has zero length");
                    ends.push(length);
                }
                for index in 0..voice.beats.len() {
                    let end = starts[index] + ends[index];
                    if let Some(&next_start) = starts.get(index + 1) {
                        assert!(
                            next_start >= end,
                            "beats overlap at {} and {}",
                            starts[index],
                            next_start
                        );
                    }
                }
            }
        }
    }
}

struct Suffix {
    track: usize,
    bar: usize,
    voice: usize,
    beats: Vec<(Fraction, BeatContent)>,
}

fn capture_suffix(song: &Song, command: &Command) -> Option<Suffix> {
    let (at, value) = match command {
        Command::WriteBeat(command) => (command.at, command.value),
        Command::SetDuration(command) => (command.at, command.value),
        _ => return None,
    };
    if at.track != 1 {
        return None;
    }
    let track_index = 0;
    let bar_index = usize::try_from(at.bar.checked_sub(1)?).ok()?;
    let voice_index = usize::try_from(at.voice.checked_sub(1)?).ok()?;
    let bar = song.tracks.get(track_index)?.bars.get(bar_index)?;
    let meter = bar.meter.length();
    let duration = value.duration().ok()?;
    let mut end = at.pos + duration.length();
    if end > meter {
        end = meter;
    }
    let beats = match bar.voices.get(voice_index) {
        Some(voice) => {
            let starts = voice.starts();
            voice
                .beats
                .iter()
                .enumerate()
                .filter(|(index, _)| starts[*index] >= end)
                .map(|(index, beat)| (starts[index], beat.content.clone()))
                .collect()
        }
        None => Vec::new(),
    };
    Some(Suffix {
        track: track_index,
        bar: bar_index,
        voice: voice_index,
        beats,
    })
}

fn verify_suffix(song: &Song, suffix: &Suffix) {
    let voice = &song.tracks[suffix.track].bars[suffix.bar].voices[suffix.voice];
    let starts = voice.starts();
    for (start, content) in &suffix.beats {
        let index = starts
            .iter()
            .position(|candidate| candidate == start)
            .expect("later beat missing");
        assert_eq!(&voice.beats[index].content, content);
    }
}

proptest! {
    #[test]
    fn no_two_beats_overlap(ops in prop::collection::vec(op_strategy(), 0..=30)) {
        let mut doc = Document::new(sample_song());
        for op in ops {
            let suffix = match &op {
                Op::Command(command) => capture_suffix(doc.song(), command),
                Op::Undo | Op::Redo => None,
            };
            let result = apply_op(&mut doc, &op);
            check_voices(doc.song());
            if result.is_ok()
                && let Some(suffix) = suffix
            {
                verify_suffix(doc.song(), &suffix);
            }
        }
    }

    #[test]
    fn undo_then_redo_restores_the_song(ops in prop::collection::vec(op_strategy(), 0..=30)) {
        let mut doc = Document::new(sample_song());
        for op in ops {
            let _ = apply_op(&mut doc, &op);
            let before_song = doc.song().clone();
            let before_revision = doc.revision();
            if doc.undo().is_ok() {
                prop_assert!(doc.redo().is_ok());
                prop_assert_eq!(doc.song(), &before_song);
                prop_assert_eq!(doc.revision(), before_revision + 2);
            }
        }
    }

    #[test]
    fn failed_commands_change_nothing(ops in prop::collection::vec(op_strategy(), 0..=30)) {
        let mut doc = Document::new(sample_song());
        for op in ops {
            let before_song = doc.song().clone();
            let before_revision = doc.revision();
            let before_history = doc.history();
            if apply_op(&mut doc, &op).is_err() {
                prop_assert_eq!(doc.song(), &before_song);
                prop_assert_eq!(doc.revision(), before_revision);
                prop_assert_eq!(doc.history(), before_history);
            }
        }
    }
}
