//! A song made ready to play: every track scheduled and its guitars built. Making one
//! allocates; playing it does not.

use std::sync::Arc;

use tabslinger_core::{BarId, Song, TrackId, TrackSound};

use super::Timeline;
use crate::feel::RAKE_MAX_SHARE;
use crate::schedule::{LeadIn, Span, schedule_span};
use crate::time_map::SAME_TIME_S;
use crate::{
    AmpSound, Carried, EventKind, MAX_TRACKS, MixTrack, Mixer, SongPos, Speed, TrackEvents,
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
    /// The beats that are led into.
    lead_ins: Vec<LeadIn>,
    /// How much earlier than written a loop jumps and lands, so that the lead-in of its first
    /// beat sounds at the end of the pass before.
    pub(super) loop_lead: f64,
}

impl Playback {
    pub fn new(source: PlaybackSource<'_>, sample_rate: u32) -> Box<Self> {
        let song = source.song;
        let timeline = Arc::new(Timeline::new(song, source.bars, source.speed));
        let map = timeline.map();
        let range = source
            .range
            .map_or((0.0, timeline.total()), |(from, to)| map.span(from, to));
        // Nothing past the range sounds, not even what leads into the beat that follows it.
        let span = Span {
            zero: 0.0,
            start: map.span(SongPos::default(), None).0,
            end: range.1,
        };
        let (events, lead_ins): (Vec<TrackEvents>, Vec<Vec<LeadIn>>) =
            (0..song.tracks.len().min(MAX_TRACKS))
                .map(|track| schedule_span(song, track, map, span))
                .unzip();
        let lead_ins = lead_ins.concat();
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
        let loop_lead = lead_in_at(&lead_ins, range.0).min(loop_room(&events, range));
        Box::new(Self {
            document: source.document,
            tracks: source.tracks,
            timeline,
            mixer,
            range,
            lead_ins,
            loop_lead,
        })
    }

    /// How much before the beat at `seconds` the sound starts when play starts there.
    pub(super) fn lead_in_at(&self, seconds: f64) -> f64 {
        lead_in_at(&self.lead_ins, seconds)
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

fn lead_in_at(lead_ins: &[LeadIn], seconds: f64) -> f64 {
    lead_ins
        .iter()
        .filter(|lead| (lead.beat - seconds).abs() < SAME_TIME_S)
        .fold(0.0, |longest, lead| longest.max(lead.seconds))
}

/// How much of the end of a loop may give way, as a rake takes from the beat before: a part of
/// the time after the last pick.
fn loop_room(events: &[TrackEvents], (start, end): (f64, f64)) -> f64 {
    let last_pick = events
        .iter()
        .flat_map(|track| &track.events)
        .filter(|event| matches!(event.kind, EventKind::Pick(_) | EventKind::Scrape { .. }))
        .map(|event| event.at)
        .fold(start, f64::max);
    (end - last_pick).max(0.0) * RAKE_MAX_SHARE
}

pub fn amp_sound(sound: TrackSound) -> AmpSound {
    match sound {
        TrackSound::Clean => AmpSound::Clean,
        TrackSound::Distorted => AmpSound::Distorted,
    }
}
