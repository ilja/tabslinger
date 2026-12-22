//! The playhead: read from the engine every frame while the song runs, and followed by the
//! score unless the user scrolled away.

use rune::Tx;
use tabslinger_sound::PlayState;
use tabslinger_ui::SPACE_12;

use crate::app_state::AppState;

/// More than the time of one sample at any rate in use.
const ONE_SAMPLE: f64 = 1e-3;

/// Where the song stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playhead {
    /// Index of the bar, from 0.
    pub bar: usize,
    /// Whole notes from the start of the bar.
    pub pos: f64,
}

#[derive(Debug, Default)]
pub(super) struct Follow {
    /// The system last scrolled to.
    system: Option<usize>,
    /// The user scrolled while the song played.
    let_go: bool,
}

impl Follow {
    /// Follows again, from wherever the playhead is.
    pub fn resume(&mut self) {
        *self = Self::default();
    }
}

impl AppState {
    /// Every frame: moves a silent engine along, takes the engine's state and place, and scrolls
    /// along. True when something shown changed.
    pub(crate) fn playback_poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        let Some(line) = &mut self.player.line else {
            return false;
        };
        if let Some(reason) = line.failure() {
            self.player.line = None;
            self.player.intent = PlayState::Stopped;
            self.place_playhead();
            self.report(Some(format!("Playback stopped: {reason}")), tx);
            return true;
        }
        line.pump(now);
        if let Some(wait) = line.rest_when_quiet(now, self.player.intent.is_running()) {
            tx.wake_after(wait);
        }
        let status = line.remote().status();
        let ended = line.remote().is_current(status)
            && status.state == PlayState::Stopped
            && self.player.intent != PlayState::Stopped;
        if ended {
            self.player.intent = PlayState::Stopped;
            self.end_loop_once();
        }
        let before = (self.player.playhead, ended);
        self.place_playhead();
        if self.player.is_running() {
            tx.wake_after(std::time::Duration::ZERO);
            self.follow_playhead(tx);
        }
        before != (self.player.playhead, false)
    }

    /// Lets a silent engine play on for `seconds`, for a scene to show.
    pub(crate) fn play_ahead(&mut self, seconds: f64) {
        if let Some(line) = &mut self.player.line {
            line.pump(0.0);
            line.pump(seconds);
        }
        self.place_playhead();
    }

    /// Reads the playhead from the engine.
    pub(super) fn place_playhead(&mut self) {
        let player = &self.player;
        let read = || {
            let line = player.line.as_ref()?;
            let remote = line.remote();
            let status = remote.status();
            if player.state() == PlayState::Stopped {
                return None;
            }
            let (timeline, seconds) = if remote.has_taken(status, player.moved) {
                let mut seconds = status.frame as f64 / f64::from(line.rate());
                if status.state == PlayState::Playing {
                    seconds = heard(seconds, player.latency(), player.heard_from);
                } else if status.state == PlayState::CountingIn {
                    seconds = seconds.max(player.heard_from);
                }
                (remote.timeline(status)?, seconds)
            } else {
                (remote.newest()?, player.heard_from)
            };
            let place = timeline.map().at(seconds)?;
            Some(Playhead {
                bar: place.bar,
                pos: place.pos,
            })
        };
        let bars = self.open.document().song().bars.len();
        let playhead = match read() {
            Some(playhead) if playhead.bar < bars => Some(playhead),
            // The strings ring on after the last bar.
            Some(_) => None,
            None => None,
        };
        self.player.playhead = playhead;
        self.score.playhead = playhead.map(|playhead| (playhead.bar, playhead.pos));
    }

    /// The counter and tempo at the playhead.
    pub fn playhead_counter(&self) -> Option<(String, u16)> {
        let playhead = self.player.playhead?;
        let bar = self.open.document().song().bars.get(playhead.bar)?;
        let counter = tabslinger_core::counter_at(playhead.bar, playhead.pos, bar.meter);
        Some((counter, bar.tempo_bpm))
    }

    /// Scrolls the score to the playhead's system when it comes to another one.
    fn follow_playhead(&mut self, tx: &mut Tx) {
        let held = self.player.follow.let_go || self.drags_strip();
        if !self.settings.follow_playhead || held {
            return;
        }
        let Some(playhead) = self.player.playhead else {
            return;
        };
        let Some(system) = self.score.layout.system_of_bar(playhead.bar) else {
            return;
        };
        if self.player.follow.system == Some(system) {
            return;
        }
        let Some(place) = self.score_place.get() else {
            return;
        };
        self.player.follow.system = Some(system);
        // Scroll early: once the system after the playhead's does not show.
        let visible = self.visible_bars();
        let after = self.score.layout.systems[system].bars.end;
        let bars = self.open.document().song().bars.len();
        if visible.contains(&playhead.bar) && (after >= bars || visible.contains(&after)) {
            return;
        }
        let systems = self.score.layout.systems.iter();
        let systems = systems.map(|system| (system.bars.clone(), system.height as f32));
        let offset = place.offset_of_bar(systems, playhead.bar, SPACE_12);
        tx.scroll_to_y("score-scroll", offset.max(0.0));
    }

    /// The user scrolled: the score stays where they put it until play starts again.
    pub(crate) fn scrolled_by_hand(&mut self) {
        if self.player.is_running() {
            self.player.follow.let_go = true;
        }
    }
}

/// The place in the song that is being heard when the engine is at `rendered`: `latency`
/// behind it, and not before `from`, where play started. After a jump back past `from` there
/// is no such floor. The engine counts whole samples, so it can start a part of one early.
fn heard(rendered: f64, latency: f64, from: f64) -> f64 {
    let floor = if rendered + ONE_SAMPLE >= from {
        from
    } else {
        0.0
    };
    (rendered - latency).max(floor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_between_two_samples_is_not_heard_as_the_bar_before() {
        assert_eq!(heard(9.99999, 0.1, 10.0), 10.0);
        assert_eq!(heard(10.5, 0.1, 10.0), 10.4);
        assert_eq!(heard(5.0, 0.1, 10.0), 4.9);
    }
}
