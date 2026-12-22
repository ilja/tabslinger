//! The engine against the times of its song: where it says it is, what it sounds there, and
//! what an edit does to a song that plays.

mod player_songs;

use player_songs::*;
use tabslinger_core::{
    Bar, Beat, BeatContent, BeatMarks, Duration, Fraction, Fret, Note, NoteMarks, OpenDocument,
    PlayCount, Song, TrackSound, Voice, new_document_song, sample_song,
};
use tabslinger_sound::{
    AmpSound, Command, Engine, Pick, PlayState, Playback, PreviewGuitars, SongPos, Speed, Timeline,
    link, relocate,
};

const SECOND: usize = RATE as usize;
const HALF_SECOND: usize = SECOND / 2;

pub fn beat(length: u8, frets: &[(u8, u8)]) -> Beat {
    let notes: Vec<Note> = frets
        .iter()
        .map(|&(string, fret)| Note {
            string,
            fret: Fret::Number(fret),
            tied: false,
            marks: NoteMarks::NONE,
        })
        .collect();
    let content = match notes.split_first() {
        Some((&first, others)) => BeatContent::Notes {
            first,
            others: others.to_vec(),
        },
        None => BeatContent::Rest,
    };
    Beat {
        duration: Duration::plain(length.into()),
        content,
        marks: BeatMarks::default(),
    }
}

pub fn bar_of(beats: Vec<Beat>) -> Bar {
    Bar {
        voices: vec![Voice { beats }],
    }
}

/// `bars` bars of quarter notes, one track, 120 BPM: two seconds a bar.
pub fn quarters(bars: usize) -> Song {
    let mut song = new_document_song();
    song.bars.resize(bars, song.bars[0].clone());
    let beats = (0..4).map(|n| beat(4, &[(1 + n, 5)])).collect();
    song.tracks[0].bars = vec![bar_of(beats); bars];
    song
}

pub fn playback(open: &OpenDocument) -> Box<Playback> {
    Playback::new(source(open, open.document().song()), RATE)
}

/// Renders `frames` samples in blocks of `block`.
pub fn render(engine: &mut Engine, frames: usize, block: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; frames];
    for chunk in out.chunks_mut(block) {
        engine.render(chunk);
    }
    out
}

fn seconds(frames: u64) -> f64 {
    frames as f64 / f64::from(RATE)
}

/// The largest jump between neighbouring samples.
fn largest_step(out: &[[f32; 2]]) -> f32 {
    out.windows(2)
        .map(|pair| {
            (pair[1][0] - pair[0][0])
                .abs()
                .max((pair[1][1] - pair[0][1]).abs())
        })
        .fold(0.0, f32::max)
}

fn loudest(out: &[[f32; 2]]) -> f32 {
    out.iter().flatten().fold(0.0, |max, x| x.abs().max(max))
}

