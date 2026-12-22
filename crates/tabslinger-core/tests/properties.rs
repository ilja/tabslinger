//! Properties over sequences of editing commands and undo/redo.

use proptest::prelude::*;
use tabslinger_core::{
    AddTrack, Author, Bar, Beat, BeatContent, BeatPosition, ClearMark, ClearRange, ClearSign,
    ClearTechnique, Command, DeleteBars, DeleteBeat, DeleteNote, DeleteTime, DeleteTrack, Document,
    Duration, EndSign, Endings, Fraction, Fret, InsertBars, InsertTime, KeepOnRetune, Key,
    MAX_CAPO, MAX_FRET, MAX_TEMPO, MIN_TEMPO, MakeTuplet, Mark, MasterBar, Mix, MixChange, Mode,
    MoveTrack, Note, NoteInput, NotePosition, NoteValue, PlayCount, RangeEnd, RemoveTuplet,
    SetDuration, SetEnding, SetKey, SetMark, SetNote, SetRepeat, SetSection, SetSign, SetSongInfo,
    SetSwing, SetTechnique, SetTempo, SetTie, SetTimeSignature, SetTrack, SetVoicesEnabled, Sign,
    Song, StartSign, Swing, TUNING_PRESETS, Technique, TimeSignature, Track, TrackSound, Tuning,
    Tuplet, Tuplets, Voice, Volume, WriteBeat, decode_song, encode_song, sample_song,
    tuplet_groups,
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
        tuplet: if triplet {
            Tuplet::TRIPLET.into()
        } else {
            Tuplets::NONE
        },
    })
}

fn beat_position_strategy() -> impl Strategy<Value = BeatPosition> {
    (1u32..=3, 1u32..=10, 1u32..=3, pos_strategy()).prop_map(|(track, bar, voice, pos)| {
        BeatPosition {
            track,
            bar,
            voice,
            pos,
        }
    })
}

fn note_position_strategy() -> impl Strategy<Value = NotePosition> {
    (beat_position_strategy(), 1u8..=7).prop_map(|(beat, string)| NotePosition { beat, string })
}

fn fret_strategy() -> impl Strategy<Value = Fret> {
    prop_oneof![8 => (0u8..=25).prop_map(Fret::Number), 1 => Just(Fret::Muted)]
}

fn note_input_strategy() -> impl Strategy<Value = NoteInput> {
    (1u8..=7, fret_strategy()).prop_map(|(string, fret)| NoteInput { string, fret })
}

fn key_strategy() -> impl Strategy<Value = Key> {
    (-7i8..=7, prop_oneof![Just(Mode::Major), Just(Mode::Minor)])
        .prop_map(|(fifths, mode)| Key::new(fifths, mode).unwrap())
}

fn text_strategy() -> impl Strategy<Value = String> {
    prop::string::string_regex(r"\PC{0,20}").unwrap()
}

fn retune_strategy() -> impl Strategy<Value = Command> {
    (
        1u32..=2,
        prop::option::of(prop::sample::select(
            TUNING_PRESETS
                .iter()
                .map(|preset| preset.tuning)
                .collect::<Vec<_>>(),
        )),
        prop::option::of(0u8..=MAX_CAPO + 1),
        prop_oneof![Just(KeepOnRetune::Frets), Just(KeepOnRetune::Pitches)],
        mix_strategy(),
    )
        .prop_map(|(track, tuning, capo, keep, mix)| {
            Command::SetTrack(SetTrack {
                track,
                name: None,
                instrument: None,
                tuning,
                capo,
                keep,
                mix: MixChange {
                    sound: Some(mix.sound),
                    volume: Some(mix.volume),
                    muted: Some(mix.muted),
                    ..MixChange::default()
                },
            })
        })
}

