//! Playing the song: the transport's commands, keeping the engine's song up to date with the
//! document, and the playhead.

mod agent;
mod follow;
mod line;
mod preview;
mod speakers;
#[cfg(test)]
mod tests;

use rune::Tx;
use tabslinger_core::{BarId, BeatRef, DocumentId, Fraction, Revision};
use tabslinger_sound::{Command, PlayState, Playback, PlaybackSource, SongPos, Speed};

use crate::app_settings::Listening;
use crate::app_state::AppState;

pub use follow::Playhead;

pub use line::Line;

/// The speeds the transport steps through, in percent.
pub const SPEEDS: [u16; 13] = [25, 40, 50, 60, 70, 75, 80, 90, 100, 110, 125, 150, 200];
pub const SLOWEST: u16 = SPEEDS[0];
pub const FASTEST: u16 = SPEEDS[SPEEDS.len() - 1];
const VOLUME_STEP: u8 = 10;
/// Every play of a song sounds the same.
pub const SEED: u64 = 0x7ab5;

/// A written place that stays with its bar through edits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Anchor {
    bar: BarId,
    pos: Fraction,
}

pub struct Player {
    /// None until something is to be heard.
    line: Option<Line>,
    /// Play on the speakers; off in headless runs and tests.
    pub speakers: bool,
    /// The state last asked for; the engine may not have answered yet.
    intent: PlayState,
    /// The song the engine has.
    loaded: Option<(DocumentId, Revision)>,
    /// What repeats and where play ends.
    range: Option<(Anchor, Option<Anchor>)>,
    /// `range` is what the strip's window holds, not a selection or an agent's choice.
    loops_window: bool,
    speed: u16,
    /// Whether the play an agent asked for loops; the user's setting stays as it is.
    loop_once: Option<bool>,
    /// Seconds of the song where play last started: the playhead does not show before it
    /// while the first sound is still on its way out.
    heard_from: f64,
    /// The number of the last command that moved the play position. Until the engine has
    /// taken it, the engine's position is an old one.
    moved: u16,
    /// Stands in for the output latency of a line without a device.
    #[cfg(test)]
    latency: f64,
    /// The engine has the guitars that sound typed notes.
    has_preview_guitars: bool,
    playhead: Option<Playhead>,
    follow: follow::Follow,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            line: None,
            speakers: false,
            intent: PlayState::Stopped,
            loaded: None,
            range: None,
            loops_window: false,
            speed: 100,
            loop_once: None,
            heard_from: 0.0,
            moved: 0,
            #[cfg(test)]
            latency: 0.0,
            has_preview_guitars: false,
            playhead: None,
            follow: follow::Follow::default(),
        }
    }
}

impl Player {
    /// What the song does now.
    pub fn state(&self) -> PlayState {
        match &self.line {
            Some(line) => {
                let status = line.remote().status();
                if line.remote().is_current(status) {
                    status.state
                } else {
                    self.intent
                }
            }
            None => PlayState::Stopped,
        }
    }

    pub fn is_running(&self) -> bool {
        self.state().is_running()
    }

    /// The strip's window is what repeats.
    pub fn loops_window(&self) -> bool {
        self.loops_window
    }

    /// The speed in percent.
    pub fn speed(&self) -> u16 {
        self.speed
    }

    /// Where the playing or paused song stands.
    pub fn playhead(&self) -> Option<Playhead> {
        self.playhead
    }

    /// The output stream is paused, as nothing has sounded for a while.
    #[cfg(test)]
    pub fn output_rests(&self) -> bool {
        self.line.as_ref().is_some_and(Line::is_resting)
    }

    /// Seconds from rendering a sample to hearing it.
    fn latency(&self) -> f64 {
        #[cfg(test)]
        return self.latency;
        #[cfg(not(test))]
        self.line.as_ref().map_or(0.0, Line::latency)
    }

