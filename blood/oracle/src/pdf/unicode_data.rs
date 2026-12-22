//! The character data that `blood/pdf` needs, from the tables of the Rust crates.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::{fs, io};

use unicode_bidi::{BidiClass, BidiDataSource, HardcodedBidiData};
use unicode_normalization::char::{compose, decompose_canonical};
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

/// The classes in the order of `BidiClass` in `bidi.blood`.
const BIDI_CLASSES: [BidiClass; 23] = [
    BidiClass::L,
    BidiClass::R,
    BidiClass::AL,
    BidiClass::EN,
    BidiClass::ES,
    BidiClass::ET,
    BidiClass::AN,
    BidiClass::CS,
    BidiClass::NSM,
    BidiClass::BN,
    BidiClass::B,
    BidiClass::S,
    BidiClass::WS,
    BidiClass::ON,
    BidiClass::LRE,
    BidiClass::LRO,
    BidiClass::RLE,
    BidiClass::RLO,
    BidiClass::PDF,
    BidiClass::LRI,
    BidiClass::RLI,
    BidiClass::FSI,
    BidiClass::PDI,
];

/// The scripts in the order of `Script` in `unicode.blood`, from 1 on.
const SCRIPTS: [Script; 14] = [
    Script::Latin,
    Script::Greek,
    Script::Cyrillic,
    Script::Armenian,
    Script::Hebrew,
    Script::Arabic,
    Script::Georgian,
    Script::Hangul,
    Script::Hiragana,
    Script::Katakana,
    Script::Bopomofo,
    Script::Han,
    Script::Thai,
    Script::Lao,
];
/// A script that is not in the list.
const OTHER_SCRIPT: u32 = 15;

fn characters() -> impl Iterator<Item = char> {
    (0..=0x10_FFFF).filter_map(char::from_u32)
}

/// `start << 8 | value` for each run of characters with the same value.
fn runs(value: impl Fn(char) -> u32) -> Vec<u32> {
    let mut found: Vec<u32> = Vec::new();
    for character in characters() {
        let value = value(character);
        assert!(value < 256);
        if found.last().is_none_or(|last| last & 0xFF != value) {
            found.push(u32::from(character) << 8 | value);
        }
    }
    found
}

fn bidi_class(character: char) -> u32 {
    let class = HardcodedBidiData.bidi_class(character);
    let index = BIDI_CLASSES.iter().position(|&other| other == class);
    index.expect("a class of the list") as u32
}

/// The values of `CharKind` in `unicode.blood`.
fn kind(character: char) -> u32 {
    match character.general_category() {
        GeneralCategory::NonspacingMark => 1,
        GeneralCategory::SpacingMark => 2,
        GeneralCategory::EnclosingMark => 3,
        GeneralCategory::DecimalNumber => 4,
        GeneralCategory::SpaceSeparator => 5,
        GeneralCategory::Format => 6,
        GeneralCategory::LowercaseLetter
        | GeneralCategory::ModifierLetter
        | GeneralCategory::OtherLetter
        | GeneralCategory::TitlecaseLetter
        | GeneralCategory::UppercaseLetter => 7,
        _ => 0,
    }
}

fn script(character: char) -> u32 {
    match character.script() {
        Script::Common | Script::Inherited | Script::Unknown => 0,
        script => {
            let index = SCRIPTS.iter().position(|&other| other == script);
            index.map_or(OTHER_SCRIPT, |index| index as u32 + 1)
        }
    }
}

