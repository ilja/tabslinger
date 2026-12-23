//! Runs of random keys, clicks and lenses on an editing session, and what the lens drafts and
//! settings dialogs make of random keys and entries.

use std::fmt::Write;
use std::io;

use tabslinger_core::{
    ArpeggioDraft, Attack, Author, BarDraft, BarreDraft, BeatRef, ChooserDraft, ChooserKind,
    Command, CurveLensDraft, CurveTab, Document, EditorKey, EditorSession, GraceDraft,
    HarmonicDraft, KeyEffect, LensDraft, LensKey, LensKind, LensTargets, MeterDraft, RakeDraft,
    SlideDraft, Song, SongDraft, TextDraft, TextKind, TimeAxis, Toggle, Touched, TuningDraft,
    TupletDraft, beat_place, diff_touched, draft_song, long_sample_song, new_document_song,
    note_place, sample_song, shown_beat_place, technique_song, technique_status,
};

use crate::commands::{command, outcome_text, parsed, two_voice_commands};
use crate::random::Random;
use crate::song_text::{bar_lines, hash, json as text, song_lines};
use crate::writer::Golden;

const RUNS: u64 = 300;
const STEPS: usize = 26;
const LENS_ROUNDS: u64 = 60;

const TOGGLES: [Toggle; 18] = [
    Toggle::HammerPull,
    Toggle::Vibrato,
    Toggle::Trill,
    Toggle::Attack(Attack::Tap),
    Toggle::Attack(Attack::Slap),
    Toggle::Attack(Attack::Pop),
    Toggle::PalmMute,
    Toggle::LetRing,
    Toggle::Dead,
    Toggle::Ghost,
    Toggle::Accent,
    Toggle::Staccato,
    Toggle::TremoloPicking,
    Toggle::Strum,
    Toggle::Hairpin,
    Toggle::Fermata,
    Toggle::PickStroke,
    Toggle::AlternatePicking,
];

pub const LENSES: [LensKind; 20] = [
    LensKind::Slide,
    LensKind::Bend,
    LensKind::Whammy,
    LensKind::Grace,
    LensKind::Harmonic,
    LensKind::Rasgueado,
    LensKind::Rake,
    LensKind::Arpeggio,
    LensKind::Scrape,
    LensKind::Swell,
    LensKind::Wah,
    LensKind::LeftFinger,
    LensKind::RightFinger,
    LensKind::Dynamic,
    LensKind::Sound,
    LensKind::Tuplet,
    LensKind::Barre,
    LensKind::Octave,
    LensKind::ChordName,
    LensKind::Text,
];

/// The song that run `run` starts from.
fn song_of(run: u64) -> Song {
    match run % 5 {
        0 => sample_song(),
        1 => technique_song(),
        2 => new_document_song(),
        3 => long_sample_song(12),
        _ => two_voice_song(),
    }
}

/// Two tracks with notes in two voices.
fn two_voice_song() -> Song {
    let mut document = Document::new(new_document_song());
    let commands: Vec<Command> = two_voice_commands(&mut Random(5))
        .iter()
        .map(parsed)
        .collect();
    document
        .apply_all(Author::Agent, "batch", &commands)
        .expect("commands that run");
    document.song().clone()
}

