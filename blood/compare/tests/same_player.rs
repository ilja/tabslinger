//! The Blood engine does what the Rust one does, sample by sample, whatever it is told, and never
//! takes memory for it.

#[path = "../../oracle/src/random_song.rs"]
mod random_song;

use blood_compare::{BloodPlayer, BloodSong, Range, Simple};
use random_song::random_song;
use tabslinger_core::{
    BarId, Document, Fraction, MAX_TEMPO, Song, TrackId, TrackSound, Volume, decode_song,
    long_sample_song, new_document_song, sample_song, technique_song,
};
use tabslinger_sound::{
    AmpSound, Command, Engine, Pick, Playback, PlaybackSource, PreviewGuitars, Remote, SongPos,
    Speed, link,
};

const TOLERANCE: f32 = 1e-6;
const RUNS: u64 = 200;
const STEPS: usize = 60;
const NAMES: usize = 512;

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    fn share(&mut self) -> f64 {
        self.below(1 << 30) as f64 / f64::from(1 << 30)
    }
}

/// Ids for tracks and bars by number, as an open document gives them.
struct Names(Document);

impl Names {
    fn new() -> Self {
        let mut song = new_document_song();
        song.bars = vec![song.bars[0].clone(); NAMES];
        song.tracks[0].bars = vec![song.tracks[0].bars[0].clone(); NAMES];
        song.tracks = vec![song.tracks[0].clone(); 32];
        Self(Document::new(song))
    }

    fn tracks(&self, numbers: &[u64]) -> Vec<TrackId> {
        let ids = numbers.iter().map(|&n| self.0.track_id(n as usize));
        ids.map(|id| id.expect("a track")).collect()
    }

    fn bars(&self, numbers: &[u64]) -> Vec<BarId> {
        let ids = numbers.iter().map(|&n| self.0.bar_id(n as usize));
        ids.map(|id| id.expect("a bar")).collect()
    }
}

/// A song that is edited while it plays, with the numbers of its tracks and bars.
struct Edited {
    song: Song,
    document: u64,
    tracks: Vec<u64>,
    bars: Vec<u64>,
    next_bar: u64,
}

impl Edited {
    fn new(random: &mut Random, document: u64) -> Self {
        let mut song = match random.below(5) {
            0 => sample_song(),
            1 => technique_song(),
            2 => long_sample_song(5),
            _ => {
                let seed = random.next() % 5_000;
                decode_song(&random_song(seed).to_string()).expect("a song")
            }
        };
        song.bars.truncate(8);
        for track in &mut song.tracks {
            track.bars.truncate(8);
        }
        if random.chance(20) {
            song.tracks.extend(song.tracks.clone());
        }
        let bars = song.bars.len() as u64;
        Self {
            document,
            tracks: (0..song.tracks.len() as u64).collect(),
            bars: (0..bars).collect(),
            next_bar: bars,
            song,
        }
    }

    fn edit(&mut self, random: &mut Random) {
        let track = random.below(self.song.tracks.len());
        let bar = random.below(self.song.bars.len());
        match random.below(12) {
            0 => self.song.bars[bar].tempo_bpm = 40 + random.below(200) as u16,
            1 if self.song.bars.len() > 1 => {
                self.song.bars.remove(bar);
                self.bars.remove(bar);
                for track in &mut self.song.tracks {
                    track.bars.remove(bar);
                }
            }
            2 if self.next_bar < NAMES as u64 => {
                let copied = self.song.bars[bar].clone();
                self.song.bars.insert(bar, copied);
                self.bars.insert(bar, self.next_bar);
                self.next_bar += 1;
                for track in &mut self.song.tracks {
                    let copied = track.bars[random.below(track.bars.len())].clone();
                    track.bars.insert(bar, copied);
                }
            }
            3 => {
                let mix = &mut self.song.tracks[track].mix;
                mix.muted = !mix.muted;
            }
            4 => {
                let mix = &mut self.song.tracks[track].mix;
                mix.solo = !mix.solo;
            }
            5 => {
                let mix = &mut self.song.tracks[track].mix;
                mix.double_take = !mix.double_take;
            }
            6 => {
                let volume = Volume::new(random.below(101) as u8).expect("a volume");
                self.song.tracks[track].mix.volume = volume;
            }
            7 => {
                let mix = &mut self.song.tracks[track].mix;
                mix.sound = match mix.sound {
                    TrackSound::Clean => TrackSound::Distorted,
                    TrackSound::Distorted => TrackSound::Clean,
                };
            }
            8 if self.song.tracks.len() > 1 => {
                self.song.tracks.swap(0, track);
                self.tracks.swap(0, track);
            }
            9 => {
                for voice in &mut self.song.tracks[track].bars[bar].voices {
                    voice.beats.clear();
                }
            }
            10 => self.song.bars[bar].tempo_bpm = MAX_TEMPO,
            _ => {
                let from = random.below(self.song.bars.len());
                let copied = self.song.tracks[track].bars[from].clone();
                self.song.tracks[track].bars[bar] = copied;
            }
        }
    }
}

/// The two engines side by side: everything told to one is told to the other.
struct Both {
    remote: Remote,
    engine: Engine,
    blood: BloodPlayer,
    names: Names,
    rate: u32,
    worst: f32,
    loudest: f32,
    said: Vec<String>,
}

impl Both {
    fn new(rate: u32) -> Self {
        let (remote, engine) = link(rate);
        Self {
            remote,
            engine,
            blood: BloodPlayer::new(rate),
            names: Names::new(),
            rate,
            worst: 0.0,
            loudest: 0.0,
            said: Vec::new(),
        }
    }