    fn send(&mut self, command: Command) {
        if let Some(line) = &mut self.line {
            let moves = matches!(
                command,
                Command::Play { .. } | Command::Resume | Command::Seek(_)
            );
            line.send(command);
            if moves {
                self.moved = line.remote().sent();
            }
        }
    }

    fn ask(&mut self, intent: PlayState, command: Command) {
        self.intent = intent;
        self.send(command);
    }
}

fn start_of(bar: usize) -> SongPos {
    SongPos {
        bar,
        pos: Fraction::ZERO,
    }
}

/// Past every beat of the bar, which the times hold to its end.
fn end_of(bar: usize) -> SongPos {
    SongPos {
        bar,
        pos: Fraction::new(1024, 1),
    }
}

/// From the start of the first of `bars` to the end of the last.
fn range_of(bars: &std::ops::Range<usize>) -> (SongPos, Option<SongPos>) {
    (start_of(bars.start), bars.end.checked_sub(1).map(end_of))
}

impl AppState {
    /// Space: stop a running song, else play from the cursor or the selection.
    pub fn toggle_play(&mut self) {
        if self.player.is_running() {
            self.stop_playback();
        } else {
            self.play_from_cursor();
        }
    }

    /// The play button: pause, go on, or start.
    pub fn play_or_pause(&mut self) {
        match self.player.state() {
            PlayState::Playing | PlayState::CountingIn => {
                self.player.ask(PlayState::Paused, Command::Pause);
                self.place_playhead();
            }
            PlayState::Paused => self.resume_playback(),
            PlayState::Stopped => self.play_from_cursor(),
        }
    }

    pub fn play_from_cursor(&mut self) {
        let start = self.open.session().play_start();
        let pos = |place: BeatRef| SongPos {
            bar: place.bar,
            pos: place.pos,
        };
        let mut from = pos(start.from);
        let mut range = start.to.map(|to| (from, Some(pos(to))));
        let loops_window = range.is_none() && self.looping();
        if loops_window {
            let bars = self.hold_window();
            if !bars.contains(&from.bar) {
                from = start_of(bars.start);
            }
            range = Some(range_of(&bars));
        }
        match self.start_playback(from, range, self.settings.count_in) {
            Ok(()) => self.player.loops_window = loops_window,
            Err(reason) => self.report_until_a_key(format!("Can’t play: {reason}")),
        }
    }

    /// Plays from `from`; `range` is what loops and where play ends, the whole song when None.
    /// An error says why there is nothing to play on.
    pub fn start_playback(
        &mut self,
        from: SongPos,
        range: Option<(SongPos, Option<SongPos>)>,
        count_in: bool,
    ) -> Result<(), String> {
        self.open_line()?;
        self.player.range = range.and_then(|range| self.anchors(range));
        self.player.loops_window = false;
        let Some(seconds) = self.load_song().map(|timeline| timeline.seconds_of(from)) else {
            return Ok(());
        };
        self.end_loop_once();
        let state = if count_in {
            PlayState::CountingIn
        } else {
            PlayState::Playing
        };
        self.player.heard_from = seconds;
        self.player.follow.resume();
        self.player.ask(
            state,
            Command::Play {
                from: seconds,
                count_in,
            },
        );
        self.place_playhead();
        Ok(())
    }

    pub fn stop_playback(&mut self) {
        self.end_loop_once();
        self.player.ask(PlayState::Stopped, Command::Stop);
        self.place_playhead();
    }

    pub fn resume_playback(&mut self) {
        if let Some(line) = &self.player.line {
            let frame = line.remote().status().frame;
            self.player.heard_from = frame as f64 / f64::from(line.rate());
        }
        self.player.follow.resume();
        self.player.ask(PlayState::Playing, Command::Resume);
    }

    /// Moves play to the start of the song, or of the bars that loop; while it stands, moves
    /// the cursor to bar 1.
    pub fn return_to_start(&mut self, tx: &mut Tx) {
        if self.player.state() == PlayState::Stopped {
            self.go_to_bar(0, tx);
            return;
        }
        let start = if self.player.loops_window {
            start_of(self.window_bars().start)
        } else {
            SongPos::default()
        };
        self.jump_to(start);
    }