/// Where sound starts after at least half a second of near silence, in seconds.
fn onsets(out: &[[f32; 2]]) -> Vec<f64> {
    let mut onsets = Vec::new();
    let mut quiet = SECOND;
    for (frame, sample) in out.iter().enumerate() {
        if sample[0].abs() > 0.02 {
            if quiet > HALF_SECOND {
                onsets.push(seconds(frame as u64));
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    onsets
}

/// A short note on the first beat of bar 2, which is played twice; bar 1 is at 120 and the
/// rest at 60 BPM.
fn repeated_note() -> Song {
    let mut song = quarters(3);
    let silent = bar_of(vec![beat(1, &[])]);
    let note = bar_of(vec![
        beat(8, &[(1, 12)]),
        beat(8, &[]),
        beat(4, &[]),
        beat(2, &[]),
    ]);
    song.tracks[0].bars = vec![silent.clone(), note, silent];
    song.bars[1].tempo_bpm = 60;
    song.bars[2].tempo_bpm = 60;
    song.bars[1].repeat_start = true;
    song.bars[1].repeat_end = PlayCount::new(2);
    song
}

#[test]
fn the_position_names_the_sounding_bar_through_a_repeat_and_a_tempo_change() {
    let open = OpenDocument::new(repeated_note());
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(playback(&open)));
    remote.send(play(0.0));

    let out = render(&mut engine, 11 * SECOND, 512);
    let timeline = remote.newest().expect("loaded").clone();

    // Two seconds at 120 BPM, then bars of four seconds: the note sounds at 2 s and at 6 s.
    let onsets = onsets(&out);
    assert_eq!(onsets.len(), 2, "{onsets:?}");
    for (onset, (expected, played)) in onsets.iter().zip([(2.0, 1), (6.0, 2)]) {
        assert!((onset - expected).abs() < 0.03, "{onset} is not {expected}");
        let place = timeline.map().at(expected + 0.001).expect("in the song");
        assert_eq!((place.bar, place.played), (1, played));
        assert!(place.pos < 0.01);
    }
}

#[test]
fn the_position_counts_the_samples_rendered_and_pause_holds_it() {
    let open = OpenDocument::new(sample_song());
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(playback(&open)));
    remote.send(play(2.5));
    render(&mut engine, HALF_SECOND, 333);
    let status = remote.status();
    assert!(remote.is_current(status));
    assert_eq!(status.state, PlayState::Playing);
    assert!((seconds(status.frame) - 3.0).abs() < 1e-4);

    remote.send(Command::Pause);
    let paused = render(&mut engine, HALF_SECOND, 333);
    assert_eq!(remote.status().state, PlayState::Paused);
    assert!((seconds(remote.status().frame) - 3.0).abs() < 1e-4);
    assert_eq!(loudest(&paused[SECOND / 10..]), 0.0);

    remote.send(Command::Resume);
    render(&mut engine, HALF_SECOND, 333);
    assert!((seconds(remote.status().frame) - 3.5).abs() < 1e-4);
}

#[test]
fn the_samples_do_not_depend_on_the_block_size() {
    let open = OpenDocument::new(sample_song());
    let outputs = [1, 97, 4096].map(|block| {
        let (mut remote, mut engine) = link(RATE);
        remote.send(Command::Metronome(true));
        remote.send(Command::Load(playback(&open)));
        remote.send(Command::Play {
            from: 0.0,
            count_in: true,
        });
        render(&mut engine, 4 * SECOND, block)
    });
    // The instrument's samples differ by a last bit between some block sizes.
    for other in &outputs[1..] {
        let close = |(a, b): (&[f32; 2], &[f32; 2])| {
            (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
        };
        assert!(outputs[0].iter().zip(other).all(close));
    }
}

#[test]
fn a_count_in_clicks_one_bar_before_the_song_moves() {
    let open = OpenDocument::new(quarters(2));
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(playback(&open)));
    remote.send(Command::Play {
        from: 2.0,
        count_in: true,
    });
    let clicks = render(&mut engine, SECOND, 512);
    assert_eq!(remote.status().state, PlayState::CountingIn);
    assert!((seconds(remote.status().frame) - 2.0).abs() < 1e-4);
    assert!(loudest(&clicks[..200]) > 0.1);
    assert!(loudest(&clicks[HALF_SECOND..HALF_SECOND + 200]) > 0.1);

    // Two seconds of count, then the song.
    render(&mut engine, 2 * SECOND, 512);
    assert_eq!(remote.status().state, PlayState::Playing);
    assert!((seconds(remote.status().frame) - 3.0).abs() < 1e-4);
}

fn bar_start(bar: usize) -> SongPos {
    SongPos {
        bar,
        pos: Fraction::ZERO,
    }
}

#[test]
fn a_loop_goes_round_the_range_and_play_stops_at_its_end_without_one() {
    let open = OpenDocument::new(quarters(4));
    let mut source = source(&open, open.document().song());
    source.range = Some((bar_start(1), Some(bar_start(2))));
    let ranged = Playback::new(source, RATE);

    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(ranged));
    remote.send(Command::Loop(true));
    remote.send(play(2.0));
    let out = render(&mut engine, 5 * SECOND, 512);
    assert_eq!(remote.status().state, PlayState::Playing);
    // Five seconds round a range of two.
    assert!((seconds(remote.status().frame) - 3.0).abs() < 0.02);
    assert!(loudest(&out[4 * SECOND..]) > 0.05);

    remote.send(Command::Loop(false));
    render(&mut engine, 2 * SECOND, 512);
    assert_eq!(remote.status().state, PlayState::Stopped);
}

