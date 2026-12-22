//! Properties of the schedule over songs that random editing commands build.

use proptest::prelude::*;
use tabslinger_core::{
    Author, Command, Document, Fraction, GraceLength, SetVoicesEnabled, Sign, Song, sample_song,
};
use tabslinger_sound::{
    Event, EventKind, MAX_PLAYED_BARS, ScheduleOptions, SongPos, Speed, TimeMap, play_order,
    schedule,
};

const TECHNIQUES: [&str; 34] = [
    r#""type":"legato""#,
    r#""type":"slide_out","slide":"shift""#,
    r#""type":"slide_out","slide":"legato""#,
    r#""type":"slide_out","slide":"down""#,
    r#""type":"slide_out","slide":"up""#,
    r#""type":"slide_in","from":"below""#,
    r#""type":"slide_in","from":"above""#,
    r#""type":"vibrato","width":"slight""#,
    r#""type":"vibrato","width":"wide""#,
    r#""type":"palm_mute""#,
    r#""type":"let_ring""#,
    r#""type":"ghost""#,
    r#""type":"staccato""#,
    r#""type":"accent","strength":"heavy""#,
    r#""type":"attack","attack":"tap""#,
    r#""type":"trill","fret":12,"speed":"1/64""#,
    r#""type":"harmonic","kind":"natural""#,
    r#""type":"harmonic","kind":"artificial""#,
    r#""type":"harmonic","kind":"tapped","fret":14"#,
    r#""type":"harmonic","kind":"feedback""#,
    r#""type":"grace","notes":[{"string":1,"fret":3,"transition":"slide"}]"#,
    r#""type":"grace","notes":[{"string":2,"fret":5,"transition":"bend"}]"#,
    r#""type":"grace","on_beat":true,"notes":[{"string":3,"fret":2,"transition":"legato","length":"1/16"},{"string":3,"fret":4,"length":"1/64"}]"#,
    r#""type":"grace","notes":[{"string":6,"fret":"x"}]"#,
    r#""type":"tremolo_picking","speed":"1/32""#,
    r#""type":"strum","direction":"up""#,
    r#""type":"rasgueado","pattern":"peami""#,
    r#""type":"rasgueado","pattern":"mii_anapaest""#,
    r#""type":"bend","points":[{"time":0,"quarter_tones":4},{"time":6,"quarter_tones":0},{"time":6,"quarter_tones":8},{"time":12,"quarter_tones":2}]"#,
    r#""type":"whammy","points":[{"time":0,"quarter_tones":-8},{"time":12,"quarter_tones":4}]"#,
    r#""type":"bend","points":[{"time":0,"quarter_tones":0},{"time":12,"quarter_tones":4}]"#,
    r#""type":"harmonic","kind":"pinch""#,
    r#""type":"harmonic","kind":"semi""#,
    r#""type":"attack","attack":"pop""#,
];

const MARKS: [&str; 8] = [
    r#"{"type":"dynamic","level":"ppp"}"#,
    r#"{"type":"dynamic","level":"fff"}"#,
    r#"{"type":"sound","sound":"distorted"}"#,
    r#"{"type":"sound","sound":"clean"}"#,
    r#"{"type":"hairpin","direction":"crescendo"}"#,
    r#"{"type":"hairpin","direction":"diminuendo"}"#,
    r#"{"type":"fermata"}"#,
    r#"{"type":"text","text":"rit."}"#,
];

#[derive(Clone, Debug)]
enum Move {
    Command(Command),
    /// A command about some note of the song as it is then: the JSON after its place.
    OnNote(prop::sample::Index, String),
}

