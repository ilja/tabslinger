//! The way to an engine: the speakers, or for headless runs and tests no device at all, where
//! the engine renders as the frame clock moves and the samples go nowhere.

use std::time::Duration;

use tabslinger_sound::{Command, Engine, Remote, link};

use super::speakers::Speakers;

const SILENT_RATE: u32 = 48_000;
const BLOCK: usize = 512;
/// Most seconds a silent engine catches up at once.
const LONGEST_STEP: f64 = 60.0;
/// Seconds with nothing to sound after which the output rests, so that the computer can sleep.
/// Longer than a typed note rings.
const REST_AFTER: f64 = 5.0;

pub struct Line {
    remote: Remote,
    rate: u32,
    sink: Sink,
    /// The frame clock at which the song last stood with nothing asked of it since.
    quiet_since: Option<f64>,
    resting: bool,
    /// Stands in for an audio thread that has not run since the last command.
    #[cfg(test)]
    pub held: bool,
}

enum Sink {
    Silent {
        engine: Box<Engine>,
        /// The frame clock the engine has rendered up to; None until the next frame.
        last: Option<f64>,
    },
    Speakers(Speakers),
}

impl Line {
    pub fn silent() -> Self {
        let (remote, engine) = link(SILENT_RATE);
        let sink = Sink::Silent {
            engine: Box::new(engine),
            last: None,
        };
        Self::new(remote, SILENT_RATE, sink)
    }

    pub fn speakers() -> Result<Self, String> {
        let (remote, rate, speakers) = Speakers::open()?;
        Ok(Self::new(remote, rate, Sink::Speakers(speakers)))
    }

    fn new(remote: Remote, rate: u32, sink: Sink) -> Self {
        Self {
            remote,
            rate,
            sink,
            quiet_since: None,
            resting: false,
            #[cfg(test)]
            held: false,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn remote(&self) -> &Remote {
        &self.remote
    }

    pub fn send(&mut self, command: Command) {
        let restarts = matches!(command, Command::Play { .. } | Command::Resume);
        self.remote.send(command);
        self.wake();
        #[cfg(test)]
        if self.held {
            return;
        }
        if let Sink::Silent { engine, last } = &mut self.sink {
            // Takes the command at once.
            engine.render(&mut []);
            if restarts {
                *last = None;
            }
        }
    }

    /// Brings a silent engine up to `now` on the frame clock and frees what came back.
    pub fn pump(&mut self, now: f64) {
        if let Sink::Silent { engine, last } = &mut self.sink {
            if let Some(since) = *last {
                let seconds = (now - since).clamp(0.0, LONGEST_STEP);
                let mut frames = (seconds * f64::from(self.rate)).round() as usize;
                let mut block = [[0.0; 2]; BLOCK];
                while frames > 0 {
                    let len = frames.min(BLOCK);
                    engine.render(&mut block[..len]);
                    frames -= len;
                }
            }
            *last = Some(now);
        }
        self.remote.collect();
    }

    /// Call every frame: rests the output once it has had nothing to sound for long enough.
    /// Returns when to call again, if nothing else does.
    pub fn rest_when_quiet(&mut self, now: f64, running: bool) -> Option<Duration> {
        if running || self.resting {
            return None;
        }
        let since = *self.quiet_since.get_or_insert(now);
        let left = REST_AFTER - (now - since);
        if left > 0.0 {
            return Some(Duration::from_secs_f64(left));
        }
        self.resting = true;
        if let Sink::Speakers(speakers) = &mut self.sink {
            speakers.rest();
        }
        None
    }

    #[cfg(test)]
    pub fn is_resting(&self) -> bool {
        self.resting
    }

    fn wake(&mut self) {
        self.quiet_since = None;
        if std::mem::take(&mut self.resting)
            && let Sink::Speakers(speakers) = &mut self.sink
        {
            speakers.wake();
        }
    }

    /// Seconds from rendering a sample to hearing it.
    #[cfg_attr(test, expect(dead_code, reason = "tests set the latency they want"))]
    pub fn latency(&self) -> f64 {
        match &self.sink {
            Sink::Silent { .. } => 0.0,
            Sink::Speakers(speakers) => speakers.latency().as_secs_f64(),
        }
    }

    /// Why the device stopped working.
    pub fn failure(&self) -> Option<String> {
        match &self.sink {
            Sink::Silent { .. } => None,
            Sink::Speakers(speakers) => speakers.failure(),
        }
    }
}