    /// Moves the playing or paused song to the start of `bar`, or of the nearest bar that loops.
    pub(crate) fn play_from_bar(&mut self, bar: usize) {
        let bars = self.window_bars();
        let bar = if self.player.loops_window && !bars.is_empty() {
            bar.clamp(bars.start, bars.end - 1)
        } else {
            bar
        };
        if self.player.playhead.is_some_and(|now| now.bar != bar) {
            self.jump_to(start_of(bar));
        }
    }

    /// Moves the playing or paused song to `place`.
    fn jump_to(&mut self, place: SongPos) {
        let line = self.player.line.as_ref();
        let newest = line.and_then(|line| line.remote().newest());
        let Some(seconds) = newest.map(|timeline| timeline.seconds_of(place)) else {
            return;
        };
        self.player.heard_from = seconds;
        self.player.send(Command::Seek(seconds));
        self.player.follow.resume();
        self.place_playhead();
    }

    /// Whether the window's bars, or what else plays, repeat.
    pub fn looping(&self) -> bool {
        self.player.loop_once.unwrap_or(self.settings.looping)
    }

    pub fn toggle_loop(&mut self) {
        let looping = !self.looping();
        self.player.loop_once = None;
        self.change_settings(|settings| settings.looping = looping);
        if looping {
            self.hold_window();
        }
        self.loop_over_window();
    }

    /// Puts the window on the whole song and loops it.
    pub fn loop_whole_song(&mut self) {
        self.player.loop_once = None;
        self.change_settings(|settings| settings.looping = true);
        self.hold_whole_song();
        self.loop_over_window();
    }

    /// Gives the running or paused song the window's bars to repeat, or the whole song when
    /// Loop is off. A selection, or what an agent plays, keeps its own range.
    pub(crate) fn loop_over_window(&mut self) {
        let own_range = self.player.range.is_some() && !self.player.loops_window;
        let looping = self.looping();
        if self.player.state() == PlayState::Stopped
            || own_range
            || looping == self.player.loops_window && !looping
        {
            return;
        }
        self.player.loops_window = looping;
        if !looping {
            self.player.range = None;
            self.load_song();
            return;
        }
        let bars = self.take_window_range();
        let playhead = self.player.playhead;
        self.load_song();
        if playhead.is_none_or(|playhead| !bars.contains(&playhead.bar)) {
            self.jump_to(start_of(bars.start));
        }
    }

    /// Makes the window's bars what repeats, and gives them.
    fn take_window_range(&mut self) -> std::ops::Range<usize> {
        let bars = self.hold_window();
        self.player.range = self.anchors(range_of(&bars));
        bars
    }

    fn anchors(&self, (from, to): (SongPos, Option<SongPos>)) -> Option<(Anchor, Option<Anchor>)> {
        Some((self.anchor(from)?, to.and_then(|to| self.anchor(to))))
    }

    fn anchor(&self, place: SongPos) -> Option<Anchor> {
        let bar = self.open.document().bar_id(place.bar)?;
        Some(Anchor {
            bar,
            pos: place.pos,
        })
    }

    /// Loops, or does not, until this play ends.
    pub(super) fn loop_this_play(&mut self, looping: bool) {
        self.player.loop_once = Some(looping);
        self.follow_loop();
    }

    pub(super) fn end_loop_once(&mut self) {
        if self.player.loop_once.take().is_some() {
            self.follow_loop();
        }
    }

    fn follow_loop(&mut self) {
        let looping = self.looping();
        self.player.send(Command::Loop(looping));
        self.refresh_menu();
    }

    /// Plays every track, and the typed notes, in this sound. The song stays as it is.
    pub fn set_listening(&mut self, listening: Listening) {
        self.change_settings(|settings| settings.listening = listening);
    }