#[test]
fn play_stops_by_itself_after_the_last_note_has_rung_out() {
    let open = OpenDocument::new(quarters(1));
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(playback(&open)));
    remote.send(play(0.0));
    render(&mut engine, 2 * SECOND, 512);
    assert_eq!(remote.status().state, PlayState::Playing, "rings out");
    render(&mut engine, 15 * SECOND, 512);
    assert_eq!(remote.status().state, PlayState::Stopped);
}

#[test]
fn an_edit_ahead_of_the_playhead_leaves_the_sound_as_it_was() {
    let open = OpenDocument::new(sample_song());
    let mut edited = sample_song();
    edited.tracks[0].bars[6] = bar_of(vec![beat(1, &[(1, 3)])]);
    let take = |swap: bool| {
        let (mut remote, mut engine) = link(RATE);
        remote.send(Command::Load(playback(&open)));
        remote.send(play(0.0));
        let mut out = render(&mut engine, 3 * SECOND, 512);
        if swap {
            let next = Playback::new(source(&open, &edited), RATE);
            remote.send(Command::Load(next));
        }
        out.extend(render(&mut engine, 13 * SECOND, 512));
        out
    };
    let (swapped, unedited) = (take(true), take(false));
    // Bar 7 starts after twelve seconds or so; until then nothing may differ.
    assert!(swapped[..6 * SECOND] == unedited[..6 * SECOND]);
    assert!(swapped != unedited, "the edit is never heard");
}

#[test]
fn swapping_the_sounding_song_makes_no_step_larger_than_playing_does() {
    let open = OpenDocument::new(sample_song());
    let mut silent = sample_song();
    silent.tracks[0].bars[1] = bar_of(vec![beat(1, &[])]);
    let mut distorted = sample_song();
    distorted.tracks[0].mix.sound = TrackSound::Distorted;
    let mut doubled = sample_song();
    doubled.tracks[0].mix.double_take = true;

    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Load(playback(&open)));
    remote.send(play(0.0));
    let bound = largest_step(&render(&mut engine, 8 * SECOND, 512)) * 1.2;

    for edited in [&silent, &distorted, &doubled] {
        let (mut remote, mut engine) = link(RATE);
        remote.send(Command::Load(playback(&open)));
        remote.send(play(0.0));
        // In the chord of bar 2.
        let mut out = render(&mut engine, 3 * SECOND, 512);
        let next = Playback::new(source(&open, edited), RATE);
        remote.send(Command::Load(next));
        out.extend(render(&mut engine, SECOND, 512));
        remote.send(Command::Load(playback(&open)));
        out.extend(render(&mut engine, SECOND, 512));
        assert_eq!(remote.status().state, PlayState::Playing);
        assert!((seconds(remote.status().frame) - 5.0).abs() < 1e-4);
        let step = largest_step(&out);
        assert!(step <= bound, "{step} over {bound}");
    }
}

