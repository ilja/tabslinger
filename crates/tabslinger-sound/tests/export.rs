//! What an exported file holds.

use tabslinger_core::{Fraction, sample_song};
use tabslinger_sound::{
    BitDepth, Export, ExportSource, SongPos, WAV_HEADER, wav_header, wav_samples,
};

const RATE: u32 = 44_100;

fn render(export: &mut Export) -> Vec<[f32; 2]> {
    let mut block = [[0.0; 2]; 512];
    let mut out = Vec::new();
    loop {
        let frames = export.render(&mut block);
        if frames == 0 {
            return out;
        }
        out.extend_from_slice(&block[..frames]);
    }
}

fn bar(bar: usize) -> SongPos {
    SongPos {
        bar,
        pos: Fraction::ZERO,
    }
}

fn loudest(out: &[[f32; 2]]) -> f32 {
    out.iter().flatten().fold(0.0, |max, x| x.abs().max(max))
}

#[test]
fn an_export_holds_the_music_and_its_ring_and_a_part_only_its_bars() {
    let song = sample_song();
    let source = ExportSource {
        song: &song,
        tracks: None,
        from: SongPos::default(),
        to: None,
        seed: 1,
        sample_rate: RATE,
    };
    let mut export = Export::new(source);
    let whole = render(&mut export);
    let seconds = |out: &[[f32; 2]]| out.len() as f64 / f64::from(RATE);
    // Eight bars of 4/4 at 96 BPM, the last under a fermata, then the ring.
    assert!(seconds(&whole) > 20.0, "{}", seconds(&whole));
    assert_eq!(export.progress(), 1.0);
    let tail = &whole[whole.len() - RATE as usize / 10..];
    assert!(loudest(tail) < 1e-3);

    let second = render(&mut Export::new(ExportSource {
        from: bar(1),
        to: Some(bar(2)),
        ..source
    }));
    assert!(
        (2.5..15.0).contains(&seconds(&second)),
        "{}",
        seconds(&second)
    );
    assert!(loudest(&second[..RATE as usize]) > 0.05);

    let nobody = render(&mut Export::new(ExportSource {
        tracks: Some(&[]),
        ..source
    }));
    assert_eq!(loudest(&nobody), 0.0);
}

#[test]
fn a_muted_track_is_left_out_of_the_mix_but_heard_when_asked_for() {
    let mut song = sample_song();
    song.tracks[0].mix.muted = true;
    let source = ExportSource {
        song: &song,
        tracks: None,
        from: SongPos::default(),
        to: Some(bar(1)),
        seed: 1,
        sample_rate: RATE,
    };
    assert_eq!(loudest(&render(&mut Export::new(source))), 0.0);
    let asked = ExportSource {
        tracks: Some(&[0]),
        ..source
    };
    assert!(loudest(&render(&mut Export::new(asked))) > 0.05);
}

#[test]
fn the_wav_header_and_samples_are_little_endian_pcm() {
    let header = wav_header(BitDepth::TwentyFour, 48_000, 2);
    let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().expect("four"));
    let half = |at: usize| u16::from_le_bytes(header[at..at + 2].try_into().expect("two"));
    assert_eq!(&header[..4], b"RIFF");
    assert_eq!(word(4), 36 + 12);
    assert_eq!(&header[8..16], b"WAVEfmt ");
    assert_eq!((word(16), half(20), half(22)), (16, 1, 2));
    assert_eq!((word(24), word(28)), (48_000, 288_000));
    assert_eq!((half(32), half(34)), (6, 24));
    assert_eq!(&header[36..40], b"data");
    assert_eq!((word(40), header.len()), (12, WAV_HEADER));

    let mut bytes = Vec::new();
    wav_samples(BitDepth::Sixteen, &[[1.0, -2.0]], &mut bytes);
    assert_eq!(bytes, [0xff, 0x7f, 0x01, 0x80]);
    bytes.clear();
    wav_samples(BitDepth::TwentyFour, &[[0.5, 0.0]], &mut bytes);
    assert_eq!(bytes, [0x00, 0x00, 0x40, 0x00, 0x00, 0x00]);
}
