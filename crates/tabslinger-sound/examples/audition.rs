//! Renders WAV files for listening, and times the instrument.
//!
//! `cargo run --release -p tabslinger-sound --example audition -- <out-dir> [<events-dir> [<ref-dir>]]`
//!
//! Each render is also written as raw `f32` pairs. With `<ref-dir>`, an earlier `<out-dir>`, the
//! run fails when a sample differs from it by more than -90 dBFS.
//!
//! `<events-dir>` holds the event files of the sound prototype (`g_song.txt`, `g_chug.txt`,
//! `g_funk.txt`, one `seconds string kind value velocity mute` line per event).

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use tabslinger_core::{sample_song, technique_song};
use tabslinger_sound::{
    AmpSound, Event, EventKind, Harmonic, MixTrack, Mixer, Pick, PickStyle, ScheduleOptions,
    TrackEvents, schedule,
};

const RATE: u32 = 44_100;

fn picked(pitch: f64, velocity: f64, mute: f64) -> Pick {
    Pick {
        pitch,
        velocity,
        mute,
        style: PickStyle::Pick,
        dead: false,
        harmonic: None,
    }
}

/// The prototype's event file as instrument events.
fn prototype_events(text: &str) -> Result<TrackEvents, Box<dyn Error>> {
    let mut sounding = [f64::NAN; 6];
    let mut track = TrackEvents::default();
    for line in text.lines() {
        let fields: Vec<&str> = line.split(' ').collect();
        let [at, string, kind, value, velocity, mute] = fields[..] else {
            return Err(format!("not an event: {line}").into());
        };
        let (at, string): (f64, usize) = (at.parse()?, string.parse()?);
        let value: f64 = value.parse()?;
        let velocity = velocity.parse::<f64>()? / 127.0;
        let kind = match kind {
            "pick" => {
                sounding[string] = value;
                EventKind::Pick(picked(value, velocity, mute.parse()?))
            }
            "ham" => {
                sounding[string] = value;
                EventKind::Hammer {
                    pitch: value,
                    velocity,
                }
            }
            // A note another one has taken over is not let go.
            "off" if (sounding[string] - value).abs() < 0.01 => EventKind::Release,
            "off" => continue,
            _ => EventKind::Bend {
                semitones: value,
                over: 0.0,
            },
        };
        track.events.push(Event { at, string, kind });
        track.end = at;
    }
    Ok(track)
}

/// One note of the demo: it starts, rings for `length` seconds and is let go.
fn note(track: &mut TrackEvents, at: f64, length: f64, string: usize, pick: Pick) {
    track.events.push(Event {
        at,
        string,
        kind: EventKind::Pick(pick),
    });
    track.events.push(Event {
        at: at + length,
        string,
        kind: EventKind::Release,
    });
    track.end = track.end.max(at + length);
}

fn styled(pitch: f64, style: PickStyle) -> Pick {
    Pick {
        style,
        ..picked(pitch, 0.85, 0.0)
    }
}

fn harmonic(pitch: f64, harmonic: Harmonic) -> Pick {
    Pick {
        harmonic: Some(harmonic),
        ..picked(pitch, 0.85, 0.0)
    }
}