fn key(random: &mut Random) -> EditorKey {
    let digit = |random: &mut Random| {
        let digits = [0, 1, 1, 2, 2, 3, 4, 5, 7, 9];
        EditorKey::Digit(digits[random.below(digits.len())])
    };
    match random.below(100) {
        0..=14 => digit(random),
        15..=22 => EditorKey::NoteLength(u8::try_from(random.below(9)).expect("a length") + 1),
        23..=44 => EditorKey::Toggle(TOGGLES[random.below(TOGGLES.len())]),
        45..=49 => EditorKey::Lens(LENSES[random.below(LENSES.len())]),
        50..=52 => EditorKey::StringChord([1, 2, 3, 5, 6][random.below(5)]),
        53..=54 => EditorKey::Voice(u8::try_from(random.below(6)).expect("a voice")),
        _ => {
            let keys = [
                EditorKey::Left,
                EditorKey::Left,
                EditorKey::Right,
                EditorKey::Right,
                EditorKey::Right,
                EditorKey::Up,
                EditorKey::Down,
                EditorKey::Halve,
                EditorKey::Double,
                EditorKey::Dot,
                EditorKey::Dot,
                EditorKey::Tie,
                EditorKey::Tie,
                EditorKey::Rest,
                EditorKey::Delete,
                EditorKey::Pad,
                EditorKey::Pad,
                EditorKey::Undo,
                EditorKey::Undo,
                EditorKey::Redo,
                EditorKey::Redo,
                EditorKey::ExtendLeft,
                EditorKey::ExtendLeft,
                EditorKey::ExtendRight,
                EditorKey::ExtendRight,
                EditorKey::ExtendRight,
                EditorKey::ExtendString,
                EditorKey::SelectAll,
                EditorKey::ClearSelection,
                EditorKey::InsertBarBefore,
                EditorKey::InsertBarAfter,
                EditorKey::DeleteBar,
                EditorKey::ClearBar,
                EditorKey::InsertTime,
                EditorKey::DeleteTime,
                EditorKey::PreviousTrack,
                EditorKey::NextTrack,
            ];
            keys[random.below(keys.len())]
        }
    }
}

/// A beat of the cursor's voice and one of its strings, or a place with neither.
fn place(random: &mut Random, session: &EditorSession) -> (usize, usize, Option<u8>) {
    let song = session.document().song();
    let bars = &song.tracks[session.cursor().track].bars;
    let voice = session.cursor().voice;
    let mut bar = random.below(bars.len());
    for _ in 0..6 {
        let empty = bars[bar]
            .voices
            .get(voice)
            .is_none_or(|voice| voice.beats.is_empty());
        if empty && random.chance(85) {
            bar = random.below(bars.len());
        }
    }
    if random.chance(3) {
        return (bars.len() + random.below(3), random.below(9), None);
    }
    let beats = bars[bar].voices.get(voice).map_or(&[][..], |v| &v.beats);
    let beat = random.below(beats.len() + 1);
    let notes: Vec<u8> = beats
        .get(beat)
        .map(|beat| beat.content.notes().map(|note| note.string).collect())
        .unwrap_or_default();
    let string = if !notes.is_empty() && random.chance(80) {
        Some(notes[random.below(notes.len())])
    } else if random.chance(70) {
        Some(u8::try_from(random.below(6)).expect("a string") + 1)
    } else {
        None
    };
    (bar, beat, string)
}

fn string_text(string: Option<u8>) -> String {
    string.map_or_else(|| "-".into(), |string| string.to_string())
}

fn effect_text(effect: &KeyEffect, song: &Song) -> String {
    match effect {
        KeyEffect::Edited(outcome) => outcome_text(outcome, song),
        KeyEffect::Cursor => "cursor".into(),
        KeyEffect::Nothing => "-".into(),
        KeyEffect::OpenLens { lens, at } => {
            let beat = at.beat;
            format!(
                "{lens:?} {} {} {} {} {}",
                beat.track, beat.bar, beat.voice, beat.pos, at.string
            )
        }
    }
}

fn beat_ref(at: BeatRef) -> String {
    format!("{} {}", at.bar, at.pos)
}

/// The cursor, selection and note value, and the hash of every technique's status and of where
/// play starts.
fn state_text(session: &EditorSession) -> String {
    let cursor = session.cursor();
    let selection = session.selection().map_or_else(
        || "-".into(),
        |selection| {
            format!(
                "{}-{}",
                beat_ref(selection.anchor),
                beat_ref(selection.focus)
            )
        },
    );
    let value = session.note_value();
    let targets = LensTargets::of(session);
    let toggles = TOGGLES.map(EditorKey::Toggle);
    let lenses = LENSES.map(EditorKey::Lens);
    let status = |key: &EditorKey| {
        let status = technique_status(*key, &targets);
        format!("{} {}", status.lit, status.blocked.unwrap_or("-"))
    };
    let mut lines: Vec<String> = toggles.iter().chain(&lenses).map(status).collect();
    let play = session.play_start();
    lines.push(format!(
        "{} {}",
        beat_ref(play.from),
        play.to.map_or_else(|| "-".into(), beat_ref)
    ));
    lines.push(session.selected_beats().count().to_string());
    lines.push(text(
        &session
            .notes_at(cursor)
            .iter()
            .map(|note| note.string)
            .collect::<Vec<_>>(),
    ));
    let address = session.cursor_address();
    lines.push(address.beat.to_string());
    format!(
        "{} {} {} {} {}|{selection}|{} {} {}|{}",
        cursor.track,
        cursor.bar,
        cursor.voice,
        cursor.pos,
        cursor.string,
        value.length,
        value.dots,
        value.tuplet,
        hash(&lines)
    )
}