    /// Sets the speed to `percent`, held to the range.
    pub fn set_speed(&mut self, percent: u16) {
        let percent = percent.clamp(SLOWEST, FASTEST);
        if percent == self.player.speed {
            return;
        }
        self.player.speed = percent;
        self.refresh_menu();
        if self.player.state() != PlayState::Stopped {
            self.load_song();
        }
    }

    /// One step faster or slower.
    pub fn step_speed(&mut self, faster: bool) {
        let speed = self.player.speed;
        let next = if faster {
            SPEEDS.iter().find(|&&step| step > speed)
        } else {
            SPEEDS.iter().rev().find(|&&step| step < speed)
        };
        if let Some(&next) = next {
            self.set_speed(next);
        }
    }

    /// One step louder or softer.
    pub fn step_volume(&mut self, louder: bool) {
        let volume = self.settings.volume;
        let volume = if louder {
            volume.saturating_add(VOLUME_STEP).min(100)
        } else {
            volume.saturating_sub(VOLUME_STEP)
        };
        self.change_settings(|settings| settings.volume = volume);
    }

    /// Keeps the engine's song the document's: an edit is sent over, another song stops play.
    pub(crate) fn sync_playback(&mut self) {
        if self.player.state() == PlayState::Stopped {
            return;
        }
        let now = (self.open.id(), self.open.document().revision());
        match self.player.loaded {
            Some((id, _)) if id != now.0 => self.stop_playback(),
            Some(loaded) if loaded != now => {
                if self.player.loops_window {
                    self.take_window_range();
                }
                self.load_song();
            }
            _ => {}
        }
    }

    /// Hands the loop, metronome, volume and sound settings to the engine.
    pub(crate) fn apply_playback_settings(&mut self) {
        let looping = self.looping();
        let settings = &self.settings;
        let commands = [
            Command::Loop(looping),
            Command::Metronome(settings.metronome),
            Command::Volume(settings.volume),
            Command::Listen(settings.listening.amp()),
        ];
        for command in commands {
            self.player.send(command);
        }
    }

    /// Opens the speakers, or the silent stand-in, unless a line is open.
    fn open_line(&mut self) -> Result<(), String> {
        if self.player.line.is_some() {
            return Ok(());
        }
        let line = if self.player.speakers {
            Line::speakers()?
        } else {
            Line::silent()
        };
        self.player.line = Some(line);
        self.player.has_preview_guitars = false;
        self.apply_playback_settings();
        Ok(())
    }

    /// Sends the document's song to the engine and returns its times.
    fn load_song(&mut self) -> Option<std::sync::Arc<tabslinger_sound::Timeline>> {
        let rate = self.player.line.as_ref()?.rate();
        let playback = self.prepare_playback(rate);
        let timeline = std::sync::Arc::clone(playback.timeline());
        self.player.loaded = Some((self.open.id(), self.open.document().revision()));
        self.player.send(Command::Load(playback));
        Some(timeline)
    }

    fn prepare_playback(&self, rate: u32) -> Box<Playback> {
        let document = self.open.document();
        let song = document.song();
        let place = |anchor: Anchor| {
            Some(SongPos {
                bar: document.bar_index(anchor.bar)?,
                pos: anchor.pos,
            })
        };
        let range = self
            .player
            .range
            .and_then(|(from, to)| Some((place(from)?, to.and_then(place))));
        let speed = Speed::new(f64::from(self.player.speed) / 100.0).unwrap_or_default();
        Playback::new(
            PlaybackSource {
                song,
                document: self.open.id().number(),
                tracks: (0..song.tracks.len())
                    .filter_map(|track| document.track_id(track))
                    .collect(),
                bars: (0..song.bars.len())
                    .filter_map(|bar| document.bar_id(bar))
                    .collect(),
                speed,
                range,
                seed: SEED,
            },
            rate,
        )
    }
}
