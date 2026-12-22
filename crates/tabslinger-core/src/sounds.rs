//! Which sound a track has where: its own, until a mark on a beat changes it for the rest of
//! the song. All voices follow it, as one guitar goes through one amp.

use crate::{Bar, Fraction, Track, TrackSound};

/// The sounds of one track, by written place. Repeats do not move a mark.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sounds {
    bars: Vec<BarSounds>,
    start: TrackSound,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct BarSounds {
    /// What holds where the bar starts, before its own marks.
    entering: TrackSound,
    /// In order of position, one for each instant.
    marks: Vec<(Fraction, TrackSound)>,
}

impl Sounds {
    /// What sounds at `pos` in bar `bar`, from 0.
    pub fn at(&self, bar: usize, pos: Fraction) -> TrackSound {
        let Some(sounds) = self.bars.get(bar) else {
            return self.bars.last().map_or(self.start, BarSounds::leaving);
        };
        let before = sounds.marks.partition_point(|&(at, _)| at <= pos);
        before
            .checked_sub(1)
            .map_or(sounds.entering, |last| sounds.marks[last].1)
    }

    /// The marks of bar `bar`, in order of position.
    pub fn marks(&self, bar: usize) -> &[(Fraction, TrackSound)] {
        self.bars.get(bar).map_or(&[], |sounds| &sounds.marks)
    }

    /// True when any beat of the track changes the sound.
    pub fn changes(&self) -> bool {
        self.bars.iter().any(|bar| !bar.marks.is_empty())
    }
}

impl BarSounds {
    fn leaving(&self) -> TrackSound {
        self.marks.last().map_or(self.entering, |mark| mark.1)
    }
}

impl Track {
    /// What sounds at `pos` in bar `bar`, from 0, without building [`Track::sounds`].
    pub fn sound_at(&self, bar: usize, pos: Fraction) -> TrackSound {
        let held = bar.min(self.bars.len());
        let inside = self.bars.get(bar).and_then(|data| {
            let marks = bar_marks(data);
            let before = marks.partition_point(|&(at, _)| at <= pos);
            before.checked_sub(1).map(|last| marks[last].1)
        });
        inside.unwrap_or_else(|| {
            self.bars[..held]
                .iter()
                .rev()
                .filter(|data| marked(data))
                .find_map(|data| bar_marks(data).last().map(|mark| mark.1))
                .unwrap_or(self.mix.sound)
        })
    }

    /// True when any beat of the track changes the sound.
    pub fn changes_sound(&self) -> bool {
        self.bars.iter().any(marked)
    }

    pub fn sounds(&self) -> Sounds {
        let start = self.mix.sound;
        let mut holds = start;
        let bars = self
            .bars
            .iter()
            .map(|bar| {
                let sounds = BarSounds {
                    entering: holds,
                    marks: bar_marks(bar),
                };
                holds = sounds.leaving();
                sounds
            })
            .collect();
        Sounds { bars, start }
    }
}

fn marked(bar: &Bar) -> bool {
    bar.voices
        .iter()
        .flat_map(|voice| &voice.beats)
        .any(|beat| beat.marks.sound.is_some())
}

/// Of two voices that disagree at one instant, the lowest wins.
fn bar_marks(bar: &Bar) -> Vec<(Fraction, TrackSound)> {
    let mut marks: Vec<(Fraction, TrackSound)> = bar
        .voices
        .iter()
        .flat_map(|voice| {
            voice
                .starts()
                .into_iter()
                .zip(&voice.beats)
                .filter_map(|(pos, beat)| Some((pos, beat.marks.sound?)))
        })
        .collect();
    // Stable, so the lowest voice stays first of its instant.
    marks.sort_by_key(|mark| mark.0);
    marks.dedup_by_key(|mark| mark.0);
    marks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Beat, Duration, Song, plain_sample_song};
    use TrackSound::{Clean, Distorted};

    fn quarters(marks: [Option<TrackSound>; 4]) -> Vec<Beat> {
        marks
            .into_iter()
            .map(|sound| {
                let mut beat = Beat::rest(Duration::plain(4));
                beat.marks.sound = sound;
                beat
            })
            .collect()
    }

    fn song(bars: &[(usize, usize, [Option<TrackSound>; 4])]) -> Song {
        let mut song = plain_sample_song();
        for bar in &mut song.tracks[0].bars {
            bar.voices = Bar::empty().voices;
        }
        for &(bar, voice, marks) in bars {
            let voices = &mut song.tracks[0].bars[bar].voices;
            voices.resize_with(voices.len().max(voice + 1), || {
                Bar::empty().voices.remove(0)
            });
            voices[voice].beats = quarters(marks);
        }
        song
    }

    fn quarter(n: i64) -> Fraction {
        Fraction::new(n, 4)
    }

    #[test]
    fn a_mark_holds_until_the_next_and_the_track_sound_before_the_first() {
        let song = song(&[
            (1, 0, [None, Some(Distorted), None, None]),
            (3, 0, [None, None, Some(Clean), None]),
        ]);
        let sounds = song.tracks[0].sounds();
        for (bar, pos, expected) in [
            (0, 0, Clean),
            (1, 0, Clean),
            (1, 1, Distorted),
            (2, 3, Distorted),
            (3, 1, Distorted),
            (3, 2, Clean),
            (4, 0, Clean),
            (999, 0, Clean),
        ] {
            assert_eq!(
                sounds.at(bar, quarter(pos)),
                expected,
                "bar {bar} pos {pos}/4"
            );
        }
        for (bar, data) in song.tracks[0].bars.iter().enumerate() {
            for pos in (0..4).map(quarter) {
                assert_eq!(
                    song.tracks[0].sound_at(bar, pos),
                    sounds.at(bar, pos),
                    "{data:?}"
                );
            }
        }
        assert_eq!(song.tracks[0].sound_at(999, Fraction::ZERO), Clean);
        assert!(song.tracks[0].changes_sound());
        assert!(!plain_sample_song().tracks[0].changes_sound());
    }

    #[test]
    fn every_voice_follows_one_sound_and_the_lowest_wins_a_disagreement() {
        let song = song(&[
            (0, 0, [None, Some(Distorted), None, None]),
            (0, 1, [None, Some(Clean), None, Some(Clean)]),
        ]);
        let sounds = song.tracks[0].sounds();

        assert_eq!(
            sounds.marks(0),
            [(quarter(1), Distorted), (quarter(3), Clean)]
        );
    }
}