/// Runs `commands` as one step of `author`.
fn apply(session: &mut EditorSession, author: Author, commands: &[Command]) -> String {
    let outcome = session.edit_document(|document| document.apply_all(author, "edit", commands));
    match outcome {
        Ok(outcome) => outcome_text(&outcome, session.document().song()),
        Err(error) => format!("!{error}"),
    }
}

/// One step: "<what>\t<result>\t<state>".
fn step(random: &mut Random, session: &mut EditorSession) -> String {
    let (what, result) = match random.below(100) {
        0..=61 => {
            let key = key(random);
            let result = match session.press(key) {
                Ok(effect) => effect_text(&effect, session.document().song()),
                Err(error) => format!("!{error}"),
            };
            (format!("key {key:?}"), result)
        }
        62..=73 => {
            let (bar, beat, string) = place(random, session);
            session.set_cursor(session.cursor_at(bar, beat, string));
            let what = format!("click {bar} {beat} {}", string_text(string));
            (what, String::new())
        }
        74..=76 => {
            let (bar, beat, string) = place(random, session);
            let voice = random.below(3);
            session.set_cursor(session.cursor_in(voice, bar, beat, string));
            let what = format!("voice {voice} {bar} {beat} {}", string_text(string));
            (what, String::new())
        }
        77..=81 => {
            let ((bar, beat, _), (last, end, _)) = (place(random, session), place(random, session));
            // Mostly a drag over a few bars.
            let last = if random.chance(80) {
                last.clamp(bar.saturating_sub(1), bar + 1)
            } else {
                last
            };
            session.select_range(
                session.cursor_at(bar, beat, None),
                session.cursor_at(last, end, None),
            );
            (format!("drag {bar} {beat} {last} {end}"), String::new())
        }
        82..=84 => {
            let (bar, beat, _) = place(random, session);
            session.extend_to(session.cursor_at(bar, beat, None));
            (format!("extend {bar} {beat}"), String::new())
        }
        85..=90 => {
            let call = command(random, session.document().song());
            let result = apply(session, Author::Agent, &[parsed(&call)]);
            (format!("agent {call}"), result)
        }
        91..=92 => {
            let on = random.chance(80);
            session.set_string_keys(on);
            (format!("strings {on}"), String::new())
        }
        93 => {
            session.end_digit_run();
            ("end_run".into(), String::new())
        }
        _ => {
            let kind = LENSES[random.below(LENSES.len())];
            let targets = LensTargets::of(session);
            let count = random.below(5);
            let keys = lens_keys(random, kind, count);
            let result = match open_draft(kind, targets) {
                None => "closed".into(),
                Some(mut lens) => {
                    for key in &keys {
                        lens.press(*key);
                    }
                    apply(session, Author::User, &lens.commands())
                }
            };
            (format!("lens {kind:?} {}", keys_text(&keys)), result)
        }
    };
    format!("{what}\t{result}\t{}", state_text(session))
}

/// The steps of run `run`, then "end" with the hash of the song after undoing all.
fn run_lines(run: u64) -> Vec<String> {
    let mut random = Random(1000 + run);
    let mut session = EditorSession::new(Document::new(song_of(run)));
    let mut lines = Vec::new();
    if run.is_multiple_of(3) {
        session.set_string_keys(true);
        lines.push(format!("strings true\t\t{}", state_text(&session)));
    }
    for _ in 0..STEPS {
        lines.push(step(&mut random, &mut session));
    }
    while session.press(EditorKey::Undo).is_ok() {}
    lines.push(format!(
        "end\t{}\t{}",
        hash(&song_lines(session.document().song())),
        state_text(&session)
    ));
    lines
}

