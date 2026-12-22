use super::*;
use crate::{BeatPosition, Command, Mark, SetMark, Song, execute, new_document_song};

/// Four quarters in each of two 4/4 bars, with `marks` on them by (bar, quarter).
fn marked(marks: &[(u32, i64, Mark)]) -> Song {
    let mut song = new_document_song();
    for bar in &mut song.tracks[0].bars[..2] {
        bar.voices = vec![crate::Voice {
            beats: (0..4).map(|_| quarter()).collect(),
        }];
    }
    for (bar, quarter, mark) in marks {
        let command = Command::SetMark(SetMark {
            at: BeatPosition {
                track: 1,
                bar: *bar,
                voice: 1,
                pos: Fraction::new(*quarter, 4),
            },
            to: None,
            mark: mark.clone(),
        });
        execute(&mut song, &command).expect("a mark");
    }
    song
}

fn quarter() -> crate::Beat {
    let mut beat = crate::Beat::rest(crate::Duration {
        base: Fraction::new(1, 4),
        dots: 0,
        tuplets: Default::default(),
    });
    beat.content = crate::BeatContent::Notes {
        first: crate::Note::new(5, crate::Fret::Number(0)),
        others: Vec::new(),
    };
    beat
}

fn meters(song: &Song) -> Vec<Fraction> {
    song.bars.iter().map(|bar| bar.meter.length()).collect()
}

fn wah(pedal: Wah) -> Mark {
    Mark::Wah { pedal }
}

fn swell(shape: Swell) -> Mark {
    Mark::Swell { shape }
}

/// The value at each eighth of the first `bars` bars.
fn eighths(line: &PedalLine, bars: usize) -> Vec<Option<f64>> {
    (0..bars)
        .flat_map(|bar| (0..8).map(move |i| line.at(bar, Fraction::new(i, 8))))
        .collect()
}

#[test]
fn the_wah_holds_its_mark_and_moves_to_the_next_over_a_quarter_before_it() {
    let song = marked(&[
        (1, 1, wah(Wah::Closed)),
        (1, 3, wah(Wah::Open)),
        (2, 2, wah(Wah::Off)),
    ]);
    let line = song.tracks[0].wah_line(&meters(&song));
    let (off, closed, half, open) = (None, Some(0.0), Some(0.5), Some(1.0));
    assert_eq!(
        eighths(&line, 2),
        [
            off, off, closed, closed, closed, half, open, open, //
            open, open, open, open, off, off, off, off,
        ]
    );
}

#[test]
fn a_swell_runs_over_neighbouring_beats_and_a_fade_out_stays_down_until_the_next_pick() {
    let song = marked(&[
        (1, 0, swell(Swell::In)),
        (1, 1, swell(Swell::In)),
        (1, 2, swell(Swell::Out)),
    ]);
    let line = song.tracks[0].volume_line(&meters(&song));
    let values: Vec<f64> = eighths(&line, 1).into_iter().flatten().collect();
    // In over two quarters, out over one, then picked again at the next beat.
    assert_eq!(values, [0.0, 0.25, 0.5, 0.75, 1.0, 0.5, 1.0, 1.0]);
}

#[test]
fn a_fade_in_and_out_peaks_in_the_middle_of_its_range() {
    let song = marked(&[(1, 0, swell(Swell::Both)), (1, 1, swell(Swell::Both))]);
    let line = song.tracks[0].volume_line(&meters(&song));
    let values: Vec<f64> = eighths(&line, 1).into_iter().flatten().take(5).collect();
    assert_eq!(values, [0.0, 0.5, 1.0, 0.5, 1.0]);
}

#[test]
fn the_segments_of_a_bar_cut_a_swell_at_the_barline() {
    let song = marked(&[(1, 3, swell(Swell::In)), (2, 0, swell(Swell::In))]);
    let line = song.tracks[0].volume_line(&meters(&song));
    let second: Vec<PedalSegment> = line.in_bar(1).collect();
    assert_eq!(second[0].start, Some(0.5));
    assert_eq!(second[0].end, Some(1.0));
    assert_eq!(second[0].from, Fraction::ZERO);
    assert_eq!(second[0].to, Fraction::new(1, 4));
}