#[test]
fn deleting_the_sounding_bar_moves_on_and_a_new_tempo_keeps_the_written_place() {
    let open = OpenDocument::new(quarters(4));
    let ids = |skip: usize| {
        (0..4)
            .filter(|&bar| bar != skip)
            .filter_map(|bar| open.document().bar_id(bar))
            .collect::<Vec<_>>()
    };
    let old = Timeline::new(&quarters(4), ids(4), Speed::default());

    let without_second = Timeline::new(&quarters(3), ids(1), Speed::default());
    assert_eq!(relocate(&old, &without_second, 3.0), Some(2.0));
    assert_eq!(relocate(&old, &without_second, 5.0), Some(3.0));
    let without_last = Timeline::new(&quarters(3), ids(3), Speed::default());
    assert_eq!(relocate(&old, &without_last, 7.0), None);

    let half = Speed::new(0.5).expect("in range");
    let slow = Timeline::new(&quarters(4), ids(4), half);
    assert_eq!(relocate(&old, &slow, 3.0), Some(6.0));
}

#[test]
fn a_typed_note_sounds_shortly_while_the_song_stands() {
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Preview {
        guitars: Some(Box::new(PreviewGuitars::new(RATE))),
        sound: AmpSound::Clean,
        string: 0,
        pick: Pick {
            pitch: 64.0,
            velocity: 0.75,
            mute: 0.0,
            style: Default::default(),
            dead: false,
            harmonic: None,
        },
    });
    let out = render(&mut engine, 4 * SECOND, 512);
    assert!(loudest(&out[..HALF_SECOND]) > 0.05);
    assert!(loudest(&out[3 * SECOND..]) < 1e-3);
    assert_eq!(remote.status().state, PlayState::Stopped);
}

#[test]
fn a_volume_set_before_anything_sounds_holds_from_the_first_sample() {
    let open = OpenDocument::new(sample_song());
    let (mut remote, mut engine) = link(RATE);
    remote.send(Command::Volume(0));
    remote.send(Command::Metronome(true));
    remote.send(Command::Load(playback(&open)));
    remote.send(play(0.0));
    assert_eq!(loudest(&render(&mut engine, HALF_SECOND, 512)), 0.0);
}

#[test]
fn a_loop_strikes_its_downbeat_once_and_on_time() {
    let mut song = quarters(1);
    song.tracks[0].mix.muted = true;
    let open = OpenDocument::new(song);
    for block in [64, 441, 512] {
        let (mut remote, mut engine) = link(RATE);
        remote.send(Command::Loop(true));
        remote.send(Command::Metronome(true));
        remote.send(Command::Load(playback(&open)));
        remote.send(play(0.0));
        let out = render(&mut engine, 3 * SECOND, block);
        // A click is over within a tenth of a second.
        let click = SECOND / 10;
        let (first, again) = (&out[..click], &out[2 * SECOND..2 * SECOND + click]);
        assert!(loudest(first) > 0.1);
        let apart = first
            .iter()
            .zip(again)
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0, f32::max);
        assert!(apart < 1e-6, "{apart} with blocks of {block}");
        assert_eq!(loudest(&out[2 * SECOND - click..2 * SECOND]), 0.0);
    }
}

#[test]
fn a_typed_note_in_another_sound_starts_in_its_own_amp() {
    let preview = |guitars, sound| Command::Preview {
        guitars,
        sound,
        string: 0,
        pick: Pick {
            pitch: 64.0,
            velocity: 0.75,
            mute: 0.0,
            style: Default::default(),
            dead: false,
            harmonic: None,
        },
    };
    let guitars = || Some(Box::new(PreviewGuitars::new(RATE)));
    let attack = RATE as usize / 40;

    let (mut remote, mut engine) = link(RATE);
    remote.send(preview(guitars(), AmpSound::Distorted));
    let fresh = render(&mut engine, attack, 512);

    let (mut remote, mut engine) = link(RATE);
    remote.send(preview(guitars(), AmpSound::Clean));
    render(&mut engine, 2 * SECOND, 512);
    remote.send(preview(None, AmpSound::Distorted));
    let after = render(&mut engine, attack, 512);

    // Each note is picked a little differently, so compare how loud the attacks are.
    let (wanted, got) = (loudest(&fresh), loudest(&after));
    assert!(
        got < wanted * 1.2 && got > wanted * 0.8,
        "{got}, not near {wanted}"
    );
}