/// The draft that the lens of `kind` starts with.
pub fn open_draft(kind: LensKind, targets: LensTargets) -> Option<Box<dyn LensDraft>> {
    fn boxed<L: LensDraft + 'static>(draft: Option<L>) -> Option<Box<dyn LensDraft>> {
        draft.map(|draft| Box::new(draft) as Box<dyn LensDraft>)
    }
    let chooser = |targets, kind| boxed(ChooserDraft::open(targets, kind));
    match kind {
        LensKind::Slide => boxed(SlideDraft::open(targets)),
        LensKind::Bend => boxed(CurveLensDraft::open(targets, CurveTab::Bend)),
        LensKind::Whammy => boxed(CurveLensDraft::open(targets, CurveTab::Whammy)),
        LensKind::Grace => boxed(GraceDraft::open(targets)),
        LensKind::Harmonic => boxed(HarmonicDraft::open(targets)),
        LensKind::Rake => boxed(RakeDraft::open(targets)),
        LensKind::Arpeggio => boxed(ArpeggioDraft::open(targets)),
        LensKind::Rasgueado => chooser(targets, ChooserKind::Rasgueado),
        LensKind::Scrape => chooser(targets, ChooserKind::Scrape),
        LensKind::Swell => chooser(targets, ChooserKind::Swell),
        LensKind::Wah => chooser(targets, ChooserKind::Wah),
        LensKind::LeftFinger => chooser(targets, ChooserKind::LeftFinger),
        LensKind::RightFinger => chooser(targets, ChooserKind::RightFinger),
        LensKind::Dynamic => chooser(targets, ChooserKind::Dynamic),
        LensKind::Sound => chooser(targets, ChooserKind::Sound),
        LensKind::Octave => chooser(targets, ChooserKind::Octave),
        LensKind::Barre => boxed(BarreDraft::open(targets)),
        LensKind::Tuplet => boxed(TupletDraft::open(targets)),
        LensKind::ChordName => boxed(TextDraft::open(targets, TextKind::ChordName)),
        LensKind::Text => boxed(TextDraft::open(targets, TextKind::Text)),
    }
}

/// The characters that mean something to the lens, and some that do not.
fn lens_chars(kind: LensKind) -> &'static str {
    match kind {
        LensKind::Slide => "s1234567",
        LensKind::Bend | LensKind::Whammy => "bw123456",
        LensKind::Grace => "0123579xhsb[]o",
        LensKind::Harmonic => "12345678",
        LensKind::Rasgueado => "123456789abcdefghi",
        LensKind::Rake => "du0123456",
        LensKind::Arpeggio => "du123",
        LensKind::Scrape => "dun",
        LensKind::Swell => "12345",
        LensKind::Wah => "ocxn",
        LensKind::LeftFinger => "t12345",
        LensKind::RightFinger => "pimace",
        LensKind::Dynamic => "123456789",
        LensKind::Sound => "123",
        LensKind::Tuplet => "0123456789::",
        LensKind::Barre => "hf0123456789",
        LensKind::Octave => "12345",
        LensKind::ChordName | LensKind::Text => "a1",
    }
}

pub fn lens_keys(random: &mut Random, kind: LensKind, count: usize) -> Vec<LensKey> {
    let keys = [
        LensKey::Left,
        LensKey::Right,
        LensKey::Up,
        LensKey::Down,
        LensKey::ShiftLeft,
        LensKey::ShiftRight,
        LensKey::Tab,
        LensKey::BackTab,
        LensKey::Delete,
    ];
    let chars: Vec<char> = lens_chars(kind).chars().collect();
    (0..count)
        .map(|_| {
            if random.chance(50) {
                LensKey::Char(chars[random.below(chars.len())])
            } else {
                keys[random.below(keys.len())]
            }
        })
        .collect()
}

/// One character for each key.
pub fn keys_text(keys: &[LensKey]) -> String {
    let char = |key: &LensKey| match key {
        LensKey::Left => '<',
        LensKey::Right => '>',
        LensKey::Up => '^',
        LensKey::Down => '_',
        LensKey::ShiftLeft => '(',
        LensKey::ShiftRight => ')',
        LensKey::Tab => 'T',
        LensKey::BackTab => 'B',
        LensKey::Delete => 'D',
        LensKey::Char(typed) => *typed,
    };
    keys.iter().map(char).collect()
}

