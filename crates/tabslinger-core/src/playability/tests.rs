use super::*;
use crate::{
    Beat, BeatContent, BeatMarks, BendCurve, CurvePoint, Duration, Harmonic, NoteMarks, SlideOut,
    Voice, new_document_song, sample_song,
};

fn note(string: u8, fret: u8) -> Note {
    Note::new(string, Fret::Number(fret))
}

fn marked(string: u8, fret: u8, mark: impl FnOnce(&mut NoteMarks)) -> Note {
    let mut note = note(string, fret);
    mark(&mut note.marks);
    note
}

fn beat(length: i64, notes: &[Note]) -> Beat {
    let content = match notes {
        [] => BeatContent::Rest,
        [first, others @ ..] => BeatContent::Notes {
            first: *first,
            others: others.to_vec(),
        },
    };
    Beat {
        duration: Duration::plain(length),
        content,
        marks: BeatMarks::default(),
    }
}

fn chord(frets: &[(u8, u8)]) -> Beat {
    let notes: Vec<Note> = frets.iter().map(|&(s, f)| note(s, f)).collect();
    beat(1, &notes)
}

/// A song whose first bar holds these voices.
fn song_with(voices: Vec<Vec<Beat>>) -> Song {
    let mut song = new_document_song();
    song.tracks[0].bars[0].voices = voices.into_iter().map(|beats| Voice { beats }).collect();
    song
}

fn codes(song: &Song) -> Vec<&'static str> {
    playability_warnings(song, &Touched::AllBars)
        .iter()
        .map(|warning| warning.code)
        .collect()
}

fn chord_codes(frets: &[(u8, u8)]) -> Vec<&'static str> {
    codes(&song_with(vec![vec![chord(frets)]]))
}

#[test]
fn the_sample_song_has_no_warnings() {
    assert_eq!(codes(&sample_song()), Vec::<&str>::new());
}

#[test]
fn a_stretch_depends_on_the_position() {
    assert_eq!(chord_codes(&[(5, 1), (2, 6)]), ["stretch"]);
    assert!(chord_codes(&[(5, 1), (2, 5)]).is_empty());
    assert!(chord_codes(&[(5, 5), (2, 10)]).is_empty());
    assert_eq!(chord_codes(&[(5, 5), (2, 11)]), ["stretch"]);
    assert!(chord_codes(&[(5, 12), (2, 18)]).is_empty());
    assert_eq!(chord_codes(&[(5, 12), (2, 19)]), ["stretch"]);
}

#[test]
fn a_stretch_leaves_out_open_and_tapped_strings_and_counts_the_capo() {
    assert!(chord_codes(&[(1, 0), (5, 7), (4, 9)]).is_empty());
    let tap = marked(2, 12, |marks| marks.attack = Some(Attack::Tap));
    assert!(codes(&song_with(vec![vec![beat(1, &[note(5, 2), tap])]])).is_empty());
    let mut song = song_with(vec![vec![chord(&[(5, 1), (2, 6)])]]);
    song.tracks[0].capo = 4;
    assert!(codes(&song).is_empty(), "6 frets fit from the fifth fret");
}

#[test]
fn a_stretch_counts_notes_both_voices_hold_but_not_let_ring() {
    let two_voices = song_with(vec![
        vec![beat(1, &[note(1, 9)])],
        vec![beat(2, &[note(6, 1)]), beat(2, &[])],
    ]);
    assert_eq!(codes(&two_voices), ["stretch"]);

    let ringing = marked(6, 1, |marks| marks.let_ring = true);
    let one_after_another = song_with(vec![vec![beat(2, &[ringing]), beat(2, &[note(1, 9)])]]);
    assert!(codes(&one_after_another).is_empty());
}

#[test]
fn five_separate_frets_need_too_many_fingers() {
    let five = [(1, 5), (2, 4), (3, 3), (4, 2), (5, 1)];
    assert_eq!(chord_codes(&five), ["too_many_fingers"]);
    assert!(chord_codes(&five[1..]).is_empty());
    let with_thumb = [(2, 5), (3, 4), (4, 3), (5, 2), (6, 1)];
    assert!(chord_codes(&with_thumb).is_empty());
}