    fn send(&mut self, command: Simple) {
        self.said.push(format!("{command:?}"));
        self.remote.send(match command {
            Simple::Play { from, count_in } => Command::Play { from, count_in },
            Simple::Resume => Command::Resume,
            Simple::Pause => Command::Pause,
            Simple::Stop => Command::Stop,
            Simple::Seek(seconds) => Command::Seek(seconds),
            Simple::Loop(on) => Command::Loop(on),
            Simple::Metronome(on) => Command::Metronome(on),
            Simple::Volume(volume) => Command::Volume(volume),
            Simple::Listen(sound) => Command::Listen(sound),
        });
        self.blood.send(command);
    }

    fn load(&mut self, edited: &Edited, factor: f64, range: Option<Range>, seed: u64) {
        self.said
            .push(format!("load, speed {factor}, range {range:?}"));
        let source = PlaybackSource {
            song: &edited.song,
            document: edited.document,
            tracks: self.names.tracks(&edited.tracks),
            bars: self.names.bars(&edited.bars),
            speed: Speed::new(factor).expect("a speed"),
            range,
            seed,
        };
        self.remote
            .send(Command::Load(Playback::new(source, self.rate)));
        let song = BloodSong::new(&edited.song);
        let (tracks, bars) = (&edited.tracks, &edited.bars);
        self.blood
            .load(&song, edited.document, tracks, bars, factor, range, seed);
    }

    fn preview(&mut self, fresh: bool, sound: AmpSound, string: usize, pitch: f64) {
        self.said
            .push(format!("preview {fresh} {sound:?} {string}"));
        self.remote.send(Command::Preview {
            guitars: fresh.then(|| Box::new(PreviewGuitars::new(self.rate))),
            sound,
            string,
            pick: Pick {
                pitch,
                velocity: 0.75,
                mute: 0.0,
                style: Default::default(),
                dead: false,
                harmonic: None,
            },
        });
        self.blood.preview(fresh, sound, string as u64, pitch);
    }

    fn render(&mut self, frames: usize) {
        self.said.push(format!("render {frames}"));
        let mut expected = vec![[0.0; 2]; frames];
        let mut actual = expected.clone();
        self.engine.render(&mut expected);
        let taken = self.blood.render(&mut actual);
        assert_eq!(taken, 0, "rendering took memory: {:#?}", self.said);
        for (&a, &b) in expected.as_flattened().iter().zip(actual.as_flattened()) {
            self.worst = self.worst.max((a - b).abs());
            self.loudest = self.loudest.max(a.abs());
        }
        let status = self.remote.status();
        let expected = [status.state as u64, status.serial.into(), status.frame];
        assert_eq!(self.blood.status(), expected, "after {:#?}", self.said);
        assert!(
            self.worst <= TOLERANCE,
            "{} away after {:#?}",
            self.worst,
            self.said
        );
    }
}

fn place(random: &mut Random) -> SongPos {
    SongPos {
        bar: random.below(9),
        pos: Fraction::new(random.below(20) as i64, 16),
    }
}

fn step(both: &mut Both, edited: &mut Edited, random: &mut Random) {
    let total = both.remote.newest().map_or(1.0, |newest| newest.total());
    let time = total * random.share() * 1.05;
    match random.below(16) {
        0..=2 => both.send(Simple::Play {
            from: time,
            count_in: random.chance(30),
        }),
        3 => both.send(Simple::Pause),
        4 => both.send(Simple::Resume),
        5 if random.chance(50) => both.send(Simple::Stop),
        6 => both.send(Simple::Seek(time)),
        7 => both.send(Simple::Loop(random.chance(70))),
        8 => both.send(Simple::Metronome(random.chance(60))),
        9 => both.send(Simple::Volume(random.below(120) as u8)),
        10 => {
            let sounds = [None, Some(AmpSound::Clean), Some(AmpSound::Distorted)];
            both.send(Simple::Listen(sounds[random.below(3)]));
        }
        11 => {
            let sound = [AmpSound::Clean, AmpSound::Distorted][random.below(2)];
            let pitch = 40.0 + random.below(40) as f64;
            both.preview(random.chance(50), sound, random.below(7), pitch);
        }
        _ => {
            if random.chance(8) {
                *edited = Edited::new(random, edited.document + 1);
            } else {
                edited.edit(random);
            }
            let speed = [1.0, 1.0, 1.0, 0.5, 1.6, 4.0][random.below(6)];
            let range = random
                .chance(40)
                .then(|| (place(random), random.chance(70).then(|| place(random))));
            both.load(edited, speed, range, random.next());
        }
    }
}

#[test]
fn random_commands_give_the_same_samples() {
    let mut worst: f32 = 0.0;
    let mut loud = 0;
    for run in 0..RUNS {
        let random = &mut Random(run);
        let rate = [44_100, 48_000, 96_000, 22_050][random.below(4)];
        let mut both = Both::new(rate);
        let mut edited = Edited::new(random, 1);
        both.load(&edited, 1.0, None, run);
        both.send(Simple::Play {
            from: 0.0,
            count_in: false,
        });
        for _ in 0..STEPS {
            // Several commands can arrive at once.
            for _ in 0..random.below(4) {
                step(&mut both, &mut edited, random);
            }
            let frames = [0, 1, 64, 441, 512, 4096, 20_000][random.below(7)];
            both.render(frames);
        }
        worst = worst.max(both.worst);
        loud += usize::from(both.loudest > 0.01);
    }
    println!("{RUNS} runs, {loud} of them loud, worst {worst:e}");
    assert!(loud * 10 > RUNS as usize * 9);
}
