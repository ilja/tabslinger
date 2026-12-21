//! The bytes of a stereo PCM WAV file: the header and the samples.

/// Bytes before the samples.
pub const WAV_HEADER: usize = 44;
const CHANNELS: u16 = 2;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BitDepth {
    #[default]
    Sixteen,
    TwentyFour,
}

impl BitDepth {
    pub fn bits(self) -> u16 {
        match self {
            Self::Sixteen => 16,
            Self::TwentyFour => 24,
        }
    }

    /// Bytes of one stereo sample.
    fn frame(self) -> u16 {
        CHANNELS * self.bits() / 8
    }

    /// The most stereo samples one WAV file can hold.
    pub fn most_frames(self) -> u64 {
        u64::from(u32::MAX - WAV_HEADER as u32) / u64::from(self.frame())
    }
}

/// The header of a file of `frames` stereo samples, at most [`BitDepth::most_frames`].
pub fn wav_header(depth: BitDepth, sample_rate: u32, frames: u64) -> [u8; WAV_HEADER] {
    let frames = frames.min(depth.most_frames()) as u32;
    let data = frames * u32::from(depth.frame());
    let mut header = [0; WAV_HEADER];
    let mut at = 0;
    let mut put = |bytes: &[u8]| {
        header[at..at + bytes.len()].copy_from_slice(bytes);
        at += bytes.len();
    };
    put(b"RIFF");
    put(&(WAV_HEADER as u32 - 8 + data).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16_u32.to_le_bytes());
    // Plain PCM.
    put(&1_u16.to_le_bytes());
    put(&CHANNELS.to_le_bytes());
    put(&sample_rate.to_le_bytes());
    put(&(sample_rate * u32::from(depth.frame())).to_le_bytes());
    put(&depth.frame().to_le_bytes());
    put(&depth.bits().to_le_bytes());
    put(b"data");
    put(&data.to_le_bytes());
    header
}

/// Appends `block` as little-endian integers; samples beyond -1 to 1 are held there.
pub fn wav_samples(depth: BitDepth, block: &[[f32; 2]], out: &mut Vec<u8>) {
    let full = f64::from((1_u32 << (depth.bits() - 1)) - 1);
    let bytes = usize::from(depth.bits() / 8);
    for &sample in block.iter().flatten() {
        let value = (f64::from(sample).clamp(-1.0, 1.0) * full).round() as i32;
        out.extend_from_slice(&value.to_le_bytes()[..bytes]);
    }
}