#[test]
fn a_barre_saves_fingers_unless_a_string_under_it_needs_a_lower_fret() {
    let f_major = [(1, 1), (2, 1), (3, 2), (4, 3), (5, 3), (6, 1)];
    assert!(chord_codes(&f_major).is_empty());
    let ring_barre = [(1, 5), (2, 7), (3, 7), (4, 7), (5, 5)];
    assert!(chord_codes(&ring_barre).is_empty());
    // Fret 2 on string 2 keeps a finger from lying across strings 1 to 3 at fret 3.
    let blocked = [(1, 3), (2, 1), (3, 3), (4, 4), (5, 5)];
    assert_eq!(chord_codes(&blocked), ["too_many_fingers"]);
    let higher_between = [(1, 3), (2, 4), (3, 3), (4, 2), (5, 1)];
    assert!(chord_codes(&higher_between).is_empty());
}

#[test]
fn voices_cannot_hold_two_frets_on_one_string() {
    let voices = |second: Note| {
        song_with(vec![
            vec![beat(2, &[note(2, 5)]), beat(2, &[])],
            vec![beat(4, &[]), beat(4, &[second]), beat(2, &[])],
        ])
    };
    let warnings = playability_warnings(&voices(note(2, 7)), &Touched::AllBars);
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].code, "string_conflict");
    assert_eq!(
        (warnings[0].voice, warnings[0].pos),
        (2, Fraction::new(1, 4))
    );
    assert!(codes(&voices(note(2, 5))).is_empty());
    assert!(codes(&voices(note(3, 7))).is_empty());
    let tap = marked(2, 12, |marks| marks.attack = Some(Attack::Tap));
    assert!(codes(&voices(tap)).is_empty());
    let after = song_with(vec![
        vec![beat(2, &[note(2, 5)]), beat(2, &[])],
        vec![beat(2, &[]), beat(2, &[note(2, 7)])],
    ]);
    assert!(codes(&after).is_empty());
}

/// A bar of 32nds: `beats`, then rests.
fn fast(beats: Vec<Beat>) -> Song {
    let rests = 32 - beats.len();
    let mut all = beats;
    all.extend(std::iter::repeat_n(beat(32, &[]), rests));
    song_with(vec![all])
}

#[test]
fn a_fast_jump_of_more_than_seven_frets_is_flagged() {
    let jump = |from: Note, to: Note| fast(vec![beat(32, &[from]), beat(32, &[to])]);
    assert_eq!(codes(&jump(note(1, 2), note(1, 10))), ["fast_shift"]);
    assert_eq!(codes(&jump(note(1, 10), note(2, 2))), ["fast_shift"]);
    assert!(codes(&jump(note(1, 2), note(1, 9))).is_empty());
    assert!(codes(&jump(note(1, 0), note(1, 10))).is_empty());
    let slide = marked(1, 2, |marks| marks.slide_out = Some(SlideOut::Shift));
    assert!(codes(&jump(slide, note(1, 10))).is_empty());
    let tap = marked(1, 10, |marks| marks.attack = Some(Attack::Tap));
    assert!(codes(&jump(note(1, 2), tap)).is_empty());
    let harmonic = marked(1, 12, |marks| marks.harmonic = Some(Harmonic::Natural));
    assert!(codes(&jump(harmonic, note(1, 2))).is_empty());
    let rest_between = fast(vec![
        beat(32, &[note(1, 2)]),
        beat(32, &[]),
        beat(32, &[note(1, 10)]),
    ]);
    assert!(codes(&rest_between).is_empty());
}

#[test]
fn a_jump_with_80_ms_or_more_is_fine() {
    let jump = |tempo: u16| {
        let mut song = song_with(vec![vec![
            beat(16, &[note(1, 2)]),
            beat(16, &[note(1, 10)]),
        ]]);
        song.bars[0].tempo_bpm = tempo;
        codes(&song)
    };
    // A sixteenth lasts 125 ms at 120 and 75 ms at 200.
    assert!(jump(120).is_empty());
    assert_eq!(jump(200), ["fast_shift"]);
}