/// Twenty seconds of the sounds the prototype does not have.
fn demo() -> TrackEvents {
    let mut t = TrackEvents::default();
    // Natural harmonics at frets 12, 7 and 5 of the low strings.
    for (at, string, open, node) in [
        (0.0, 5, 40.0, 0.5),
        (0.6, 4, 45.0, 2.0 / 3.0),
        (1.2, 3, 50.0, 0.75),
    ] {
        note(
            &mut t,
            at,
            1.4,
            string,
            harmonic(open, Harmonic::Touched { node }),
        );
    }
    // Pinch, then semi harmonics.
    note(&mut t, 2.8, 0.9, 3, harmonic(55.0, Harmonic::Pinch));
    note(&mut t, 3.8, 0.9, 3, harmonic(53.0, Harmonic::Pinch));
    note(&mut t, 4.8, 0.8, 4, harmonic(50.0, Harmonic::Semi));
    // Tapping: tap, pull off, hammer on.
    for bar in 0..6 {
        let at = 5.8 + f64::from(bar) * 0.42;
        note(&mut t, at, 0.4, 1, styled(76.0, PickStyle::Tap));
        for (step, pitch) in [(0.14, 64.0), (0.28, 67.0)] {
            t.events.push(Event {
                at: at + step,
                string: 1,
                kind: EventKind::Hammer {
                    pitch,
                    velocity: 0.8,
                },
            });
        }
    }
    // Slap and pop.
    for beat in 0..4 {
        let at = 8.6 + f64::from(beat) * 0.55;
        note(&mut t, at, 0.2, 5, styled(40.0, PickStyle::Slap));
        note(&mut t, at + 0.22, 0.12, 3, styled(52.0, PickStyle::Pop));
        let dead = Pick {
            dead: true,
            ..styled(40.0, PickStyle::Slap)
        };
        note(&mut t, at + 0.38, 0.08, 5, dead);
    }
    // Feedback: a held note swells into its overtone, then bends.
    note(&mut t, 11.2, 4.0, 4, harmonic(52.0, Harmonic::Feedback));
    note(&mut t, 15.4, 4.0, 2, harmonic(62.0, Harmonic::Feedback));
    for (at, semitones) in [(17.0, 2.0), (18.2, 0.0)] {
        t.events.push(Event {
            at,
            string: 2,
            kind: EventKind::Bend {
                semitones,
                over: 0.4,
            },
        });
    }
    t.events.sort_by(|a, b| a.at.total_cmp(&b.at));
    t
}

fn track(events: &TrackEvents, sound: AmpSound, double_take: bool) -> MixTrack<'_> {
    MixTrack {
        events,
        sound,
        double_take,
        volume: 80,
        mute: false,
        solo: false,
    }
}

