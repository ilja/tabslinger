//! A song made ready to play: every track scheduled and its guitars built. Making one
//! allocates; playing it does not.

use std::sync::Arc;

use tabslinger_core::{BarId, Song, TrackId, TrackSound};

use super::Timeline;
use crate::{
    AmpSound, Carried, MAX_TRACKS, MixTrack, Mixer, ScheduleOptions, SongPos, Speed, TrackEvents,
    schedule,
};

/// What a playback is made of.
pub struct PlaybackSource<'a> {
    pub song: &'a Song,
    /// Which open document this is; a sounding song is only carried on within one.
    pub document: u64,
    /// The id of each track of the song.
    pub tracks: Vec<TrackId>,
    /// The id of each bar of the song.
    pub bars: Vec<BarId>,
    pub speed: Speed,
    /// What repeats when looping and where play ends: from a place to another, None for the
    /// end of the song. The whole song without it.
    pub range: Option<(SongPos, Option<SongPos>)>,
    pub seed: u64,
}

pub struct Playback {
    pub(super) document: u64,
    pub(super) tracks: Vec<TrackId>,
    pub(super) timeline: Arc<Timeline>,
    pub(super) mixer: Mixer,
    /// Seconds where the range starts and ends.
    pub(super) range: (f64, f64),
}

impl Playback {
    pub fn new(source: PlaybackSource<'_>, sample_rate: u32) -> Box<Self> {
        let song = source.song;
        let timeline = Arc::new(Timeline::new(song, source.bars, source.speed));
        let options = ScheduleOptions {
            speed: source.speed,
            ..ScheduleOptions::default()
        };
        let events: Vec<TrackEvents> = (0..song.tracks.len().min(MAX_TRACKS))
            .map(|track| schedule(song, track, &options))
            .collect();
        let tracks: Vec<MixTrack<'_>> = song
            .tracks
            .iter()
            .zip(&events)
            .map(|(track, events)| MixTrack {
                events,
                sound: amp_sound(track.mix.sound),
                double_take: track.mix.double_take,
                volume: track.mix.volume.get(),
                mute: track.mix.muted,
                solo: track.mix.solo,
            })
            .collect();
        let mixer = Mixer::new(&tracks, source.seed, sample_rate);
        let range = source.range.map_or((0.0, timeline.total()), |(from, to)| {
            timeline.map().span(from, to)
        });
        Box::new(Self {
            document: source.document,
            tracks: source.tracks,
            timeline,
            mixer,
            range,
        })
    }

    pub fn timeline(&self) -> &Arc<Timeline> {
        &self.timeline
    }

    /// For each of this playback's tracks, where `old` has it.
    pub(super) fn carried_from(&self, old: &Playback) -> Carried {
        let mut carried = [None; MAX_TRACKS];
        for (slot, id) in carried.iter_mut().zip(&self.tracks) {
            *slot = old.tracks.iter().position(|other| other == id);
        }
        carried
    }
}

pub fn amp_sound(sound: TrackSound) -> AmpSound {
    match sound {
        TrackSound::Clean => AmpSound::Clean,
        TrackSound::Distorted => AmpSound::Distorted,
    }
}
