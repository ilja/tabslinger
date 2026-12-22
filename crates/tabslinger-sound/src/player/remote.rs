//! The app side of the engine: commands go over, finished playbacks come back to be freed, and
//! the status is read.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use super::status::{SERIALS, Status};
use super::{Command, Engine, Retired, Timeline};

/// Commands that can wait for the audio thread.
const COMMANDS: usize = 32;
/// More than can be on their way back: every waiting command and what the engine holds.
const RETURNS: usize = 4 * COMMANDS;

pub struct Remote {
    commands: SyncSender<(u16, Command)>,
    retired: Receiver<Retired>,
    status: Arc<AtomicU64>,
    serial: u16,
    /// Commands the channel had no room for yet.
    backlog: VecDeque<(u16, Command)>,
    /// The timelines the engine may still be reporting, oldest first, by their command.
    loads: VecDeque<(u16, Arc<Timeline>)>,
}

/// A new engine for `sample_rate` and the remote that drives it.
pub fn link(sample_rate: u32) -> (Remote, Engine) {
    let (commands, taken) = sync_channel(COMMANDS);
    let (retired, returned) = sync_channel(RETURNS);
    let status = Arc::new(AtomicU64::new(Status::default().pack()));
    let engine = Engine::new(taken, retired, Arc::clone(&status), sample_rate);
    let remote = Remote {
        commands,
        retired: returned,
        status,
        serial: 0,
        backlog: VecDeque::new(),
        loads: VecDeque::new(),
    };
    (remote, engine)
}

impl Remote {
    pub fn send(&mut self, command: Command) {
        self.serial = (self.serial + 1) % SERIALS;
        if let Command::Load(playback) = &command {
            self.loads
                .push_back((self.serial, Arc::clone(playback.timeline())));
            // A newer song replaces one that never left.
            if matches!(self.backlog.back(), Some((_, Command::Load(_)))) {
                self.backlog.pop_back();
            }
        }
        self.backlog.push_back((self.serial, command));
        self.collect();
    }

    /// Frees what came back and sends what waited. Call now and then.
    pub fn collect(&mut self) {
        while self.retired.try_recv().is_ok() {}
        while let Some(command) = self.backlog.pop_front() {
            if let Err(TrySendError::Full(command)) = self.commands.try_send(command) {
                self.backlog.push_front(command);
                break;
            }
        }
        let status = self.status();
        // Keep the newest timeline the engine has taken, and those still on their way.
        while self.loads.len() > 1 && taken(self.loads[1].0, status.serial) {
            self.loads.pop_front();
        }
    }

    pub fn status(&self) -> Status {
        Status::unpack(self.status.load(Ordering::Acquire))
    }

    /// Whether `status` already answers the last command sent.
    pub fn is_current(&self, status: Status) -> bool {
        status.serial == self.serial
    }

    /// The number of the last command sent.
    pub fn sent(&self) -> u16 {
        self.serial
    }

    /// Whether `status` comes after command `serial`.
    pub fn has_taken(&self, status: Status, serial: u16) -> bool {
        taken(serial, status.serial)
    }

    /// The timeline that `status` counts in.
    pub fn timeline(&self, status: Status) -> Option<&Arc<Timeline>> {
        self.loads
            .iter()
            .rev()
            .find(|(serial, _)| taken(*serial, status.serial))
            .or_else(|| self.loads.front())
            .map(|(_, timeline)| timeline)
    }

    /// The timeline of the newest song sent.
    pub fn newest(&self) -> Option<&Arc<Timeline>> {
        self.loads.back().map(|(_, timeline)| timeline)
    }
}

/// Whether the engine that reports `last` has taken command `serial`.
fn taken(serial: u16, last: u16) -> bool {
    last.wrapping_sub(serial) % SERIALS < SERIALS / 2
}