fn render(tracks: &[MixTrack<'_>], seconds: f64) -> Vec<[f32; 2]> {
    let mut mixer = Mixer::new(tracks, 1, RATE);
    let mut out = vec![[0.0; 2]; (seconds * f64::from(RATE)) as usize];
    for block in out.chunks_mut(512) {
        mixer.render(block);
    }
    out
}

fn write_wav(path: &Path, frames: &[[f32; 2]]) -> std::io::Result<()> {
    let data = u32::try_from(frames.len() * 4).unwrap_or(u32::MAX);
    let mut bytes = Vec::with_capacity(frames.len() * 4 + 44);
    bytes.extend(b"RIFF");
    bytes.extend((36 + data).to_le_bytes());
    bytes.extend(b"WAVEfmt ");
    // PCM, two channels, 16 bit.
    bytes.extend(16u32.to_le_bytes());
    bytes.extend(1u16.to_le_bytes());
    bytes.extend(2u16.to_le_bytes());
    bytes.extend(RATE.to_le_bytes());
    bytes.extend((RATE * 4).to_le_bytes());
    bytes.extend(4u16.to_le_bytes());
    bytes.extend(16u16.to_le_bytes());
    bytes.extend(b"data");
    bytes.extend(data.to_le_bytes());
    for sample in frames.iter().flatten() {
        bytes.extend(((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    fs::write(path, bytes)
}

/// The largest sample an optimisation may move, -90 dB of full scale.
const TOLERANCE: f64 = 3.16e-5;

struct Review<'a> {
    out: &'a Path,
    reference: Option<&'a Path>,
    worst: f64,
}

impl Review<'_> {
    fn save(&mut self, name: &str, frames: &[[f32; 2]]) -> Result<(), Box<dyn Error>> {
        write_wav(&self.out.join(format!("{name}.wav")), frames)?;
        let raw: Vec<u8> = frames
            .iter()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect();
        fs::write(self.out.join(format!("{name}.f32")), &raw)?;
        let Some(reference) = self.reference else {
            return Ok(());
        };
        let before = fs::read(reference.join(format!("{name}.f32")))?;
        if before.len() != raw.len() {
            return Err(format!("{name}: the length changed").into());
        }
        let sample = |bytes: &[u8; 4]| f64::from(f32::from_le_bytes(*bytes));
        let moved = before
            .as_chunks()
            .0
            .iter()
            .zip(raw.as_chunks().0)
            .map(|(a, b)| (sample(a) - sample(b)).abs())
            // A sample that is not a number counts as the largest change.
            .fold(0.0, |most, apart| {
                if apart.is_nan() {
                    f64::INFINITY
                } else {
                    f64::max(most, apart)
                }
            });
        println!("{name}: differs by {:.1} dBFS", 20.0 * moved.log10());
        self.worst = self.worst.max(moved);
        Ok(())
    }

    fn verdict(&self) -> Result<(), Box<dyn Error>> {
        if self.worst > TOLERANCE {
            return Err("the sound changed".into());
        }
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("pass an output directory")?;
    let out = Path::new(&out);
    fs::create_dir_all(out)?;

    let events = args.next().map(PathBuf::from);
    let reference = args.next().map(PathBuf::from);
    let mut review = Review {
        out,
        reference: reference.as_deref(),
        worst: 0.0,
    };

    let demo = demo();
    for (name, sound) in [
        ("clean", AmpSound::Clean),
        ("distorted", AmpSound::Distorted),
    ] {
        let frames = render(&[track(&demo, sound, false)], 20.0);
        review.save(&format!("5-demo-{name}"), &frames)?;
    }

    for (name, song) in [("sample", sample_song()), ("technique", technique_song())] {
        let events = schedule(&song, 0, &ScheduleOptions::default());
        for (sound, amp) in [
            ("clean", AmpSound::Clean),
            ("distorted", AmpSound::Distorted),
        ] {
            let frames = render(&[track(&events, amp, false)], events.end + 2.0);
            review.save(&format!("6-{name}-{sound}"), &frames)?;
        }
    }
    let Some(events) = events else {
        return review.verdict();
    };
    let read = |name: &str| -> Result<TrackEvents, Box<dyn Error>> {
        prototype_events(&fs::read_to_string(events.join(name))?)
    };
    let (song, chug, funk) = (
        read("g_song.txt")?,
        read("g_chug.txt")?,
        read("g_funk.txt")?,
    );
    for (name, events, sound, double_take, seconds) in [
        ("1-night-signal-clean", &song, AmpSound::Clean, false, 21.5),
        (
            "2-night-signal-distorted",
            &song,
            AmpSound::Distorted,
            false,
            21.5,
        ),
        (
            "3-palm-mute-riff-distorted",
            &chug,
            AmpSound::Distorted,
            true,
            10.5,
        ),
        ("4-clean-palm-mute", &funk, AmpSound::Clean, false, 7.5),
    ] {
        let frames = render(&[track(events, sound, double_take)], seconds);
        review.save(name, &frames)?;
    }

    let mix = [
        track(&song, AmpSound::Clean, false),
        track(&chug, AmpSound::Distorted, true),
        track(&funk, AmpSound::Clean, true),
        track(&song, AmpSound::Distorted, false),
    ];
    review.save("7-mix", &render(&mix, 21.5))?;

    for (name, double_take) in [("4 tracks", false), ("4 tracks, all double take", true)] {
        let tracks = [
            track(&song, AmpSound::Clean, double_take),
            track(&song, AmpSound::Distorted, double_take),
            track(&chug, AmpSound::Distorted, double_take),
            track(&funk, AmpSound::Clean, double_take),
        ];
        let started = Instant::now();
        let frames = render(&tracks, 21.5);
        let took = started.elapsed().as_secs_f64();
        println!(
            "{name}: {:.1} times faster than real time ({took:.2} s for {:.1} s)",
            21.5 / took,
            frames.len() as f64 / f64::from(RATE)
        );
    }
    review.verdict()
}
