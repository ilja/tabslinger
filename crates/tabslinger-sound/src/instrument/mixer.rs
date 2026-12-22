//! Up to 32 guitars in one room, with volume, mute and solo, into a soft limiter.

use super::amp::AmpSound;
use super::guitar::BLOCK;
use super::limiter::limited;
use super::ramp::Ramp;
use super::rate::Rate;
use super::room::Room;
use super::transport::Transport;
use super::voice::{GuitarOptions, Take, Voice};
use super::voicing as v;
use crate::events::{EventKind, TrackEvents};

mod handover;

pub use handover::Carried;

pub const MAX_TRACKS: usize = 32;
/// Most takes that play: one per track, and second takes for as many double takes as still
/// leave the audio thread room to spare.
const MAX_TAKES: usize = 48;

#[derive(Clone, Copy, Debug)]
pub struct MixTrack<'a> {
    pub events: &'a TrackEvents,
    pub sound: AmpSound,
    /// Play the part twice, left and right.
    pub double_take: bool,
    /// 0 to 100.
    pub volume: u8,
    pub mute: bool,
    pub solo: bool,
}

struct TakeInMix {
    voice: Box<Voice>,
    /// Share of the take in the left and right output.
    sides: [f64; 2],
}

struct Channel {
    takes: Vec<TakeInMix>,
    /// A doubled part sends this much into the room, whatever its sound.
    doubled_send: Option<f64>,
    volume: u8,
    mute: bool,
    solo: bool,
    gain: Ramp,
}

fn takes(double: bool) -> &'static [(Take, [f64; 2])] {
    if double {
        &[
            (Take::FirstOfTwo, [1.0, v::TAKE_BLEED]),
            (Take::SecondOfTwo, [v::TAKE_BLEED, 1.0]),
        ]
    } else {
        &[(Take::Only, [1.0, 1.0])]
    }
}