fn technique_move(technique: &str) -> String {
    format!(r#""tool":"set_technique","technique":{{{technique}}}"#)
}

/// A technique, mark or tie for a note that exists.
fn aimed_strategy() -> impl Strategy<Value = Move> {
    let technique = prop::sample::select(TECHNIQUES.to_vec()).prop_map(technique_move);
    let mark = prop::sample::select(MARKS.to_vec())
        .prop_map(|mark| format!(r#""tool":"set_mark","mark":{mark}"#));
    let tie = Just(r#""tool":"set_tie","tied":true"#.to_string());
    let rest = prop_oneof![8 => technique, 2 => mark, 2 => tie];
    (any::<prop::sample::Index>(), rest).prop_map(|(note, rest)| Move::OnNote(note, rest))
}

/// Where the notes of the song are, as the JSON of a command names them.
fn note_places(song: &Song) -> Vec<String> {
    let mut places = Vec::new();
    for (track, data) in song.tracks.iter().enumerate() {
        for (bar, data) in data.bars.iter().enumerate() {
            for (voice, data) in data.voices.iter().enumerate() {
                for (beat, pos) in data.beats.iter().zip(data.starts()) {
                    places.extend(beat.content.notes().map(|note| {
                        let (track, bar, voice) = (track + 1, bar + 1, voice + 1);
                        let string = note.string;
                        format!(r#""track":{track},"bar":{bar},"voice":{voice},"pos":"{pos}","string":{string}"#)
                    }));
                }
            }
        }
    }
    places
}

/// The command `rest` at the note `place`.
fn command_on(place: &str, rest: &str) -> Command {
    // A mark belongs to the beat, so it names no string.
    let place = if rest.contains("set_mark") {
        place.rsplit_once(',').map_or(place, |(beat, _)| beat)
    } else {
        place
    };
    let json = format!("{{{place},{rest}}}");
    let mut command: Command =
        serde_json::from_str(&json).unwrap_or_else(|error| panic!("{json}: {error}"));
    // Nor does a technique of the whole beat.
    if let Command::SetTechnique(set) = &mut command
        && set.technique.kind().is_beat()
    {
        set.string = None;
    }
    command
}

/// The command `rest` for note number `note` of the song.
fn aim(song: &Song, note: prop::sample::Index, rest: &str) -> Option<Command> {
    let places = note_places(song);
    let place = places.get(note.index(places.len().max(1)))?;
    Some(command_on(place, rest))
}

/// A command in the JSON an agent sends. Many are refused by the song; those change nothing.
fn command_strategy() -> impl Strategy<Value = Command> {
    let place =
        (1u32..=2, 1u32..=9, 1u32..=2, 0u8..16).prop_map(|(track, bar, voice, sixteenth)| {
            format!(r#""track":{track},"bar":{bar},"voice":{voice},"pos":"{sixteenth}/16""#)
        });
    let fret = prop_oneof![8 => (0u8..=24).prop_map(|fret| fret.to_string()), 1 => Just(r#""x""#.to_string())];
    let length = prop::sample::select(vec!["1/1", "1/2", "1/4", "1/8", "1/16", "1/64"]);
    let tuplet = prop::option::weighted(0.2, prop::sample::select(vec!["3:2", "5:4", "3:2/3:2"]));
    let write = (
        place.clone(),
        length,
        tuplet,
        prop::collection::vec((1u8..=6, fret), 0..=6),
    )
        .prop_map(|(at, length, tuplet, notes)| {
            let notes: Vec<String> = notes
                .iter()
                .map(|(string, fret)| format!(r#"{{"string":{string},"fret":{fret}}}"#))
                .collect();
            let tuplet = tuplet.map_or(String::new(), |tuplet| format!(r#","tuplet":"{tuplet}""#));
            format!(
                r#"{{"tool":"write_beat",{at},"length":"{length}"{tuplet},"notes":[{}]}}"#,
                notes.join(",")
            )
        });
    let repeat =
        (1u32..=9, any::<bool>(), prop::option::of(2u8..=16)).prop_map(|(bar, start, count)| {
            let end = count.map_or("\"end\":null".to_string(), |count| {
                format!("\"count\":{count}")
            });
            format!(r#"{{"tool":"set_repeat","bar":{bar},"start":{start},{end}}}"#)
        });
    let ending = (1u32..=9, prop::collection::vec(1u8..=8, 0..3)).prop_map(|(bar, numbers)| {
        format!(r#"{{"tool":"set_ending","bar":{bar},"numbers":{numbers:?}}}"#)
    });
    let tempo = (1u32..=9, 20u16..=400)
        .prop_map(|(bar, bpm)| format!(r#"{{"tool":"set_tempo","bar":{bar},"bpm":{bpm}}}"#));
    let meter = (
        1u32..=9,
        prop::sample::select(vec!["1/16", "3/4", "7/8", "4/4"]),
    )
        .prop_map(|(bar, sig)| {
            format!(r#"{{"tool":"set_time_signature","bar":{bar},"sig":"{sig}"}}"#)
        });
    let bars = (1u32..=9, any::<bool>()).prop_map(|(bar, insert)| {
        let tool = if insert { "insert_bars" } else { "delete_bars" };
        format!(r#"{{"tool":"{tool}","bar":{bar},"count":1}}"#)
    });
    let other = prop::sample::select(vec![
        r#"{"tool":"add_track","name":"Two","tuning":"drop_d","capo":3}"#,
        r#"{"tool":"set_track","capo":12}"#,
    ])
    .prop_map(str::to_string);
    let swing = (
        1u32..=9,
        prop::sample::select(vec!["straight", "eighths", "sixteenths"]),
    )
        .prop_map(|(bar, swing)| {
            format!(r#"{{"tool":"set_swing","bar":{bar},"swing":"{swing}"}}"#)
        });
    let sign = (1u32..=9, prop::sample::select(Sign::ALL.to_vec())).prop_map(|(bar, sign)| {
        format!(
            r#"{{"tool":"set_sign","bar":{bar},"sign":"{}"}}"#,
            sign.name()
        )
    });
    // The knob, the pedal, the arpeggio and the scrape, on whatever is there.
    let gesture = (
        place.clone(),
        prop::sample::select(vec![
            r#""tool":"set_mark","mark":{"type":"swell","shape":"in"}"#,
            r#""tool":"set_mark","mark":{"type":"swell","shape":"out"}"#,
            r#""tool":"set_mark","mark":{"type":"wah","pedal":"open"}"#,
            r#""tool":"set_mark","mark":{"type":"wah","pedal":"off"}"#,
            r#""tool":"set_technique","technique":{"type":"arpeggio","direction":"up"}"#,
            r#""tool":"set_technique","string":6,"technique":{"type":"pick_scrape","direction":"up"}"#,
        ]),
    )
        .prop_map(|(at, rest)| format!("{{{at},{rest}}}"));
    prop_oneof![
        4 => gesture,
        5 => write,
        1 => swing,
        2 => sign,
        1 => repeat,
        1 => ending,
        1 => tempo,
        1 => meter,
        1 => bars,
        1 => other,
    ]
    .prop_map(|json| serde_json::from_str(&json).unwrap_or_else(|error| panic!("{json}: {error}")))
}

/// The sample song with voices on, as the random commands get it.
fn start_song() -> Document {
    let mut document = Document::new(sample_song());
    let voices = Command::SetVoicesEnabled(SetVoicesEnabled { enabled: true });
    document
        .apply(Author::User, "voices", &voices)
        .expect("voices turn on");
    document
}

fn built_song() -> impl Strategy<Value = Song> {
    let moves = prop_oneof![
        1 => command_strategy().prop_map(Move::Command),
        2 => aimed_strategy(),
    ];
    prop::collection::vec(moves, 0..100).prop_map(|moves| {
        let mut document = start_song();
        for next in moves {
            let command = match next {
                Move::Command(command) => Some(command),
                Move::OnNote(note, rest) => aim(document.song(), note, &rest),
            };
            if let Some(command) = command {
                let _ = document.apply(Author::User, "property", &command);
            }
        }
        document.song().clone()
    })
}

fn options_strategy() -> impl Strategy<Value = ScheduleOptions> {
    let place = || {
        (0usize..10, 0i64..16).prop_map(|(bar, sixteenth)| SongPos {
            bar,
            pos: Fraction::new(sixteenth, 16),
        })
    };
    (place(), prop::option::of(place()), 1u32..=40).prop_map(|(from, to, tenths)| ScheduleOptions {
        from,
        to,
        speed: Speed::new(f64::from(tenths) / 10.0).expect("a speed in range"),
    })
}

/// Each string goes pick, changes, then a release or the next pick.
fn check_strings(events: &[Event]) {
    let mut sounding = [false; 6];
    for event in events {
        let sounds = &mut sounding[event.string];
        match event.kind {
            EventKind::Scrape { over, velocity, .. } => {
                assert!(over >= 0.0 && (0.0..=1.0).contains(&velocity), "{event:?}");
                *sounds = true;
            }
            EventKind::Pick(pick) => {
                assert!((0.0..=1.0).contains(&pick.velocity), "{event:?}");
                assert!((0.0..=1.0).contains(&pick.mute), "{event:?}");
                assert!(pick.pitch.is_finite(), "{event:?}");
                *sounds = true;
            }
            EventKind::Damp => *sounds = false,
            EventKind::Release => {
                assert!(*sounds, "released twice or never picked: {event:?}");
                *sounds = false;
            }
            EventKind::Slide { over, .. } | EventKind::Bend { over, .. } => {
                assert!(*sounds, "{event:?}");
                assert!(over >= 0.0, "{event:?}");
            }
            EventKind::Hammer { .. } | EventKind::Mute { .. } => assert!(*sounds, "{event:?}"),
        }
    }
    assert_eq!(sounding, [false; 6], "a note is never let go");
}

/// The song with no swing under its fermatas: swing moves a held beat's edges, and with that
/// how long the fermata holds. Everywhere else it leaves a bar as long as written.
fn without_swung_fermatas(mut song: Song) -> Song {
    for (index, master) in song.bars.iter_mut().enumerate() {
        let held = song.tracks.iter().any(|track| {
            let mut beats = track.bars[index]
                .voices
                .iter()
                .flat_map(|voice| &voice.beats);
            beats.any(|beat| beat.marks.fermata)
        });
        if held {
            master.swing = Default::default();
        }
    }
    song
}

/// How long the grace notes before the very first beat take ahead of the song.
fn lead_in_seconds(song: &Song) -> f64 {
    let Some(first) = play_order(song).first().map(|played| played.bar) else {
        return 0.0;
    };
    let whole = 240.0 / f64::from(song.bars[first].tempo_bpm);
    let voices = song
        .tracks
        .iter()
        .flat_map(|track| &track.bars[first].voices);
    voices
        .filter_map(|voice| voice.beats.first())
        .filter(|beat| !beat.marks.grace_on_beat)
        .map(|beat| {
            let graces = beat.marks.grace.iter();
            graces
                .map(|grace| match grace.length {
                    GraceLength::Sixteenth => whole / 16.0,
                    GraceLength::ThirtySecond => whole / 32.0,
                    GraceLength::SixtyFourth => whole / 64.0,
                })
                .sum()
        })
        .fold(0.0, f64::max)
}

/// The seconds of the whole song, summed bar by bar from its beats and fermatas.
fn musical_seconds(song: &Song) -> f64 {
    let bars: f64 = play_order(song)
        .iter()
        .map(|played| {
            let master = &song.bars[played.bar];
            let mut length = master.meter.length();
            let mut held = Vec::new();
            let voices = song
                .tracks
                .iter()
                .flat_map(|track| &track.bars[played.bar].voices);
            for voice in voices {
                length = length.max(voice.length());
                for (beat, start) in voice.beats.iter().zip(voice.starts()) {
                    if beat.marks.fermata {
                        held.push((start, start + beat.duration.length()));
                    }
                }
            }
            held.sort_unstable();
            let mut under_fermata = 0.0;
            let mut reached = Fraction::ZERO;
            for (from, to) in held {
                if to > reached {
                    under_fermata += (to - from.max(reached)).as_f64();
                    reached = to;
                }
            }
            (length.as_f64() + 0.75 * under_fermata) * 240.0 / f64::from(master.tempo_bpm)
        })
        .sum();
    lead_in_seconds(song) + bars
}

/// The properties below only see a technique or mark that the song takes somewhere.
#[test]
fn every_listed_technique_and_mark_can_be_put_on_the_song() {
    let document = start_song();
    let places = note_places(document.song());
    let moves = TECHNIQUES
        .into_iter()
        .map(technique_move)
        .chain(MARKS.map(|mark| format!(r#""tool":"set_mark","mark":{mark}"#)));
    for rest in moves {
        let accepted = places.iter().any(|place| {
            let command = command_on(place, &rest);
            start_song()
                .apply(Author::User, "property", &command)
                .is_ok()
        });
        assert!(accepted, "refused everywhere: {rest}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn events_are_in_time_order_and_every_note_ends(
        song in built_song(),
        options in options_strategy(),
    ) {
        let map = TimeMap::new(&song, options.speed);
        for track in 0..song.tracks.len() {
            let events = schedule(&song, track, &options);
            prop_assert!(events.events.windows(2).all(|pair| pair[0].at <= pair[1].at));
            prop_assert!(events.events.iter().all(|event| event.at >= 0.0 && event.at <= events.end + 1e-9));
            prop_assert!(events.end <= map.total() + 1e-9, "{} {}", events.end, map.total());
            check_strings(&events.events);
        }
    }

    #[test]
    fn the_song_lasts_its_musical_length_plus_fermatas(song in built_song()) {
        let song = without_swung_fermatas(song);
        let total = TimeMap::new(&song, Speed::default()).total();
        prop_assert!((total - musical_seconds(&song)).abs() < 1e-6, "{total}");
    }

    #[test]
    fn a_position_and_its_time_lead_to_each_other(
        song in built_song(),
        pick in any::<prop::sample::Index>(),
        sixty_fourth in 0i64..64,
    ) {
        let map = TimeMap::new(&song, Speed::default());
        let played = pick.index(map.played().len());
        let meter = song.bars[map.played()[played].bar].meter.length();
        let pos = meter * Fraction::new(sixty_fourth, 64);
        let time = map.seconds(played, pos);
        let place = map.at(time).expect("inside the song");
        prop_assert_eq!(place.played, played);
        prop_assert!((place.pos - pos.as_f64()).abs() < 1e-6, "{:?} {}", place, pos);
    }

    #[test]
    fn any_repeat_marks_end(
        marks in prop::collection::vec(
            (any::<bool>(), prop::option::of(2u8..=16), prop::collection::vec(1u8..=8, 0..3)),
            1..40,
        ),
    ) {
        let mut song = sample_song();
        let master = song.bars[0].clone();
        song.bars = marks
            .iter()
            .map(|(start, end, numbers)| {
                let mut bar = master.clone();
                bar.repeat_start = *start;
                bar.repeat_end = end.and_then(tabslinger_core::PlayCount::new);
                bar.ending = tabslinger_core::Endings::new(numbers.iter().copied()).unwrap_or_default();
                bar
            })
            .collect();
        let order = play_order(&song);
        prop_assert!(order.len() < MAX_PLAYED_BARS);
        prop_assert!(order.iter().all(|played| played.bar < song.bars.len()));
    }
}