fn mix_strategy() -> impl Strategy<Value = Mix> {
    (
        prop_oneof![Just(TrackSound::Clean), Just(TrackSound::Distorted)],
        any::<bool>(),
        0u8..=100,
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(|(sound, double_take, volume, muted, solo)| Mix {
            sound,
            double_take,
            volume: Volume::new(volume).expect("a volume in range"),
            muted,
            solo,
        })
}

fn time_strategy() -> impl Strategy<Value = Command> {
    let tuplet = prop::sample::select(vec![(3u8, 2u8), (2, 3), (5, 4), (7, 4), (1, 32)])
        .prop_map(|(n, m)| Tuplet::new(n, m).unwrap());
    prop_oneof![
        (beat_position_strategy(), pos_strategy(), tuplet).prop_map(|(at, to_pos, tuplet)| {
            Command::MakeTuplet(MakeTuplet { at, to_pos, tuplet })
        }),
        beat_position_strategy().prop_map(|at| Command::RemoveTuplet(RemoveTuplet { at })),
        (beat_position_strategy(), pos_strategy())
            .prop_map(|(at, length)| Command::InsertTime(InsertTime { at, length })),
        (beat_position_strategy(), pos_strategy())
            .prop_map(|(at, length)| Command::DeleteTime(DeleteTime { at, length })),
    ]
}

/// Every technique, built from the JSON an agent sends.
fn technique_strategy() -> impl Strategy<Value = Command> {
    let technique = prop::sample::select(vec![
        r#"{"type":"legato"}"#,
        r#"{"type":"slide_out","slide":"shift"}"#,
        r#"{"type":"slide_out","slide":"down"}"#,
        r#"{"type":"slide_in","from":"above"}"#,
        r#"{"type":"vibrato","width":"wide"}"#,
        r#"{"type":"palm_mute"}"#,
        r#"{"type":"let_ring"}"#,
        r#"{"type":"ghost"}"#,
        r#"{"type":"staccato"}"#,
        r#"{"type":"accent","strength":"heavy"}"#,
        r#"{"type":"attack","attack":"slap"}"#,
        r#"{"type":"trill","fret":12}"#,
        r#"{"type":"harmonic","kind":"pinch"}"#,
        r#"{"type":"left_finger","finger":"thumb"}"#,
        r#"{"type":"right_finger","finger":"a"}"#,
        r#"{"type":"grace","on_beat":true,"notes":[{"string":2,"fret":5,"transition":"bend"}]}"#,
        r#"{"type":"grace","notes":[{"string":6,"fret":25}]}"#,
        r#"{"type":"tremolo_picking","speed":"1/8"}"#,
        r#"{"type":"strum","direction":"down"}"#,
        r#"{"type":"rasgueado","pattern":"peami"}"#,
        r#"{"type":"bend","points":[{"time":0,"quarter_tones":0},{"time":12,"quarter_tones":4}]}"#,
        r#"{"type":"whammy","points":[{"time":0,"quarter_tones":-8},{"time":12,"quarter_tones":0}]}"#,
    ]);
    let to = prop::option::weighted(0.3, (1u32..=10, pos_strategy()));
    (
        beat_position_strategy(),
        prop::option::weighted(0.9, 1u8..=7),
        to,
        technique,
        any::<bool>(),
    )
        .prop_map(|(at, string, to, technique, clear)| {
            let technique: Technique = serde_json::from_str(technique).expect("a technique");
            let to = to.map(|(bar, pos)| RangeEnd { bar, pos });
            if clear {
                Command::ClearTechnique(ClearTechnique {
                    at,
                    string,
                    to,
                    kind: technique.kind(),
                })
            } else {
                Command::SetTechnique(SetTechnique {
                    at,
                    string,
                    to,
                    technique,
                })
            }
        })
}

/// Marks, repeats and endings, built from the JSON an agent sends.
fn mark_strategy() -> impl Strategy<Value = Command> {
    let mark = prop::sample::select(vec![
        r#"{"type":"dynamic","level":"ff"}"#,
        r#"{"type":"hairpin","direction":"diminuendo"}"#,
        r#"{"type":"fermata"}"#,
        r#"{"type":"chord_name","name":"Am"}"#,
        r#"{"type":"text","text":"rit."}"#,
        r#"{"type":"sound","sound":"distorted"}"#,
        r#"{"type":"sound","sound":"clean"}"#,
    ]);
    let to = prop::option::weighted(0.3, (1u32..=10, pos_strategy()));
    let numbers = prop::collection::vec(1u8..=8, 0..3);
    prop_oneof![
        (beat_position_strategy(), to, mark, any::<bool>()).prop_map(|(at, to, mark, clear)| {
            let mark: Mark = serde_json::from_str(mark).expect("a mark");
            let to = to.map(|(bar, pos)| RangeEnd { bar, pos });
            if clear {
                Command::ClearMark(ClearMark {
                    at,
                    to,
                    kind: mark.kind(),
                })
            } else {
                Command::SetMark(SetMark { at, to, mark })
            }
        }),
        (
            0u32..=10,
            any::<Option<bool>>(),
            any::<Option<Option<bool>>>(),
            0u8..=17
        )
            .prop_map(|(bar, start, end, count)| Command::SetRepeat(SetRepeat {
                bar,
                start,
                end,
                count: PlayCount::new(count),
            })),
        (0u32..=10, prop::option::of(0u32..=10), numbers).prop_map(|(bar, last_bar, numbers)| {
            Command::SetEnding(SetEnding {
                bar,
                last_bar,
                numbers: Endings::new(numbers).expect("numbers in range"),
            })
        }),
    ]
}

fn setting_strategy() -> impl Strategy<Value = Command> {
    prop_oneof![
        prop::option::of(text_strategy()).prop_map(|title| Command::SetSongInfo(SetSongInfo {
            title,
            ..SetSongInfo::default()
        })),
        (1u32..=10, 0u16..=500).prop_map(|(bar, bpm)| Command::SetTempo(SetTempo { bar, bpm })),
        (1u32..=10, prop::sample::select(Swing::ALL.to_vec()))
            .prop_map(|(bar, swing)| Command::SetSwing(SetSwing { bar, swing })),
        (1u32..=10, prop::sample::select(Sign::ALL.to_vec()))
            .prop_map(|(bar, sign)| Command::SetSign(SetSign { bar, sign })),
        (1u32..=10).prop_map(|bar| Command::ClearSign(ClearSign { bar, at: None })),
        (1u32..=10, key_strategy()).prop_map(|(bar, key)| Command::SetKey(SetKey { bar, key })),
        (1u32..=10, meter_strategy())
            .prop_map(|(bar, sig)| Command::SetTimeSignature(SetTimeSignature { bar, sig })),
        (1u32..=10, prop::option::of(text_strategy()))
            .prop_map(|(bar, name)| Command::SetSection(SetSection { bar, name })),
        retune_strategy(),
    ]
}

fn track_command_strategy() -> impl Strategy<Value = Command> {
    prop_oneof![
        (text_strategy(), prop::option::of(1u32..=4)).prop_map(|(name, at)| {
            Command::AddTrack(AddTrack {
                name,
                instrument: String::new(),
                tuning: Tuning::STANDARD,
                capo: 0,
                at,
            })
        }),
        (1u32..=4).prop_map(|track| Command::DeleteTrack(DeleteTrack { track })),
        (1u32..=4, 1u32..=4).prop_map(|(track, to)| Command::MoveTrack(MoveTrack { track, to })),
        any::<bool>().prop_map(|enabled| Command::SetVoicesEnabled(SetVoicesEnabled { enabled })),
    ]
}

fn command_strategy() -> impl Strategy<Value = Command> {
    prop_oneof![
        setting_strategy(),
        track_command_strategy(),
        time_strategy(),
        technique_strategy(),
        mark_strategy(),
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
        (note_position_strategy(), fret_strategy())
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
        (1u32..=3, 1u32..=3, 1u32..=10, 1u32..=10).prop_map(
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
        assert_eq!(track.bars.len(), song.bars.len(), "track bar count");
        for bar in &track.bars {
            assert!(
                song.voices_enabled || bar.voices.len() == 1,
                "voices are off"
            );
            assert!(
                bar.voices.len() == 1 || !bar.voices.last().unwrap().beats.is_empty(),
                "a trailing voice is empty"
            );
            for voice in &bar.voices {
                for beat in &voice.beats {
                    assert!(
                        beat.duration.dots <= 3,
                        "dots {} out of range",
                        beat.duration.dots
                    );
                    let length = beat.duration.length();
                    assert!(length > Fraction::ZERO, "beat has zero length");
                }
                let groups = tuplet_groups(voice);
                for (index, beat) in voice.beats.iter().enumerate() {
                    for level in 0..3 {
                        let holding = groups
                            .iter()
                            .filter(|group| {
                                group.level == level
                                    && (group.first_beat..=group.last_beat).contains(&index)
                            })
                            .count();
                        let expected = usize::from(level < beat.duration.tuplets.depth());
                        assert_eq!(holding, expected, "beat {index} level {level}");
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
    /// The voice may stay as long as it was, or grow up to the bar.
    longest: Fraction,
}

fn capture_suffix(song: &Song, command: &Command) -> Option<Suffix> {
    let (at, value) = match command {
        Command::WriteBeat(command) => (command.at, command.value),
        Command::SetDuration(command) => (command.at, command.value),
        _ => return None,
    };
    let track_index = usize::try_from(at.track.checked_sub(1)?).ok()?;
    let bar_index = usize::try_from(at.bar.checked_sub(1)?).ok()?;
    let voice_index = usize::try_from(at.voice.checked_sub(1)?).ok()?;
    let bar = song.tracks.get(track_index)?.bars.get(bar_index)?;
    let meter = song.bars.get(bar_index)?.meter.length();
    let duration = value.duration().ok()?;
    let mut end = at.pos + duration.length();
    if end > meter {
        end = meter;
    }
    let old_length = bar
        .voices
        .get(voice_index)
        .map_or(Fraction::ZERO, |voice| voice.length());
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
        longest: old_length.max(meter),
    })
}

fn verify_suffix(song: &Song, suffix: &Suffix) {
    let voice = &song.tracks[suffix.track].bars[suffix.bar].voices[suffix.voice];
    assert!(
        voice.length() <= suffix.longest,
        "the voice grew to {} past {}",
        voice.length(),
        suffix.longest
    );
    let starts = voice.starts();
    for (start, content) in &suffix.beats {
        let index = starts
            .iter()
            .position(|candidate| candidate == start)
            .expect("later beat missing");
        assert_eq!(&voice.beats[index].content, content);
    }
}

/// The numbered notes of each beat of track 1 as they sound, in playing order, with the
/// (bar, voice, position) of the beat as a note position counts them.
fn sounding(song: &Song) -> Vec<((u32, u32, Fraction), Vec<u8>)> {
    let tuning = song.tracks[0].sounding_tuning();
    let mut beats = Vec::new();
    for (bar, data) in (1..).zip(&song.tracks[0].bars) {
        for (voice, data) in (1..).zip(&data.voices) {
            for (beat, pos) in data.beats.iter().zip(data.starts()) {
                let mut pitches: Vec<u8> = beat
                    .content
                    .notes()
                    .filter_map(|note| tuning.sounding_midi(note))
                    .collect();
                pitches.sort_unstable();
                beats.push(((bar, voice, pos), pitches));
            }
        }
    }
    beats
}

proptest! {
    #[test]
    fn keeping_pitches_changes_only_the_reported_notes(command in retune_strategy()) {
        let Command::SetTrack(mut command) = command else {
            unreachable!("retune_strategy makes set_track")
        };
        command.track = 1;
        command.keep = KeepOnRetune::Pitches;
        let mut doc = Document::new(sample_song());
        let before = sounding(doc.song());
        if let Ok(outcome) = doc.apply(Author::User, "retune", &Command::SetTrack(command)) {
            let after = sounding(doc.song());
            prop_assert_eq!(after.len(), before.len());
            for ((place, was), (now_at, now)) in before.iter().zip(&after) {
                prop_assert_eq!(place, now_at);
                let reported = outcome
                    .unfit
                    .iter()
                    .filter(|note| (note.beat.bar, note.beat.voice, note.beat.pos) == *place)
                    .count();
                let mut left = now.clone();
                let lost = was
                    .iter()
                    .filter(|&pitch| match left.iter().position(|kept| kept == pitch) {
                        Some(index) => {
                            left.swap_remove(index);
                            false
                        }
                        None => true,
                    })
                    .count();
                prop_assert!(lost <= reported, "{place:?}: {was:?} became {now:?}");
            }
            for beat in doc.song().tracks[0].bars.iter().flat_map(|bar| &bar.voices[0].beats) {
                let mut strings: Vec<u8> = beat.content.notes().map(|note| note.string).collect();
                let count = strings.len();
                strings.sort_unstable();
                strings.dedup();
                prop_assert_eq!(strings.len(), count);
            }
        }
    }

    #[test]
    fn edits_keep_the_voices_well_formed_and_the_bars_no_longer(ops in prop::collection::vec(op_strategy(), 0..=30)) {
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
    fn every_reachable_song_saves_and_loads(ops in prop::collection::vec(op_strategy(), 0..=30)) {
        let mut doc = Document::new(sample_song());
        for op in ops {
            let _ = apply_op(&mut doc, &op);
        }
        prop_assert_eq!(&decode_song(&encode_song(doc.song())), &Ok(doc.song().clone()));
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

fn meter_strategy() -> impl Strategy<Value = TimeSignature> {
    prop::sample::select(vec![
        TimeSignature {
            numerator: 4,
            denominator: 4,
        },
        TimeSignature {
            numerator: 3,
            denominator: 4,
        },
        TimeSignature {
            numerator: 6,
            denominator: 8,
        },
        TimeSignature {
            numerator: 7,
            denominator: 8,
        },
        TimeSignature {
            numerator: 2,
            denominator: 2,
        },
    ])
}

fn tuplets_strategy() -> impl Strategy<Value = Tuplets> {
    prop::sample::select(vec!["", "3:2", "5:4", "3:2/3:2", "7:4/5:4/3:2"]).prop_map(|text| {
        if text.is_empty() {
            Tuplets::NONE
        } else {
            text.parse().unwrap()
        }
    })
}

fn duration_strategy() -> impl Strategy<Value = Duration> {
    let bases = vec![
        Fraction::new(1, 1),
        Fraction::new(1, 2),
        Fraction::new(1, 4),
        Fraction::new(1, 8),
        Fraction::new(1, 16),
    ];
    let gaps = vec![
        Fraction::new(1, 12),
        Fraction::new(1, 10),
        Fraction::new(3, 8),
    ];
    prop_oneof![
        (prop::sample::select(bases), 0u8..=3, tuplets_strategy()).prop_map(
            |(base, dots, tuplets)| Duration {
                base,
                dots,
                tuplets
            }
        ),
        prop::sample::select(gaps).prop_map(|base| Duration {
            base,
            dots: 0,
            tuplets: Tuplets::NONE
        }),
    ]
}

fn content_strategy() -> impl Strategy<Value = BeatContent> {
    (
        any::<bool>(),
        prop::sample::subsequence(vec![1u8, 2, 3, 4, 5, 6], 0..=6),
    )
        .prop_flat_map(|(reverse, strings)| {
            let mut strings = strings;
            if reverse {
                strings.reverse();
            }
            let attrs = prop::collection::vec(
                (
                    prop_oneof![(0u8..=24).prop_map(Fret::Number), Just(Fret::Muted),],
                    any::<bool>(),
                ),
                strings.len(),
            );
            attrs.prop_map(move |attrs| {
                let mut notes = strings
                    .iter()
                    .zip(attrs)
                    .map(|(&string, (fret, tied))| Note {
                        string,
                        fret,
                        tied,
                        marks: Default::default(),
                    });
                match notes.next() {
                    None => BeatContent::Rest,
                    Some(first) => BeatContent::Notes {
                        first,
                        others: notes.collect(),
                    },
                }
            })
        })
}

fn beat_strategy() -> impl Strategy<Value = Beat> {
    (duration_strategy(), content_strategy()).prop_map(|(duration, content)| Beat {
        duration,
        content,
        marks: Default::default(),
    })
}

fn voice_strategy() -> impl Strategy<Value = Voice> {
    prop::collection::vec(beat_strategy(), 0..=8).prop_map(|beats| Voice { beats })
}

fn tuning_strategy() -> impl Strategy<Value = Tuning> {
    prop_oneof![
        Just(Tuning::STANDARD),
        prop::collection::vec(0u8..=127 - MAX_FRET, 6).prop_map(|midi| Tuning {
            open_midi: midi.try_into().expect("six pitches"),
        }),
    ]
}

fn master_bar_strategy() -> impl Strategy<Value = MasterBar> {
    (
        meter_strategy(),
        key_strategy(),
        MIN_TEMPO..=MAX_TEMPO,
        prop::option::of(text_strategy()),
        prop::sample::select(Swing::ALL.to_vec()),
        prop::option::of(prop::sample::select(vec![
            StartSign::Segno,
            StartSign::Coda,
        ])),
        prop::option::of(prop::sample::select(vec![
            EndSign::ToCoda,
            EndSign::Fine,
            EndSign::Dc,
            EndSign::DsAlCoda,
        ])),
    )
        .prop_map(
            |(meter, key, tempo_bpm, section, swing, start_sign, end_sign)| MasterBar {
                meter,
                key,
                tempo_bpm,
                section,
                repeat_start: meter.numerator == 3,
                repeat_end: PlayCount::new(meter.numerator),
                ending: Endings::new([meter.denominator]).unwrap_or_default(),
                swing,
                start_sign,
                end_sign,
            },
        )
}

fn track_strategy(bar_count: usize) -> impl Strategy<Value = Track> {
    (
        text_strategy(),
        tuning_strategy(),
        0u8..=MAX_CAPO,
        mix_strategy(),
        prop::collection::vec(prop::collection::vec(voice_strategy(), 1..=4), bar_count),
    )
        .prop_map(|(name, tuning, capo, mix, bars)| Track {
            mix,
            instrument: name.clone(),
            name,
            tuning,
            // A capo that would push the top fret past MIDI is not a valid track.
            capo: if tuning.fits_capo(capo) { capo } else { 0 },
            bars: bars.into_iter().map(|voices| Bar { voices }).collect(),
        })
}

fn song_strategy() -> impl Strategy<Value = Song> {
    (1usize..=2, 1usize..=6).prop_flat_map(|(track_count, bar_count)| {
        (
            text_strategy(),
            text_strategy(),
            text_strategy(),
            prop::collection::vec(master_bar_strategy(), bar_count),
            prop::collection::vec(track_strategy(bar_count), track_count),
        )
            .prop_map(|(title, subtitle, artist, bars, mut tracks)| {
                for bar in tracks.iter_mut().flat_map(|track| &mut track.bars) {
                    bar.trim_voices();
                }
                let voices_enabled = tracks
                    .iter()
                    .flat_map(|track| &track.bars)
                    .any(|bar| bar.voices.len() > 1);
                Song {
                    voices_enabled,
                    title,
                    subtitle,
                    artist,
                    bars,
                    tracks,
                }
            })
    })
}

proptest! {
    #[test]
    fn save_then_load_returns_the_same_song(song in song_strategy()) {
        prop_assert_eq!(decode_song(&encode_song(&song)), Ok(song));
    }
}
