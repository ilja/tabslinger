//! Where the engine is, in one word of memory: its state, the last command it took and the next
//! sample of the song.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PlayState {
    #[default]
    Stopped,
    Paused,
    CountingIn,
    Playing,
}

impl PlayState {
    const ALL: [Self; 4] = [Self::Stopped, Self::Paused, Self::CountingIn, Self::Playing];

    /// The song moves or is about to.
    pub fn is_running(self) -> bool {
        matches!(self, Self::CountingIn | Self::Playing)
    }
}

const FRAME_BITS: u32 = 48;
const SERIAL_BITS: u32 = 14;
const FRAME_MASK: u64 = (1 << FRAME_BITS) - 1;
const SERIAL_MASK: u64 = (1 << SERIAL_BITS) - 1;

/// Commands are numbered around a circle of this many.
pub(super) const SERIALS: u16 = 1 << SERIAL_BITS;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub state: PlayState,
    /// The number of the last command taken.
    pub serial: u16,
    /// The next sample of the song.
    pub frame: u64,
}

impl Status {
    pub(super) fn pack(self) -> u64 {
        ((self.state as u64) << (FRAME_BITS + SERIAL_BITS))
            | ((u64::from(self.serial) & SERIAL_MASK) << FRAME_BITS)
            | (self.frame & FRAME_MASK)
    }

    pub(super) fn unpack(word: u64) -> Self {
        Self {
            state: PlayState::ALL[(word >> (FRAME_BITS + SERIAL_BITS)) as usize],
            serial: ((word >> FRAME_BITS) & SERIAL_MASK) as u16,
            frame: word & FRAME_MASK,
        }
    }
}
