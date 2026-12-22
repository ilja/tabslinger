//! What the whole fonts give, for `blood/pdf-check`.

use std::fmt::Write;
use std::path::Path;
use std::{fs, io};

use krilla::text::KrillaGlyph;

use crate::cases::{TITLES, alphabets, bidi_texts};
use crate::fonts::{BundledFonts, Fonts, Run, Style, advance};
use crate::shapes::{Dice, glyphs, visual_runs};

const MUSIC: &[u8] = include_bytes!("../../../../crates/tabslinger-ui/fonts/Bravura.otf");
const MONO: &[u8] =
    include_bytes!("../../../../crates/tabslinger-ui/fonts/IBMPlexMono-Regular.ttf");
const SANS: &[u8] = include_bytes!("../../../../crates/tabslinger-ui/fonts/Inter-Regular.ttf");
const SANS_BOLD: &[u8] =
    include_bytes!("../../../../crates/tabslinger-ui/fonts/Inter-SemiBold.ttf");
const SERIF_FILE: &str = "/System/Library/Fonts/Supplemental/Iowan Old Style.ttc";
const LAST_FILE: &str = "/System/Library/Fonts/Supplemental/Arial Unicode.ttf";

const STYLES: [Style; 8] = [
    Style::Music,
    Style::Mono,
    Style::Sans,
    Style::SansBold,
    Style::Serif,
    Style::SerifBold,
    Style::SerifItalic,
    Style::SerifBoldItalic,
];

pub fn hex(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").expect("a string");
        out
    })
}

fn is_backwards(text: &str) -> bool {
    text.chars()
        .any(|c| matches!(c, '\u{590}'..='\u{5FF}' | '\u{620}'..='\u{64A}'))
}

/// Runs as `advance|text|glyph count` joined, and the sum of all.
fn runs(runs: &[Run]) -> String {
    let run = |run: &Run| {
        let ids = run.glyphs.iter().map(|glyph: &KrillaGlyph| {
            let range = &glyph.text_range;
            let place = [glyph.x_advance, glyph.x_offset, glyph.y_offset].map(f32::to_bits);
            let [advance, x, y] = place;
            format!(
                "{} {advance} {x} {y} {} {}",
                glyph.glyph_id.to_u32(),
                range.start,
                range.end
            )
        });
        format!("{}={}", hex(&run.text), ids.collect::<Vec<_>>().join(";"))
    };
    let all: Vec<String> = runs.iter().map(run).collect();
    format!("{} {}", advance(runs).to_bits(), all.join("/"))
}

pub fn bundled() -> BundledFonts {
    BundledFonts {
        music: MUSIC,
        mono: MONO,
        sans: SANS,
        sans_bold: SANS_BOLD,
    }
}

pub fn write(directory: &Path) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let serif = fs::read(SERIF_FILE)?;
    let last = fs::read(LAST_FILE)?;
    let files: [(&[u8], u32); 9] = [
        (MUSIC, 0),
        (MONO, 0),
        (SANS, 0),
        (SANS_BOLD, 0),
        (&serif, 0),
        (&serif, 1),
        (&serif, 2),
        (&serif, 3),
        (&last, 0),
    ];
    let mut dice = Dice::new(20_261_222);
    let mut texts: Vec<String> = TITLES.map(str::to_owned).into();
    for alphabet in alphabets() {
        texts.extend((0..300).map(|_| dice.text(&alphabet, 12)));
    }

    // font, backwards, text, glyphs.
    let mut out = String::new();
    for (index, (file, face)) in files.iter().enumerate() {
        let face = rustybuzz::Face::from_slice(file, *face).expect("a font");
        for text in &texts {
            let backwards = is_backwards(text);
            let glyphs = glyphs(&face, text, backwards);
            writeln!(
                out,
                "{index}|{}|{}|{glyphs}",
                u8::from(backwards),
                hex(text)
            )
            .expect("a string");
        }
    }
    fs::write(directory.join("glyphs.txt"), out)?;

    let mut out = String::new();
    for text in bidi_texts(&mut dice, 20_000, 14) {
        writeln!(out, "{}|{}", hex(&text), visual_runs(&text)).expect("a string");
    }
    fs::write(directory.join("bidi.txt"), out)?;

    let fonts = Fonts::load(bundled()).map_err(io::Error::other)?;
    let mut out = String::new();
    for (index, style) in STYLES.into_iter().enumerate() {
        for text in TITLES {
            let whole = fonts.shape(style, text);
            let room = advance(&whole) * 0.6;
            let cut = fonts.shape_within(style, text, room);
            let (whole, cut) = (runs(&whole), runs(&cut));
            writeln!(
                out,
                "{index}|{}|{whole}|{}|{cut}",
                hex(text),
                room.to_bits()
            )
            .expect("a string");
        }
    }
    fs::write(directory.join("lines.txt"), out)
}