#[test]
fn a_jump_across_a_barline_counts_for_both_bars() {
    let mut song = new_document_song();
    let mut first = vec![beat(32, &[]); 31];
    first.push(beat(32, &[note(1, 2)]));
    song.tracks[0].bars[0].voices[0].beats = first;
    song.tracks[0].bars[1].voices[0].beats = vec![beat(32, &[note(1, 12)])];
    for bar in [0, 1] {
        let touched = Touched::Bars(vec![BarRef { track: 0, bar }]);
        let warnings = playability_warnings(&song, &touched);
        assert_eq!(warnings.len(), 1, "bar {bar}");
        assert_eq!(warnings[0].bar, 2);
    }
    let elsewhere = Touched::Bars(vec![BarRef { track: 0, bar: 2 }]);
    assert!(playability_warnings(&song, &elsewhere).is_empty());
    // A short bar leaves time before the next one.
    song.tracks[0].bars[0].voices[0].beats.remove(0);
    assert!(codes(&song).is_empty());
}

#[test]
fn a_let_ring_note_cut_on_its_string_is_flagged() {
    let ring = |string, fret| marked(string, fret, |marks| marks.let_ring = true);
    let line = |beats: &[Note]| {
        let beats = beats.iter().map(|&n| beat(8, &[n])).collect();
        codes(&song_with(vec![beats]))
    };
    assert_eq!(
        line(&[ring(2, 3), ring(1, 0), ring(2, 5)]),
        ["let_ring_conflict"]
    );
    assert!(line(&[ring(2, 3), ring(1, 0), ring(3, 5)]).is_empty());
    assert!(line(&[ring(2, 3), ring(2, 3)]).is_empty(), "struck again");
    assert!(
        line(&[ring(2, 3), note(1, 0), ring(2, 5)]).is_empty(),
        "run ended"
    );
    assert!(
        line(&[ring(2, 3), note(2, 5)]).is_empty(),
        "outside the run"
    );
    let mut hammer = ring(2, 3);
    hammer.marks.legato = true;
    assert!(line(&[hammer, ring(2, 5)]).is_empty());
}

#[test]
fn bends_are_limited_on_the_low_strings_and_everywhere() {
    let bend = |string, fret, quarter_tones| {
        let point = |time| CurvePoint {
            time,
            quarter_tones,
        };
        let curve = BendCurve::new(&[point(0), point(12)]).unwrap();
        let bent = marked(string, fret, |marks| marks.bend = Some(curve));
        codes(&song_with(vec![vec![beat(1, &[bent])]]))
    };
    assert_eq!(bend(4, 4, 6), ["bend_range"]);
    assert!(bend(4, 4, 4).is_empty());
    assert!(bend(4, 5, 6).is_empty());
    assert!(bend(3, 4, 6).is_empty());
    assert_eq!(bend(1, 12, 8), ["bend_range"]);
}

#[test]
fn only_places_in_touched_bars_are_reported() {
    let mut song = new_document_song();
    let ring = |fret| marked(2, fret, |marks| marks.let_ring = true);
    let bend = BendCurve::new(&[0, 12].map(|time| CurvePoint {
        time,
        quarter_tones: 8,
    }))
    .unwrap();
    let bent = marked(1, 12, |marks| marks.bend = Some(bend));
    song.tracks[0].bars[0].voices[0].beats = vec![beat(1, &[ring(3)])];
    song.tracks[0].bars[1].voices[0].beats = vec![beat(2, &[ring(5)]), beat(2, &[bent])];
    let found = |bar| {
        let touched = Touched::Bars(vec![BarRef { track: 0, bar }]);
        playability_warnings(&song, &touched)
            .iter()
            .map(|warning| warning.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(found(0), ["let_ring_conflict"]);
    assert_eq!(found(1), ["let_ring_conflict", "bend_range"]);
    assert!(found(2).is_empty());
}
