//! The constants of the tests of `blood/pdf` and `blood/score-pdf`: small fonts, and what Rust makes with them.

use std::io;

use crate::cases::bidi_texts;
use crate::check_files::hex;
use crate::scores::all_breaks;
use crate::shapes::{Dice, glyphs, visual_runs};
use crate::writer::Golden;

const SANS: &[u8] = include_bytes!("../../fonts/sans.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/mono.ttf");
const MUSIC: &[u8] = include_bytes!("../../fonts/music.otf");
const SHARED: &[u8] = include_bytes!("../../fonts/shared.otf");
const KEYED: &[u8] = include_bytes!("../../fonts/keyed.otf");
const TWO: &[u8] = include_bytes!("../../fonts/two.ttc");

/// Texts of the letters that the small sans has, and of some that it has not.
const TEXTS: [&str; 16] = [
    "Night Signal and the Very Long Road Home",
    "AVATo We LT To. Va,",
    "Riff 123",
    "10:24 (A) -> 1/2 0-4 :-)",
    "1\u{2044}2 34\u{2044}10 1\u{2044}",
    "é ẹ e\u{301} e\u{323}\u{301} e\u{301}\u{323}",
    "x\u{301}\u{323} V\u{301} g\u{323}",
    "man\u{303}ana, \u{301}a",
    "a\u{200B}b\u{AD}c\u{200D}d",
    "a\u{A0}b\u{2009}c\u{2003}d\u{2007}e\u{2008}f\u{202F}g",
    "e\u{34F}\u{301} e\u{301}\u{34F}\u{323}",
    "\u{1EB9}\u{301}",
    "",
    "Q",
    "The Long Night: a Riff…",
    "A\u{FE0F}V",
];

fn base64(bytes: &[u8]) -> Vec<String> {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut letters: Vec<char> = Vec::new();
    for part in bytes.chunks(3) {
        let byte = |i: usize| u32::from(*part.get(i).unwrap_or(&0));
        let word = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            let letter = LETTERS[(word >> (18 - 6 * i) & 63) as usize];
            letters.push(if i <= part.len() { letter.into() } else { '=' });
        }
    }
    letters
        .chunks(120)
        .map(|line| line.iter().collect())
        .collect()
}

/// `font|backwards|text|glyphs`, with the font's place in the list.
fn shapes() -> Vec<String> {
    let mut dice = Dice::new(6);
    let sans: Vec<char> = "AVWTLeoghti.,:->(1/2\u{2044}03\u{301}\u{323}é "
        .chars()
        .collect();
    let mono: Vec<char> = "0123 i\u{307}".chars().collect();
    let drawn: Vec<char> = "abcd ".chars().collect();
    let mut lines = Vec::new();
    for (index, (font, letters)) in [(SANS, sans), (MONO, mono), (SHARED, drawn)]
        .into_iter()
        .enumerate()
    {
        let face = rustybuzz::Face::from_slice(font, 0).expect("a font");
        let of_random = (0..if index == 0 { 90 } else { 12 }).map(|_| dice.text(&letters, 9));
        let mut texts: Vec<String> = of_random.collect();
        if index == 0 {
            texts.extend(TEXTS.map(str::to_owned));
        }
        for (number, text) in texts.iter().enumerate() {
            // Brackets turn around in text read from the right.
            let backwards = number % 5 == 4;
            let glyphs = glyphs(&face, text, backwards);
            lines.push(format!(
                "{index}|{}|{}|{glyphs}",
                u8::from(backwards),
                hex(text)
            ));
        }
    }
    lines
}

fn bidi() -> Vec<String> {
    let texts = bidi_texts(&mut Dice::new(9), 400, 12);
    let line = |text: &String| format!("{}|{}", hex(text), visual_runs(text));
    texts.iter().map(line).collect()
}

pub fn write() -> io::Result<()> {
    let mut fonts = Golden::new("pdf", "Small fonts, in base64. See `blood/oracle/fonts`.");
    fonts.strings("SMALL_SANS", &base64(SANS));
    fonts.strings("SMALL_MONO", &base64(MONO));
    fonts.strings("SMALL_MUSIC", &base64(MUSIC));
    fonts.strings("SMALL_SHARED", &base64(SHARED));
    fonts.strings("SMALL_KEYED", &base64(KEYED));
    fonts.strings("SMALL_TWO", &base64(TWO));
    fonts.save("pdf/golden/fonts_golden_tests.blood")?;

    let mut text = Golden::new("pdf", "Shaped text, and the order of lines.");
    text.strings("GOLDEN_SHAPES", &shapes());
    text.strings("GOLDEN_RUNS", &bidi());
    text.save("pdf/golden/text_golden_tests.blood")?;

    let mut score = Golden::new("score_pdf", "Page breaks, and small fonts in base64.");
    score.strings("GOLDEN_BREAKS", &all_breaks());
    score.strings("SMALL_SANS", &base64(SANS));
    score.strings("SMALL_MUSIC", &base64(MUSIC));
    score.save("score-pdf/golden/score_golden_tests.blood")
}
