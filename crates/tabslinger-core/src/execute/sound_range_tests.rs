//! A sound mark over a range of beats changes what that range sounds like, and nothing else.

use serde_json::{Value, json};

use super::execute;
use crate::TrackSound::{self, Clean, Distorted};
use crate::{Bar, Beat, Command, Duration, Fraction, Song, Voice, plain_sample_song};

/// Three bars of quarter rests in two voices, with the sound marks at (bar, voice, beat).
fn song(marks: &[(usize, usize, usize, TrackSound)]) -> Song {
    let mut song = plain_sample_song();
    song.voices_enabled = true;
    song.bars.truncate(3);
    let voice = || Voice {
        beats: vec![Beat::rest(Duration::plain(4)); 4],
    };
    song.tracks[0].bars = vec![
        Bar {
            voices: vec![voice(), voice()],
        };
        3
    ];
    for &(bar, voice, beat, sound) in marks {
        song.tracks[0].bars[bar].voices[voice].beats[beat]
            .marks
            .sound = Some(sound);
    }
    song
}

/// What every quarter of the song sounds like.
fn heard(song: &Song) -> Vec<TrackSound> {
    (0..3)
        .flat_map(|bar| (0..4).map(move |beat| (bar, Fraction::new(beat, 4))))
        .map(|(bar, pos)| song.tracks[0].sound_at(bar, pos))
        .collect()
}

fn marks(song: &Song) -> Vec<(usize, usize, usize, TrackSound)> {
    let mut marks = Vec::new();
    for (bar, data) in song.tracks[0].bars.iter().enumerate() {
        for (voice, data) in data.voices.iter().enumerate() {
            for (beat, data) in data.beats.iter().enumerate() {
                marks.extend(data.marks.sound.map(|sound| (bar, voice, beat, sound)));
            }
        }
    }
    marks
}

/// From quarter `from` through quarter `to`, counted from the start of the song.
fn over(mut song: Song, from: i64, to: i64, sound: Option<TrackSound>) -> Song {
    let place = |quarter: i64| (quarter / 4 + 1, Fraction::new(quarter % 4, 4));
    let ((bar, pos), (to_bar, to_pos)) = (place(from), place(to));
    let mut command: Value = match sound {
        Some(sound) => json!({"tool": "set_mark", "mark": {"type": "sound", "sound": sound}}),
        None => json!({"tool": "clear_mark", "type": "sound"}),
    };
    command["bar"] = json!(bar);
    command["pos"] = json!(pos);
    command["to"] = json!({"bar": to_bar, "pos": to_pos});
    let command: Command = serde_json::from_value(command).expect("a command");
    execute(&mut song, &command).expect("command succeeds");
    song
}

/// `before` with quarters `from..=to` sounding as `inside` says.
fn replaced(before: &Song, from: usize, to: usize, inside: TrackSound) -> Vec<TrackSound> {
    let mut expected = heard(before);
    expected[from..=to].fill(inside);
    expected
}

#[test]
fn a_range_ends_with_a_mark_back_to_what_held_there_across_a_bar_line() {
    let before = song(&[]);
    let after = over(before.clone(), 2, 5, Some(Distorted));

    assert_eq!(heard(&after), replaced(&before, 2, 5, Distorted));
    assert_eq!(marks(&after), [(0, 0, 2, Distorted), (1, 0, 2, Clean)]);
}

#[test]
fn marks_of_every_voice_inside_go_and_the_music_after_keeps_its_sound() {
    // Distorted from quarter 1, clean again from quarter 3 in the other voice.
    let before = song(&[(0, 0, 1, Distorted), (0, 1, 3, Clean)]);
    let after = over(before.clone(), 0, 5, Some(Distorted));

    assert_eq!(heard(&after), replaced(&before, 0, 5, Distorted));
    assert_eq!(marks(&after), [(0, 0, 0, Distorted), (1, 0, 2, Clean)]);
}

#[test]
fn no_mark_is_added_where_nothing_would_change_or_no_beat_follows() {
    let before = song(&[(1, 1, 0, Distorted)]);
    let after = over(before.clone(), 2, 3, Some(Distorted));
    assert_eq!(marks(&after), [(0, 0, 2, Distorted), (1, 1, 0, Distorted)]);

    let to_the_end = over(song(&[]), 10, 11, Some(Distorted));
    assert_eq!(marks(&to_the_end), [(2, 0, 2, Distorted)]);
}

#[test]
fn clearing_a_range_removes_its_marks_and_the_music_after_keeps_its_sound() {
    let before = song(&[(0, 0, 0, Distorted), (0, 1, 2, Clean), (1, 0, 1, Distorted)]);
    let after = over(before.clone(), 2, 5, None);

    assert_eq!(heard(&after), replaced(&before, 2, 5, Distorted));
    assert_eq!(marks(&after), [(0, 0, 0, Distorted)]);
}

#[test]
fn a_range_of_one_beat_changes_that_beat_alone() {
    let before = song(&[]);
    let after = over(before.clone(), 4, 4, Some(Distorted));

    assert_eq!(heard(&after), replaced(&before, 4, 4, Distorted));
}