/// All a draft says of itself.
fn draft_lines(draft: &dyn LensDraft) -> Vec<String> {
    vec![
        draft.label().into(),
        draft.edited().to_string(),
        draft.untouched_new().to_string(),
        text(&draft.commands()),
        text(&draft.commands_on_leaving()),
        text(&draft.removal()),
    ]
}

/// The bars that `commands` change, as the score shows them over the song.
fn shown_bars(song: &Song, commands: &[Command]) -> Vec<String> {
    let shown = draft_song(song, commands);
    let Touched::Bars(refs) = diff_touched(song, &shown) else {
        panic!("a lens changes only bars");
    };
    let mut lines = Vec::new();
    for at in refs {
        lines.push(format!("{} {}", at.track, at.bar));
        bar_lines(&shown.tracks[at.track].bars[at.bar], &mut lines);
    }
    lines
}

/// What the lenses say about where they stand.
fn place_lines(targets: &LensTargets, song: &Song) -> Vec<String> {
    let mut lines = vec![
        note_place(targets),
        beat_place(targets, song),
        shown_beat_place(targets, song),
    ];
    let axis = TimeAxis::of(targets, song);
    lines.extend(axis.marks().into_iter().map(|(time, label)| {
        let hundredths = (time * 100.0).round();
        format!("{hundredths} {label}")
    }));
    lines.extend((0..=12).map(|time| axis.beat_text(f64::from(time))));
    for (tab, points) in [
        (
            CurveTab::Bend,
            tabslinger_core::BendCurve::pre_bend_release()
                .points()
                .to_vec(),
        ),
        (
            CurveTab::Bend,
            tabslinger_core::BendCurve::half().points().to_vec(),
        ),
        (
            CurveTab::Whammy,
            tabslinger_core::WhammyCurve::dive().points().to_vec(),
        ),
    ] {
        lines.push(tabslinger_core::curve_path(tab, &points, targets, song));
    }
    lines
}

/// Every lens on one cursor or selection: "<song>\t<bar> <beat> <string>[ <bar> <beat>]\t<hash>",
/// then one line for each lens: "<lens>\t<keys>\t<hash of the drafts>\t<commands>".
fn lens_round(round: u64) -> String {
    let mut random = Random(5000 + round);
    let mut session = EditorSession::new(Document::new(song_of(round)));
    let (bar, beat, string) = place(&mut random, &session);
    session.set_cursor(session.cursor_at(bar, beat, string));
    let mut at = format!("{bar} {beat} {}", string_text(string));
    if random.chance(40) {
        let (_, end, _) = place(&mut random, &session);
        let last = bar + random.below(2);
        session.extend_to(session.cursor_at(last, end, None));
        write!(at, " {last} {end}").expect("a string");
    }
    let song = session.document().song();
    let targets = LensTargets::of(&session);
    let mut out = format!(
        "{}\t{at}\t{}",
        round % 5,
        hash(&place_lines(&targets, song))
    );
    for kind in LENSES {
        let keys = lens_keys(&mut random, kind, 6);
        write!(out, "\n{kind:?}\t{}\t", keys_text(&keys)).expect("a string");
        let Some(mut draft) = open_draft(kind, targets.clone()) else {
            out.push_str("closed\t");
            continue;
        };
        let mut lines = draft_lines(&*draft);
        for key in keys {
            lines.push(draft.press(key).to_string());
            lines.extend(draft_lines(&*draft));
            lines.extend(shown_bars(song, &draft.commands()));
        }
        let commands = text(&draft.commands());
        write!(out, "{}\t{commands}", hash(&lines)).expect("a string");
    }
    out
}

const ENTRIES: [&str; 22] = [
    "",
    " ",
    "0",
    "2",
    " 3 ",
    "+4",
    "-1",
    "4.0",
    "007",
    "12",
    "13",
    "16",
    "19",
    "64",
    "96",
    "100",
    "101",
    "400",
    "401",
    "65536",
    "99999999999999999999",
    "x",
];

fn entry(random: &mut Random) -> String {
    random.pick(&ENTRIES).to_string()
}

