//! The audio side: takes commands, renders the song, the clicks and typed notes, and says where
//! it is. [`Engine::render`] never allocates, locks, frees or waits.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender};

use super::click::Clicker;
use super::status::{PlayState, Status};
use super::timeline::CountIn;
use super::{Command, Playback, Retired, relocate};
use crate::instrument::{Ramp, limited};
use crate::{EventKind, Guitar, Pick, STRINGS};

/// Samples worked at a time.
const BLOCK: usize = 256;
/// Seconds in which the song fades when it stops, pauses or changes its guitars.
const GATE_SECONDS: f64 = 0.012;
/// The mix fades for this long before a jump, so a loop starts that early.
const JUMP_SECONDS: f64 = 0.005;
const VOLUME_SECONDS: f64 = 0.02;
/// Ranges shorter than this do not loop.
const SHORTEST_LOOP: f64 = 0.05;
/// How long a typed note is held, and how long it may ring after.
const PREVIEW_HELD: f64 = 0.45;
const PREVIEW_RING: f64 = 1.5;

struct Counting {
    count: CountIn,
    /// Samples since the count started.
    done: u64,
}

/// The guitar that sounds typed notes, apart from the song.
#[derive(Default)]
struct Preview {
    guitar: Option<Box<Guitar>>,
    /// Samples left until the note is let go, and until the guitar is silent.
    held: u64,
    ringing: u64,
}

pub struct Engine {
    commands: Receiver<(u16, Command)>,
    retired: SyncSender<Retired>,
    status: Arc<AtomicU64>,
    rate: f64,
    serial: u16,
    deck: Option<Box<Playback>>,
    /// A playback that waits for the sounding one to fade.
    next: Option<Box<Playback>>,
    state: PlayState,
    counting: Counting,
    /// Where pause stopped.
    paused_at: f64,
    /// 1 while the song plays, falling to 0 once it stops.
    gate: Ramp,
    volume: Ramp,
    looping: bool,
    metronome: bool,
    click: Clicker,
    preview: Preview,
}

impl Engine {
    pub(super) fn new(
        commands: Receiver<(u16, Command)>,
        retired: SyncSender<Retired>,
        status: Arc<AtomicU64>,
        sample_rate: u32,
    ) -> Self {
        let rate = f64::from(sample_rate);
        Self {
            commands,
            retired,
            status,
            rate,
            serial: 0,
            deck: None,
            next: None,
            state: PlayState::Stopped,
            counting: Counting {
                count: CountIn {
                    beats: 0,
                    beat: 0.0,
                },
                done: 0,
            },
            paused_at: 0.0,
            gate: Ramp::new(0.0, (GATE_SECONDS * rate) as u64),
            volume: Ramp::new(1.0, (VOLUME_SECONDS * rate) as u64),
            looping: false,
            metronome: false,
            click: Clicker::new(sample_rate),
            preview: Preview::default(),
        }
    }

