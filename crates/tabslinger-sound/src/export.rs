//! Rendering a song or a part of it to samples for a file, with the ring of the last notes.
//! No metronome and no playback volume.

use crate::player::amp_sound;
use crate::{
    MAX_TRACKS, MixTrack, Mixer, ScheduleOptions, SongPos, TimeMap, TrackEvents, schedule,
};
use tabslinger_core::Song;

/// Most seconds the strings and the room may ring after the last note.
const LONGEST_RING: f64 = 30.0;

/// What to render.
#[derive(Clone, Copy, Debug)]
pub struct ExportSource<'a> {
    pub song: &'a Song,
    /// Indices of the tracks to hear, muted or not; None for the mix the song plays with.
    pub tracks: Option<&'a [usize]>,
    pub from: SongPos,
    /// Where the music ends; None for the end of the song.
    pub to: Option<SongPos>,
    pub seed: u64,
    pub sample_rate: u32,
}

/// A song being rendered block by block.
pub struct Export {
    mixer: Mixer,
    /// Seconds of music before the ring.
    length: f64,
}

impl Export {
    pub fn new(source: ExportSource<'_>) -> Self {
        let song = source.song;
        let options = ScheduleOptions {
            from: source.from,
            to: source.to,
            ..ScheduleOptions::default()
        };
        let chosen: Vec<usize> = match source.tracks {
            Some(tracks) => tracks.to_vec(),
            None => (0..song.tracks.len()).collect(),
        };
        let parts: Vec<(usize, TrackEvents)> = chosen
            .into_iter()
            .filter(|&track| track < song.tracks.len())
            .take(MAX_TRACKS)
            .map(|track| (track, schedule(song, track, &options)))
            .collect();
        let whole_mix = source.tracks.is_none();
        let mix: Vec<MixTrack<'_>> = parts
            .iter()
            .map(|(index, events)| {
                let mix = song.tracks[*index].mix;
                MixTrack {
                    events,
                    sound: amp_sound(mix.sound),
                    double_take: mix.double_take,
                    volume: mix.volume.get(),
                    mute: whole_mix && mix.muted,
                    solo: whole_mix && mix.solo,
                }
            })
            .collect();
        let map = TimeMap::new(song, Default::default());
        let (start, end) = map.span(source.from, source.to);
        let lead_in = map.lead_in(song, source.from);
        let length = parts
            .iter()
            .fold(end - start + lead_in, |length, (_, events)| {
                length.max(events.end)
            });
        Self {
            mixer: Mixer::new(&mix, source.seed, source.sample_rate),
            length,
        }
    }

    /// Writes the next samples into `block` and returns how many; 0 when the song is over.
    pub fn render(&mut self, block: &mut [[f32; 2]]) -> usize {
        let position = self.mixer.position();
        let done = position >= self.length
            && (self.mixer.is_finished() || position >= self.length + LONGEST_RING);
        if done {
            return 0;
        }
        self.mixer.render(block);
        block.len()
    }

    /// How far the music is rendered, 0 to 1.
    pub fn progress(&self) -> f64 {
        if self.length <= 0.0 {
            return 1.0;
        }
        (self.mixer.position() / self.length).min(1.0)
    }
}
