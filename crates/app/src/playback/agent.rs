//! What the agent's playback and export tools do in the app. Nothing here opens a dialog.

use tabslinger_core::Fraction;
use tabslinger_mcp::{
    ExportReport, HostRequest, PlaybackReport, ToolReply, host_error, playback_reply,
};
use tabslinger_sound::{BitDepth, PlayState, SongPos};

use super::SEED;
use crate::app_state::AppState;
use crate::export::{ExportRequest, Outcome};

impl AppState {
    pub(crate) fn host_call(&mut self, request: HostRequest) -> ToolReply {
        match request {
            HostRequest::Play {
                from,
                to,
                looping,
                speed,
            } => {
                if let Some(speed) = speed {
                    self.set_speed(speed);
                }
                let from = start_of(from);
                let range = (to.is_some() || from.bar > 0).then(|| (from, to.map(end_of)));
                if let Err(reason) = self.start_playback(from, range, false) {
                    return host_error(&self.open, "no_audio", &format!("Can’t play: {reason}"));
                }
                if let Some(looping) = looping {
                    self.loop_this_play(looping);
                }
            }
            HostRequest::Stop => self.stop_playback(),
            HostRequest::Report => self.place_playhead(),
            HostRequest::Export {
                path,
                tracks,
                from,
                to,
            } => {
                let request = ExportRequest {
                    song: self.open.document().song().clone(),
                    path,
                    tracks,
                    from: start_of(from),
                    to: to.map(end_of),
                    depth: BitDepth::Sixteen,
                    seed: SEED,
                };
                if !self.run_export(request) {
                    let message = "An export is already running.";
                    return host_error(&self.open, "export_running", message);
                }
            }
        }
        playback_reply(&self.open, &self.playback_report())
    }

    fn playback_report(&self) -> PlaybackReport {
        let state = match self.player.state() {
            PlayState::Stopped => "stopped",
            PlayState::Paused => "paused",
            PlayState::CountingIn => "counting_in",
            PlayState::Playing => "playing",
        };
        let place = self
            .player
            .playhead()
            .zip(self.playhead_counter())
            .map(|(playhead, (counter, _))| (playhead.bar, counter));
        let export = self.export.job.as_ref().map(|job| {
            let (state, progress, seconds, message) = match job.outcome() {
                None => ("exporting", job.progress(), None, None),
                Some(Outcome::Done(seconds)) => ("done", 1.0, Some(*seconds), None),
                Some(Outcome::Cancelled) => ("cancelled", job.progress(), None, None),
                Some(Outcome::Failed(reason)) => {
                    ("failed", job.progress(), None, Some(reason.clone()))
                }
            };
            ExportReport {
                path: job.path.to_string_lossy().into_owned(),
                state,
                progress,
                seconds,
                message,
            }
        });
        PlaybackReport {
            state,
            place,
            speed: self.player.speed(),
            looping: self.looping(),
            listening: self.settings.listening.name(),
            export,
        }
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