/// Which tracks play twice: those that ask for it, the loudest first while takes are left.
fn doubled(tracks: &[MixTrack<'_>]) -> [bool; MAX_TRACKS] {
    let mut asking: Vec<usize> = (0..tracks.len())
        .filter(|&index| tracks[index].double_take)
        .collect();
    asking.sort_by_key(|&index| std::cmp::Reverse(tracks[index].volume));
    let mut doubled = [false; MAX_TRACKS];
    for &index in asking.iter().take(MAX_TAKES.saturating_sub(tracks.len())) {
        doubled[index] = true;
    }
    doubled
}

pub struct Mixer {
    channels: Vec<Channel>,
    room: Room,
    transport: Transport,
    rate: Rate,
    end: f64,
}

impl Mixer {
    /// Allocates everything [`Mixer::render`] needs. Tracks after the first [`MAX_TRACKS`] are
    /// left out.
    pub fn new(tracks: &[MixTrack<'_>], seed: u64, sample_rate: u32) -> Self {
        let rate = Rate::new(sample_rate);
        let tracks = &tracks[..tracks.len().min(MAX_TRACKS)];
        let ramp = rate.output_samples(v::GAIN_RAMP);
        let doubled = doubled(tracks);
        let channels = tracks
            .iter()
            .zip(doubled)
            .enumerate()
            .map(|(index, (track, doubled))| {
                let takes = takes(doubled)
                    .iter()
                    .enumerate()
                    .map(|(n, &(take, sides))| {
                        let options = GuitarOptions {
                            seed: seed.wrapping_add((index * 2 + n) as u64),
                            take,
                            ..GuitarOptions::default()
                        };
                        let mut voice = Box::new(Voice::new(track.sound, options, rate));
                        voice.load(track.events);
                        TakeInMix { voice, sides }
                    })
                    .collect();
                Channel {
                    takes,
                    doubled_send: doubled.then_some(v::DOUBLED_ROOM),
                    volume: track.volume,
                    mute: track.mute,
                    solo: track.solo,
                    gain: Ramp::new(0.0, ramp),
                }
            })
            .collect();
        let mut mixer = Self {
            channels,
            room: Room::new(&rate),
            transport: Transport::new(&rate),
            rate,
            end: tracks.iter().fold(0.0, |end, t| t.events.end.max(end)),
        };
        mixer.aim_gains();
        for channel in &mut mixer.channels {
            channel.gain = Ramp::new(channel.gain.target(), ramp);
        }
        mixer
    }

    fn aim_gains(&mut self) {
        let any_solo = self.channels.iter().any(|channel| channel.solo);
        for channel in &mut self.channels {
            let heard = !channel.mute && (!any_solo || channel.solo);
            let volume = f64::from(channel.volume.min(100)) / v::UNITY_VOLUME;
            channel
                .gain
                .head_for(if heard { volume * volume } else { 0.0 });
        }
    }

    fn change(&mut self, track: usize, change: impl FnOnce(&mut Channel)) {
        if let Some(channel) = self.channels.get_mut(track) {
            change(channel);
            self.aim_gains();
        }
    }

    pub fn set_volume(&mut self, track: usize, volume: u8) {
        self.change(track, |channel| channel.volume = volume);
    }

    pub fn set_mute(&mut self, track: usize, mute: bool) {
        self.change(track, |channel| channel.mute = mute);
    }

    pub fn set_solo(&mut self, track: usize, solo: bool) {
        self.change(track, |channel| channel.solo = solo);
    }

    /// Every track plays in `sound` whatever is written, or as written with None.
    pub fn set_listening(&mut self, sound: Option<AmpSound>) {
        let takes = self.channels.iter_mut().flat_map(|c| &mut c.takes);
        takes.for_each(|take| take.voice.listen(sound));
    }

    /// Plays an event on a track now, as when a typed note is heard.
    pub fn play(&mut self, track: usize, string: usize, kind: EventKind) {
        if let Some(channel) = self.channels.get_mut(track)
            && !channel.gain.is_silent()
        {
            for take in &mut channel.takes {
                take.voice.trigger(string, kind);
            }
        }
    }

    /// Seconds of the next sample.
    pub fn position(&self) -> f64 {
        self.transport.frame() as f64 / self.rate.output
    }

    /// The next sample, counted from the start of the song.
    pub fn frame(&self) -> u64 {
        self.transport.frame()
    }

    /// The samples of fade out left before a jump. Until then [`Self::frame`] names where the
    /// jump goes.
    pub(crate) fn fading_out(&self) -> u64 {
        self.transport.fading_out()
    }

    /// Continues at `seconds` at once, with all sound cleared. For a mix that is not heard.
    pub fn restart(&mut self, seconds: f64) {
        let frame = self.rate.output_samples(seconds);
        self.transport.restart(frame);
        self.jump(frame);
    }

    /// Continues at `seconds` after a short fade.
    pub fn seek(&mut self, seconds: f64) {
        let frame = self.rate.output_samples(seconds);
        if let Some(frame) = self.transport.seek(frame) {
            self.jump(frame);
        }
    }

    fn jump(&mut self, frame: u64) {
        for channel in &mut self.channels {
            channel.takes.iter_mut().for_each(|t| t.voice.jump(frame));
        }
        self.room.clear();
    }

    /// True once the last note is let go and the strings have stopped.
    pub fn is_finished(&self) -> bool {
        self.position() >= self.end
            && self
                .channels
                .iter()
                .all(|channel| channel.takes.iter().all(|t| t.voice.is_silent()))
    }

    /// Writes the next samples. Never allocates, locks or panics.
    pub fn render(&mut self, mut out: &mut [[f32; 2]]) {
        while !out.is_empty() {
            let span = self.transport.span(out.len().min(BLOCK));
            if let Some(frame) = span.jump {
                self.jump(frame);
            }
            let (now, later) = out.split_at_mut(span.len);
            self.render_span(now);
            out = later;
        }
    }

    fn render_span(&mut self, out: &mut [[f32; 2]]) {
        let mut mix = [[0.0; 2]; BLOCK];
        let mut sent = [0.0; BLOCK];
        let mut dry = [0.0; BLOCK];
        let mut gains = [0.0; BLOCK];
        let mut room = [0.0; BLOCK];
        let len = out.len();
        for channel in &mut self.channels {
            if channel.gain.is_silent() {
                channel.takes.iter_mut().for_each(|t| t.voice.skip(len));
                continue;
            }
            gains[..len]
                .iter_mut()
                .for_each(|g| *g = channel.gain.next());
            for take in &mut channel.takes {
                let dry = &mut dry[..len];
                take.voice.render_with_room(dry, &mut room[..len]);
                for i in 0..len {
                    let y = dry[i] * gains[i];
                    mix[i][0] += y * take.sides[0];
                    mix[i][1] += y * take.sides[1];
                    sent[i] += y * channel.doubled_send.unwrap_or(room[i]);
                }
            }
        }
        for (i, frame) in out.iter_mut().enumerate() {
            let [left, right] = self.room.process(sent[i]);
            let gain = self.transport.advance();
            *frame = [
                limited((mix[i][0] + left) * gain),
                limited((mix[i][1] + right) * gain),
            ];
        }
    }
}