/// Each character with its two halves, the second 0 where it stands for one other character.
/// Hangul syllables are left out: they are calculated.
fn decompositions() -> Vec<[u32; 3]> {
    let mut whole: BTreeMap<Vec<char>, char> = BTreeMap::new();
    for character in characters().filter(|c| !('\u{AC00}'..='\u{D7A3}').contains(c)) {
        let mut parts = Vec::new();
        decompose_canonical(character, |part| parts.push(part));
        if parts != [character] {
            // The first of those that look the same.
            whole.entry(parts).or_insert(character);
        }
    }
    let mut found = Vec::new();
    for character in characters().filter(|c| !('\u{AC00}'..='\u{D7A3}').contains(c)) {
        let mut parts = Vec::new();
        decompose_canonical(character, |part| parts.push(part));
        if parts == [character] {
            continue;
        }
        let last = parts.pop().expect("a character");
        let halves = match parts[..] {
            [] => [last, '\0'],
            [first] => [first, last],
            _ => {
                let composed = parts[1..].iter().try_fold(parts[0], |a, &b| compose(a, b));
                let first = composed.or_else(|| whole.get(&parts).copied());
                [first.expect("a first half"), last]
            }
        };
        // One that composes to another character, such as the ångström sign, is equal to that.
        let [first, second] = match compose(halves[0], halves[1]) {
            Some(other) if other != character => [other, '\0'],
            _ => halves,
        };
        found.push([character, first, second].map(u32::from));
    }
    found
}

/// Marks that are equal to two others compose as well, which Unicode leaves out.
fn compositions(decompositions: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut found: Vec<[u32; 3]> = decompositions
        .iter()
        .filter_map(|&[whole, a, b]| {
            let halves = [a, b].map(|half| char::from_u32(half).expect("a character"));
            let is_mark = unicode_ccc::get_canonical_combining_class(halves[0]) as u8 != 0;
            let composes = compose(halves[0], halves[1]).is_some() || is_mark;
            (b != 0 && composes).then_some([a, b, whole])
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Opening and closing bracket, and the opening one that stands for both of a pair.
fn brackets() -> Vec<[u32; 3]> {
    let found = characters().filter_map(|c| {
        let bracket = HardcodedBidiData.bidi_matched_opening_bracket(c)?;
        Some([c.into(), bracket.opening.into(), bracket.is_open.into()])
    });
    found.collect()
}

fn mirrors() -> Vec<[u32; 2]> {
    characters()
        .filter_map(|c| Some([c, unicode_bidi_mirroring::get_mirrored(c)?].map(u32::from)))
        .collect()
}

fn table(source: &mut String, about: &str, name: &str, values: &[u32]) {
    write!(
        source,
        "\n/// {about}\nconst {name}: [u32; {}] = [",
        values.len()
    )
    .expect("a string");
    let mut column = usize::MAX;
    for value in values {
        let text = format!("{value:#x},");
        if column > 100 {
            source.push_str("\n    ");
            column = 0;
        } else {
            source.push(' ');
        }
        column += text.len() + 1;
        source.push_str(&text);
    }
    source.push_str("\n]\n");
}

pub fn write(path: &std::path::Path) -> io::Result<()> {
    let decompositions = decompositions();
    let compositions = compositions(&decompositions);
    let mut source = String::from(
        "/// Character data of Unicode 16. Written by `blood/oracle`.\nnamespace pdf\n",
    );
    let runs_about = |what: &str| format!("`start << 8 | {what}` for each run of characters.");
    table(
        &mut source,
        &runs_about("bidi class"),
        "BIDI_CLASS_RUNS",
        &runs(bidi_class),
    );
    table(
        &mut source,
        &runs_about("kind"),
        "CHAR_KIND_RUNS",
        &runs(kind),
    );
    let combining = |c| u32::from(unicode_ccc::get_canonical_combining_class(c) as u8);
    table(
        &mut source,
        &runs_about("canonical combining class"),
        "COMBINING_CLASS_RUNS",
        &runs(combining),
    );
    table(
        &mut source,
        &runs_about("script"),
        "SCRIPT_RUNS",
        &runs(script),
    );
    table(
        &mut source,
        "A bracket, the opening one that stands for its pair, and 1 for an opening one.",
        "BRACKETS",
        &brackets().concat(),
    );
    table(
        &mut source,
        "A character and its mirror image.",
        "MIRRORS",
        &mirrors().concat(),
    );
    table(
        &mut source,
        "Two characters and the one they compose to.",
        "COMPOSITIONS",
        &compositions.concat(),
    );
    table(
        &mut source,
        "A character and the one or two it decomposes to.",
        "DECOMPOSITIONS",
        &decompositions.concat(),
    );
    fs::write(path, source)
}
