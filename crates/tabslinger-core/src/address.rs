//! Where something sits in a song.

/// The place of a beat, or of one string of it. Indices count from zero; strings count from 1.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Address {
    pub track: usize,
    pub bar: usize,
    pub voice: usize,
    pub beat: usize,
    /// `None` addresses the whole beat.
    pub string: Option<u8>,
}
