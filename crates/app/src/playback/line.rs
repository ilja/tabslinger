//! The way to an engine: the speakers, or for headless runs and tests no device at all, where
//! the engine renders as the frame clock moves and the samples go nowhere.

use tabslinger_sound::{Command, Engine, Remote, link};

use super::speakers::Speakers;

const SILENT_RATE: u32 = 48_000;
const BLOCK: usize = 512;
/// Most seconds a silent engine catches up at once.
const LONGEST_STEP: f64 = 60.0;

pub struct Line {
    remote: Remote,
    rate: u32,
    sink: Sink,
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
        Self {
            remote,
            rate: SILENT_RATE,
            sink: Sink::Silent {
                engine: Box::new(engine),
                last: None,
            },
        }
    }

    pub fn speakers() -> Result<Self, String> {
        let (remote, rate, speakers) = Speakers::open()?;
        Ok(Self {
            remote,
            rate,
            sink: Sink::Speakers(speakers),
        })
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

    /// Why the device stopped working.
    pub fn failure(&self) -> Option<String> {
        match &self.sink {
            Sink::Silent { .. } => None,
            Sink::Speakers(speakers) => speakers.failure(),
        }
    }
}