/// Typed settings: "<fields split by |>\t<commands or !refusal>".
fn settings_line(random: &mut Random) -> String {
    let mut song = song_of(random.next());
    song.bars[1].repeat_end = tabslinger_core::PlayCount::new(4);
    for bar in &mut song.bars[1..3] {
        bar.ending = tabslinger_core::Endings::new([1, 3]).expect("endings");
    }
    // Mostly one field changes, so that the others do not hide what is wrong with it.
    let changed = random.below(12);
    if changed < 5 {
        let before = SongDraft::of(&sample_song(), 0);
        let mut draft = before.clone();
        let names = [
            "e2", " A2 ", "d3", "G#3", "Bb3", "E4", "", "h1", "C9", "G9", "c", "é2", "E♭2",
        ];
        let value = if changed < 3 {
            entry(random)
        } else {
            let picked: Vec<&str> = (0..6).map(|_| random.pick(&names)).collect();
            picked.join(",")
        };
        match changed {
            0 => draft.opening.tempo = value.clone(),
            1 => draft.capo = value.clone(),
            2 => draft.volume = value.clone(),
            _ => {
                let names: Vec<String> = value.split(',').map(String::from).collect();
                draft.tuning = TuningDraft::Typed(names.try_into().expect("six names"));
            }
        }
        let result = match draft.commands(&before) {
            Ok(commands) => text(&commands),
            Err(error) => format!("!{error}"),
        };
        return format!("song {changed}|{value}\t{result}");
    }
    let mut bars = sample_song();
    bars.bars[1].repeat_end = song.bars[1].repeat_end;
    bars.bars[1].ending = song.bars[1].ending;
    bars.bars[2].ending = song.bars[2].ending;
    let before = BarDraft::of(&bars, 1);
    let mut draft = before.clone();
    let value = match changed {
        5 | 6 => {
            let value = format!("{}/{}", entry(random), entry(random));
            let (top, bottom) = value.split_once('/').expect("a slash");
            draft.values.meter = MeterDraft::Typed {
                numerator: top.into(),
                denominator: bottom.into(),
            };
            value
        }
        7 => {
            draft.repeats.times = entry(random);
            draft.repeats.times.clone()
        }
        8 | 9 => {
            let endings = [
                "1", "1,2", " 8  1", "1, 3", "3 1", "", ",", "9", "1;2", "+2", "0", "1\t2", "300",
            ];
            draft.repeats.ending = random.pick(&endings).to_string();
            draft.repeats.ending.clone()
        }
        10 => {
            draft.repeats.ending_last_bar = entry(random);
            draft.repeats.ending_last_bar.clone()
        }
        _ => {
            let names = ["", "  ", "Verse ", "\u{a0}Solo\u{2003}"];
            draft.section = random.pick(&names).to_string();
            draft.section.clone()
        }
    };
    let result = match draft.commands(&before, 2) {
        Ok(commands) => text(&commands),
        Err(error) => format!("!{error}"),
    };
    format!("bar {changed}|{}\t{result}", value.replace('\t', "\\t"))
}

pub fn write() -> io::Result<()> {
    let runs: Vec<String> = (0..RUNS).map(|run| run_lines(run).join("\n")).collect();
    let rounds: Vec<String> = (0..LENS_ROUNDS).map(lens_round).collect();
    let mut random = Random(9);
    let mut settings: Vec<String> = (0..400).map(|_| settings_line(&mut random)).collect();
    settings.sort();
    settings.dedup();
    let two_voices: Vec<String> = two_voice_commands(&mut Random(5))
        .iter()
        .map(ToString::to_string)
        .collect();
    let mut golden = Golden::new("core", "Runs of keys on editing sessions.");
    golden.strings("GOLDEN_TWO_VOICES", &two_voices);
    golden.strings("GOLDEN_KEY_RUNS", &runs);
    golden.save("core/golden/editor_golden_tests.blood")?;
    let mut golden = Golden::new("core", "Lens drafts under random keys, and typed settings.");
    golden.strings("GOLDEN_LENS_ROUNDS", &rounds);
    golden.strings("GOLDEN_SETTINGS", &settings);
    golden.save("core/golden/lens_golden_tests.blood")
}