    /// Takes the commands that wait and writes the next samples.
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        while let Ok((serial, command)) = self.commands.try_recv() {
            self.serial = serial;
            self.take(command);
        }
        for block in out.chunks_mut(BLOCK) {
            self.render_block(block);
        }
        if out.is_empty() {
            self.settle();
        }
        self.publish();
    }

    fn publish(&self) {
        let frame = match (self.state, &self.deck) {
            (PlayState::Paused, _) => self.frames(self.paused_at),
            (_, Some(deck)) => deck.mixer.frame(),
            (_, None) => 0,
        };
        let status = Status {
            state: self.state,
            serial: self.serial,
            frame,
        };
        self.status.store(status.pack(), Ordering::Release);
    }

    fn frames(&self, seconds: f64) -> u64 {
        (seconds.max(0.0) * self.rate).round() as u64
    }

    fn seconds(&self, frames: u64) -> f64 {
        frames as f64 / self.rate
    }

    /// Frees nothing here: what is done with goes back to the app.
    fn retire(&self, retired: Retired) {
        if let Err(error) = self.retired.try_send(retired) {
            // The app takes these back before it sends more, so there is room. Losing the
            // memory is better than freeing it on this thread.
            std::mem::forget(error);
        }
    }

    fn take(&mut self, command: Command) {
        match command {
            Command::Load(playback) => {
                if let Some(waiting) = self.next.replace(playback) {
                    self.retire(Retired::Playback(waiting));
                }
                self.settle();
            }
            Command::Play { from, count_in } => self.play(from, count_in),
            Command::Resume => {
                if self.state == PlayState::Paused {
                    self.start(self.paused_at);
                }
            }
            Command::Pause => self.pause(),
            Command::Stop => self.stop(),
            Command::Seek(seconds) => self.seek(seconds),
            Command::Loop(looping) => self.looping = looping,
            Command::Metronome(metronome) => self.metronome = metronome,
            Command::Volume(volume) => self.set_volume(volume),
            Command::Preview {
                guitar,
                string,
                pick,
            } => self.sound(guitar, string, pick),
        }
    }

    /// Moves to `volume` without a step in what sounds, or takes it at once in silence.
    fn set_volume(&mut self, volume: u8) {
        let gain = f64::from(volume.min(100)) / 100.0;
        let silent =
            !self.state.is_running() && self.gate.now() == 0.0 && self.preview.ringing == 0;
        if silent {
            self.volume.set(gain * gain);
        } else {
            self.volume.head_for(gain * gain);
        }
    }

    /// Puts a waiting playback on the deck as soon as that is safe: at once while nothing
    /// sounds or all its guitars can go on, else after a fade.
    fn settle(&mut self) {
        let Some(next) = &self.next else {
            return;
        };
        let silent = self.gate.now() == 0.0;
        let same_song = self
            .deck
            .as_ref()
            .is_some_and(|deck| deck.document == next.document);
        let carries = self.deck.as_ref().is_some_and(|deck| {
            same_song
                && next
                    .mixer
                    .is_seamless_after(&deck.mixer, &next.carried_from(deck))
        });
        let moving = self.state.is_running() && same_song;
        if !(silent || (moving && carries)) {
            self.gate.head_for(0.0);
            return;
        }
        let Some(mut next) = self.next.take() else {
            return;
        };
        let Some(mut old) = self.deck.take() else {
            self.deck = Some(next);
            return;
        };
        if old.document != next.document {
            self.state = PlayState::Stopped;
        }
        match self.state {
            PlayState::Stopped => {}
            PlayState::Paused => match relocate(&old.timeline, &next.timeline, self.paused_at) {
                Some(seconds) => self.paused_at = seconds,
                None => self.state = PlayState::Stopped,
            },
            PlayState::CountingIn | PlayState::Playing => {
                let now = self.seconds(old.mixer.frame());
                match relocate(&old.timeline, &next.timeline, now) {
                    Some(seconds) => {
                        let carried = next.carried_from(&old);
                        next.mixer.take_over(&mut old.mixer, &carried, seconds);
                        self.gate.head_for(1.0);
                    }
                    None => self.state = PlayState::Stopped,
                }
            }
        }
        self.deck = Some(next);
        self.retire(Retired::Playback(old));
    }

    fn play(&mut self, from: f64, count_in: bool) {
        // A new start does not wait for the old sound to fade.
        if self.next.is_some() {
            self.state = PlayState::Stopped;
            self.gate.set(0.0);
            self.settle();
        }
        self.start(from);
        let Some(deck) = &self.deck else {
            return;
        };
        if count_in && let Some(count) = deck.timeline.count_in(from) {
            self.counting = Counting { count, done: 0 };
            self.state = PlayState::CountingIn;
        }
    }

    /// Plays from `from` at full strength, so that the first note keeps its attack.
    fn start(&mut self, from: f64) {
        let Some(deck) = &mut self.deck else {
            return;
        };
        if self.gate.now() == 0.0 {
            deck.mixer.restart(from);
        } else {
            deck.mixer.seek(from);
        }
        self.gate.set(1.0);
        self.state = PlayState::Playing;
    }

    fn pause(&mut self) {
        if !self.state.is_running() {
            return;
        }
        if let Some(deck) = &self.deck {
            self.paused_at = self.seconds(deck.mixer.frame());
            self.state = PlayState::Paused;
            self.gate.head_for(0.0);
        }
    }

    fn stop(&mut self) {
        self.state = PlayState::Stopped;
        self.gate.head_for(0.0);
    }

    fn seek(&mut self, seconds: f64) {
        match (self.state, &mut self.deck) {
            (PlayState::Playing | PlayState::CountingIn, Some(deck)) => deck.mixer.seek(seconds),
            (PlayState::Paused, _) => self.paused_at = seconds,
            _ => {}
        }
    }

    fn sound(&mut self, guitar: Option<Box<Guitar>>, string: usize, pick: Pick) {
        if let Some(guitar) = guitar
            && let Some(old) = self.preview.guitar.replace(guitar)
        {
            self.retire(Retired::Guitar(old));
        }
        let held = self.frames(PREVIEW_HELD);
        let ringing = held + self.frames(PREVIEW_RING);
        let Some(guitar) = &mut self.preview.guitar else {
            return;
        };
        for other in 0..STRINGS {
            guitar.play(other, EventKind::Release);
        }
        guitar.play(string, EventKind::Pick(pick));
        self.preview.held = held;
        self.preview.ringing = ringing;
    }

    fn render_block(&mut self, out: &mut [[f32; 2]]) {
        out.fill([0.0; 2]);
        let mut done = 0;
        while done < out.len() {
            self.settle();
            done += match self.state {
                PlayState::Playing => self.play_part(&mut out[done..]),
                PlayState::CountingIn => self.count_part(&mut out[done..]),
                PlayState::Stopped | PlayState::Paused => self.fade_part(&mut out[done..]),
            };
        }
        self.add_preview(out);
        for frame in out {
            let volume = self.volume.next() as f32;
            *frame = frame.map(|sample| limited(f64::from(sample * volume)));
        }
    }

    /// The tail of a song that stopped. Returns how much of `out` it did.
    fn fade_part(&mut self, out: &mut [[f32; 2]]) -> usize {
        if self.gate.now() > 0.0
            && let Some(deck) = &mut self.deck
        {
            deck.mixer.render(out);
            for frame in out.iter_mut() {
                let gain = self.gate.next() as f32;
                *frame = frame.map(|sample| sample * gain);
            }
        } else {
            self.gate.set(0.0);
        }
        self.click.add(out);
        out.len()
    }

    fn count_part(&mut self, out: &mut [[f32; 2]]) -> usize {
        let CountIn { beats, beat } = self.counting.count;
        let beat = self.frames(beat).max(1);
        let done = self.counting.done;
        if done == beat * u64::from(beats) {
            self.state = PlayState::Playing;
            return 0;
        }
        if done.is_multiple_of(beat) {
            self.click.strike(done == 0);
        }
        let len = out.len().min((beat - done % beat) as usize);
        self.click.add(&mut out[..len]);
        self.counting.done += len as u64;
        len
    }

    fn play_part(&mut self, out: &mut [[f32; 2]]) -> usize {
        let jump = self.frames(JUMP_SECONDS);
        let Some(deck) = &self.deck else {
            self.state = PlayState::Stopped;
            return 0;
        };
        let (start, end) = deck.range;
        let total = deck.timeline.total();
        let frame = deck.mixer.frame();
        let loops = self.looping && end - start >= SHORTEST_LOOP;
        // At the end of the song the strings ring out; an end inside it cuts them.
        let last = if loops || end < total {
            self.frames(end).saturating_sub(jump)
        } else {
            u64::MAX
        };
        if frame >= last || (!loops && frame >= self.frames(end) && deck.mixer.is_finished()) {
            if let (true, Some(deck)) = (loops, &mut self.deck) {
                deck.mixer.seek(start);
                return 0;
            }
            self.stop();
            return 0;
        }
        let fading = deck.mixer.fading_out();
        let mut len = out.len().min((last - frame).min(BLOCK as u64) as usize);
        if fading > 0 {
            // The clicks of the jump's target wait until the jump is made.
            len = len.min(fading as usize);
        } else {
            len = self.strike_click(frame, len);
        }

        let out = &mut out[..len];
        let mut song = [[0.0; 2]; BLOCK];
        if let Some(deck) = &mut self.deck {
            deck.mixer.render(&mut song[..len]);
        }
        for (frame, song) in out.iter_mut().zip(song) {
            let gain = self.gate.next() as f32;
            *frame = [frame[0] + song[0] * gain, frame[1] + song[1] * gain];
        }
        self.click.add(out);
        len
    }

    /// Strikes the click on `frame`, and returns `len` cut short of the next one.
    fn strike_click(&mut self, frame: u64, len: usize) -> usize {
        let Some(deck) = &self.deck else {
            return len;
        };
        let clicks = deck.timeline.clicks();
        let next = clicks.partition_point(|click| self.frames(click.at) < frame);
        let Some(click) = clicks.get(next) else {
            return len;
        };
        let at = self.frames(click.at);
        if at != frame {
            return len.min((at - frame) as usize);
        }
        if self.metronome {
            self.click.strike(click.accent);
        }
        clicks.get(next + 1).map_or(len, |after| {
            len.min((self.frames(after.at) - frame).max(1) as usize)
        })
    }

    fn add_preview(&mut self, out: &mut [[f32; 2]]) {
        if self.preview.ringing == 0 {
            return;
        }
        let Some(guitar) = &mut self.preview.guitar else {
            return;
        };
        let mut note = [[0.0; 2]; BLOCK];
        let note = &mut note[..out.len()];
        guitar.render(note);
        for (frame, note) in out.iter_mut().zip(note.iter()) {
            *frame = [frame[0] + note[0], frame[1] + note[1]];
        }
        let len = out.len() as u64;
        if self.preview.held > 0 && self.preview.held <= len {
            for string in 0..STRINGS {
                guitar.play(string, EventKind::Release);
            }
        }
        self.preview.held = self.preview.held.saturating_sub(len);
        self.preview.ringing = self.preview.ringing.saturating_sub(len);
    }
}
