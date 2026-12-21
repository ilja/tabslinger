//! The default output device through cpal. Its callback owns the engine and only renders.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use tabslinger_sound::{Engine, Remote, link};

/// Samples the engine renders at a time.
const BLOCK: usize = 512;

pub struct Speakers {
    /// Dropping the stream stops the sound and frees the engine.
    stream: Stream,
    errors: Receiver<cpal::Error>,
    /// Nanoseconds from a callback to its samples leaving the device, as the last one said.
    latency: Arc<AtomicU64>,
    /// Why the stream did not start again after a rest.
    stuck: Option<cpal::Error>,
}

impl Speakers {
    /// Opens the default device at its own rate, with a new engine playing on it.
    pub fn open() -> Result<(Remote, u32, Self), String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("there is no output device")?;
        let supported = device
            .default_output_config()
            .map_err(|error| error.to_string())?;
        let config = supported.config();
        let (remote, engine) = link(config.sample_rate);
        let (report, errors) = channel();
        let latency = Arc::new(AtomicU64::new(0));
        let told = Arc::clone(&latency);
        let stream = match supported.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config, engine, told, report),
            SampleFormat::I16 => build::<i16>(&device, config, engine, told, report),
            SampleFormat::I32 => build::<i32>(&device, config, engine, told, report),
            SampleFormat::U16 => build::<u16>(&device, config, engine, told, report),
            other => return Err(format!("the device wants {other} samples")),
        }
        .and_then(|stream| stream.play().map(|()| stream))
        .map_err(|error| error.to_string())?;
        let speakers = Self {
            stream,
            errors,
            latency,
            stuck: None,
        };
        Ok((remote, config.sample_rate, speakers))
    }

    /// How long a rendered sample takes to be heard.
    pub fn latency(&self) -> Duration {
        Duration::from_nanos(self.latency.load(Ordering::Relaxed))
    }

    /// Pauses the stream. Only for when the engine renders silence, so that stopping and
    /// starting again cannot click.
    pub fn rest(&mut self) {
        // A host that cannot pause goes on rendering silence.
        let _ = self.stream.pause();
    }

    pub fn wake(&mut self) {
        self.stuck = self.stream.play().err();
    }

    /// Why the stream stopped working. A rerouted or late stream goes on.
    pub fn failure(&self) -> Option<String> {
        self.stuck
            .iter()
            .cloned()
            .chain(self.errors.try_iter())
            .find(|error| {
                !matches!(
                    error.kind(),
                    ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied
                )
            })
            .map(|error| error.to_string())
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut engine: Engine,
    latency: Arc<AtomicU64>,
    report: Sender<cpal::Error>,
) -> Result<Stream, cpal::Error> {
    let channels = usize::from(config.channels).max(1);
    let mut block = [[0.0_f32; 2]; BLOCK];
    device.build_output_stream(
        config,
        move |data: &mut [T], info| {
            let times = info.timestamp();
            let ahead = times.playback.duration_since(times.callback);
            latency.store(ahead.as_nanos() as u64, Ordering::Relaxed);
            for frames in data.chunks_mut(BLOCK * channels) {
                let block = &mut block[..frames.len() / channels];
                engine.render(block);
                for (frame, &sample) in frames.chunks_mut(channels).zip(block.iter()) {
                    write(frame, sample);
                }
            }
        },
        move |error| {
            // Nothing listens once the app let go of the stream.
            let _ = report.send(error);
        },
        None,
    )
}

/// Puts a stereo sample on the channels of one frame: mono gets both sides, more channels than
/// two stay silent.
fn write<T: SizedSample + FromSample<f32>>(frame: &mut [T], [left, right]: [f32; 2]) {
    match frame {
        [mono] => *mono = T::from_sample((left + right) * 0.5),
        [first, second, rest @ ..] => {
            *first = T::from_sample(left);
            *second = T::from_sample(right);
            rest.fill(T::EQUILIBRIUM);
        }
        [] => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tabslinger_core::{OpenDocument, sample_song};
    use tabslinger_sound::{Command, Playback, PlaybackSource, Speed};

    /// macOS names the process for which an output stream holds off idle sleep.
    fn holds_sleep() -> bool {
        let listed = std::process::Command::new("pmset")
            .args(["-g", "assertions"])
            .output()
            .expect("pmset");
        let own = format!("Created for PID: {}", std::process::id());
        String::from_utf8_lossy(&listed.stdout).contains(&own)
    }

    #[test]
    #[ignore = "opens the real output device, at volume zero"]
    fn the_device_plays_the_engine_again_after_a_rest() {
        let open = OpenDocument::new(sample_song());
        let song = open.document().song();
        let (mut remote, rate, mut speakers) = Speakers::open().expect("an output device");
        remote.send(Command::Volume(0));
        remote.send(Command::Load(Playback::new(
            PlaybackSource {
                song,
                document: 1,
                tracks: (0..1).filter_map(|i| open.document().track_id(i)).collect(),
                bars: (0..8).filter_map(|i| open.document().bar_id(i)).collect(),
                speed: Speed::default(),
                range: None,
                seed: 0,
            },
            rate,
        )));
        remote.send(Command::Play {
            from: 0.0,
            count_in: false,
        });
        std::thread::sleep(std::time::Duration::from_secs(1));
        let seconds = remote.status().frame as f64 / f64::from(rate);
        println!("{rate} Hz, {seconds:.3} s after 1 s");
        assert!(seconds > 0.7);
        println!("latency {:?}", speakers.latency());

        speakers.rest();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let rested = remote.status().frame;
        println!("holds sleep while resting: {}", holds_sleep());
        std::thread::sleep(std::time::Duration::from_secs(1));
        assert_eq!(remote.status().frame, rested);
        speakers.wake();
        std::thread::sleep(std::time::Duration::from_secs(1));
        println!("holds sleep while awake: {}", holds_sleep());
        assert!(remote.status().frame > rested);
        assert_eq!(speakers.failure(), None);
    }
}
