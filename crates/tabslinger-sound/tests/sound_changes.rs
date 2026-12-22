//! Sound marks in a song: where the schedule changes the amp, and how the engine plays them.

mod player_songs;

use TrackSound::{Clean, Distorted};
use player_songs::{RATE, play, source};
use tabslinger_core::{
    Bar, Beat, BeatContent, Duration, Endings, Fraction, Fret, GraceNote, Note, OpenDocument,
    PlayCount, Song, StringNumber, TrackSound, Voice, new_document_song,
};
use tabslinger_sound::{
    AmpSound, Command, Engine, Export, ExportSource, Playback, PlaybackSource, ScheduleOptions,
    SongPos, link, schedule,
};

const SECOND: usize = RATE as usize;

/// `bars` bars of two half notes at 120 BPM, each bar two seconds long.
fn halves(bars: usize) -> Song {
    let mut song = new_document_song();
    song.bars.resize(bars, song.bars[0].clone());
    let half = |string| Beat {
        duration: Duration::plain(2),
        content: BeatContent::Notes {
            first: Note::new(string, Fret::Number(5)),
            others: Vec::new(),
        },
        marks: Default::default(),
    };
    let bar = Bar {
        voices: vec![Voice {
            beats: vec![half(4), half(3)],
        }],
    };
    song.tracks[0].bars = vec![bar; bars];
    song
}

fn mark(song: &mut Song, bar: usize, beat: usize, sound: TrackSound) {
    song.tracks[0].bars[bar].voices[0].beats[beat].marks.sound = Some(sound);
}

fn changes(song: &Song, options: ScheduleOptions) -> Vec<(f64, AmpSound)> {
    let events = schedule(song, 0, &options);
    events.sounds.iter().map(|c| (c.at, c.sound)).collect()
}

#[test]
fn repeats_and_endings_play_each_bar_in_the_sound_written_there() {
    // Bar 1, then bar 2 (ending 1) and back, then bar 3 (ending 2).
    let mut song = halves(3);
    song.bars[0].repeat_start = true;
    song.bars[1].repeat_end = PlayCount::new(2);
    song.bars[1].ending = Endings::new([1]).unwrap();
    song.bars[2].ending = Endings::new([2]).unwrap();
    mark(&mut song, 1, 0, Distorted);
    mark(&mut song, 2, 1, Clean);
    use AmpSound::{Clean as C, Distorted as D};

    // Bar 1 clean at 0, bar 2 at 2 s, bar 1 again at 4 s: before every mark, so clean.
    // Bar 3 at 6 s follows bar 2 in the score, so it starts distorted.
    assert_eq!(
        changes(&song, ScheduleOptions::default()),
        [(2.0, D), (4.0, C), (6.0, D), (7.0, C)]
    );
    let from_the_third_bar = ScheduleOptions {
        from: SongPos {
            bar: 2,
            pos: Fraction::ZERO,
        },
        ..ScheduleOptions::default()
    };
    assert_eq!(changes(&song, from_the_third_bar), [(0.0, D), (1.0, C)]);
}

#[test]
fn a_song_without_marks_has_no_changes_and_grace_notes_take_their_beats_sound() {
    let mut song = halves(1);
    assert_eq!(changes(&song, ScheduleOptions::default()), []);

    mark(&mut song, 0, 1, Distorted);
    let graced = &mut song.tracks[0].bars[0].voices[0].beats[1];
    graced.marks.grace.push(GraceNote {
        string: StringNumber::new(3).unwrap(),
        fret: Fret::Number(3),
        length: Default::default(),
        transition: None,
    });
    let events = schedule(&song, 0, &ScheduleOptions::default());
    let [change] = events.sounds[..] else {
        panic!("{:?}", events.sounds);
    };
    assert!(change.at < 1.0, "{}", change.at);
    assert!(
        events
            .events
            .iter()
            .any(|e| (e.at - change.at).abs() < 1e-9)
    );
}

fn render(engine: &mut Engine, frames: usize, block: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; frames];
    out.chunks_mut(block).for_each(|chunk| engine.render(chunk));
    out
}

fn engine_playing(song: &Song, range: Option<(SongPos, Option<SongPos>)>) -> Engine {
    let open = OpenDocument::new(song.clone());
    let (mut remote, engine) = link(RATE);
    let playback = Playback::new(
        PlaybackSource {
            range,
            ..source(&open, song)
        },
        RATE,
    );
    remote.send(Command::Loop(range.is_some()));
    remote.send(Command::Load(playback));
    remote.send(play(0.0));
    // The remote owns the other end of the engine's channel and must outlive it.
    std::mem::forget(remote);
    engine
}

fn largest_step(out: &[[f32; 2]]) -> f32 {
    out.windows(2)
        .map(|pair| {
            (pair[1][0] - pair[0][0])
                .abs()
                .max((pair[1][1] - pair[0][1]).abs())
        })
        .fold(0.0, f32::max)
}

#[test]
fn a_loop_jumps_back_to_the_sound_written_at_its_start() {
    let mut song = halves(2);
    mark(&mut song, 0, 1, Distorted);
    let start = SongPos {
        bar: 0,
        pos: Fraction::ZERO,
    };
    let end = SongPos {
        bar: 1,
        pos: Fraction::ZERO,
    };
    let looped = render(
        &mut engine_playing(&song, Some((start, Some(end)))),
        4 * SECOND,
        480,
    );

    // The second round is clean again up to the change, as the first was.
    let clean = render(&mut engine_playing(&halves(2), None), 2 * SECOND, 480);
    let distorted = {
        let mut song = halves(2);
        song.tracks[0].mix.sound = Distorted;
        render(&mut engine_playing(&song, None), 4 * SECOND, 480)
    };
    let jump = 2 * SECOND;
    let allowed = largest_step(&clean).max(largest_step(&distorted)) * 1.2;
    let around = &looped[jump - 2000..jump + 2000];
    assert!(largest_step(around) <= allowed, "{}", largest_step(around));
    let second = &looped[jump..jump + SECOND / 2];
    let apart: f32 = second
        .iter()
        .zip(&clean)
        .skip(SECOND / 20)
        .map(|(a, b)| (a[0] - b[0]).abs())
        .fold(0.0, f32::max);
    assert!(apart < 0.03, "{apart}");
}

fn export(song: &Song) -> Vec<[f32; 2]> {
    let mut export = Export::new(ExportSource {
        song,
        tracks: None,
        from: SongPos::default(),
        to: None,
        seed: 7,
        sample_rate: RATE,
    });
    let mut out = Vec::new();
    let mut block = [[0.0; 2]; 512];
    loop {
        let len = export.render(&mut block);
        if len == 0 {
            return out;
        }
        out.extend_from_slice(&block[..len]);
    }
}

#[test]
fn a_song_played_with_the_switch_sounds_as_a_song_written_that_way() {
    let mut song = halves(2);
    mark(&mut song, 0, 1, Distorted);
    for (heard, written) in [(AmpSound::Clean, Clean), (AmpSound::Distorted, Distorted)] {
        let mut plain = halves(2);
        plain.tracks[0].mix.sound = written;
        let open = OpenDocument::new(song.clone());
        let (mut remote, mut engine) = link(RATE);
        remote.send(Command::Listen(Some(heard)));
        remote.send(Command::Load(Playback::new(source(&open, &song), RATE)));
        remote.send(play(0.0));
        let out = render(&mut engine, 3 * SECOND, 512);
        let expected = render(&mut engine_playing(&plain, None), 3 * SECOND, 512);
        assert!(out == expected, "{heard:?}");
    }
    assert!(export(&song) != export(&halves(2)));
}

#[test]
fn switching_while_the_song_plays_does_not_click() {
    let song = halves(2);
    let mut distorted = halves(2);
    distorted.tracks[0].mix.sound = Distorted;
    let steps = [&song, &distorted]
        .map(|song| largest_step(&render(&mut engine_playing(song, None), 2 * SECOND, 512)));
    let open = OpenDocument::new(song.clone());
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(Playback::new(source(&open, &song), RATE)));
    remote.send(play(0.0));
    let mut out = render(&mut engine, SECOND / 2, 512);
    for sound in [Some(AmpSound::Distorted), None, Some(AmpSound::Distorted)] {
        remote.send(Command::Listen(sound));
        out.extend(render(&mut engine, SECOND / 3, 512));
        // Twice in quick succession, so that one change turns back half way.
        remote.send(Command::Listen(None));
        out.extend(render(&mut engine, 1300, 512));
        remote.send(Command::Listen(sound));
        out.extend(render(&mut engine, 300, 512));
    }

    let clean = render(&mut engine_playing(&song, None), out.len(), 512);
    assert!(out != clean, "the switch is never heard");
    let allowed = steps[0].max(steps[1]) * 1.2;
    assert!(
        largest_step(&out) <= allowed,
        "{} > {allowed}",
        largest_step(&out)
    );
}

#[test]
fn a_play_that_starts_just_before_a_mark_starts_in_the_sound_written_there() {
    // A 128th note is 16 ms here.
    let mut song = halves(1);
    for beat in &mut song.tracks[0].bars[0].voices[0].beats {
        beat.duration = Duration::plain(128);
    }
    let mut marked = song.clone();
    mark(&mut marked, 0, 1, Distorted);

    let opening = |song: &Song| render(&mut engine_playing(song, None), SECOND / 80, 480);
    assert!(opening(&marked) == opening(&song));
}
