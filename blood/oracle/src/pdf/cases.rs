//! The texts that are compared, from titles that people write to letters thrown together.

use crate::shapes::Dice;

/// Titles, facts of a track and signs of a score.
pub const TITLES: [&str; 34] = [
    "Night Signal and the Very Long Road Home",
    "AVATAR To We Ya. Ty, P. LT fi ffi fl office",
    "Riff 123",
    "1 / 12",
    "12/8 1/2 3\u{2044}4 10\u{2044}16",
    "2x4 10x20 0x1F (A) [B] {C} -> <- => <-> --> :-)",
    "a:b 12:30 H@me #1 +4 A-B -A- (-) ¿Qué? ¡OLÉ!",
    "Café déjà vu, naïve façade",
    "Cafe\u{301} de\u{301}ja\u{300} vu, a\u{323}\u{306} o\u{302}\u{301} x\u{301}\u{323} q\u{307}\u{308}",
    "Dvořák – Slavonic Dances, Op. 46",
    "Łódź, Čeština, Ångström, İstanbul",
    "Ελληνικά και άλλα",
    "Подмосковные вечера",
    "Emaj7♯11 F♯m7♭5 B♭",
    "“Quoted” ‘text’ … and—dashes",
    "אבג 123",
    "שלום עולם (2024)",
    "שָׁלוֹם בְּרֵאשִׁית",
    "Song שלום two",
    "مرحبا بالعالم",
    "لا إله ١٢٣",
    "Cafe مرحبا 12",
    "日本語のタイトル",
    "한국어 제목",
    "ภาษาไทย",
    "a\u{AD}b\u{200B}c\u{200D}d\u{200C}e\u{FEFF}f",
    "a\u{2009}b\u{2003}c\u{202F}d\u{2007}e\u{2008}f\u{205F}g\u{00A0}h\u{3000}i",
    "non\u{2011}breaking",
    "\u{301}starts with a mark",
    "👩\u{200D}🎤 👍\u{1F3FD} 🇳🇱🇧🇪",
    "ﬁ ﬂ ½ ¼ № ™ © ®",
    "ŉ ǰ ẖ ΐ \u{212B} \u{2126} \u{1E69}",
    "\u{202E}abc\u{202C} def \u{2067}xyz אב\u{2069}!",
    "\u{E050}\u{E0A4}\u{E262}\u{E4E5}\u{E1D2}",
];

/// Alphabets whose letters the random texts are made of.
pub fn alphabets() -> Vec<Vec<char>> {
    let letters = |text: &str| text.chars().collect::<Vec<char>>();
    let marks = "\u{300}\u{301}\u{302}\u{303}\u{304}\u{306}\u{307}\u{308}\u{30A}\u{30C}\u{323}\u{327}\u{328}\u{331}\u{34F}";
    let ascii: Vec<char> = (' '..='~').collect();
    let latin: Vec<char> = ('\u{A0}'..='\u{24F}').collect();
    let extended: Vec<char> = ('\u{1E00}'..='\u{1EFF}').collect();
    let greek: Vec<char> = ('\u{370}'..='\u{3FF}')
        .filter(|c| c.is_alphabetic())
        .collect();
    let cyrillic: Vec<char> = ('\u{400}'..='\u{4FF}').collect();
    let signs: Vec<char> = ('\u{2010}'..='\u{205F}').collect();
    let arrows: Vec<char> = ('\u{2190}'..='\u{22FF}').collect();
    let hebrew: Vec<char> = ('\u{5D0}'..='\u{5EA}').collect();
    let points: Vec<char> = ('\u{5B0}'..='\u{5BC}')
        .chain(['\u{5BF}', '\u{5C1}', '\u{5C2}'])
        .collect();
    let arabic: Vec<char> = ('\u{620}'..='\u{64A}').collect();
    let music: Vec<char> = ('\u{E000}'..='\u{E3FF}').collect();
    vec![
        ascii.clone(),
        letters("0123456789xX-+:()[]{}<>=/ .@#aAbB|!~*_"),
        [&letters("aeiouyAEIOUnscdltzrgqxm")[..], &letters(marks)].concat(),
        [&latin[..], &extended, &letters(marks)].concat(),
        [&greek[..], &cyrillic, &letters(marks)].concat(),
        [&signs[..], &ascii].concat(),
        [&arrows[..], &ascii].concat(),
        letters("0123456789\u{2044}\u{2044}\u{2044}/ a"),
        hebrew.clone(),
        [&hebrew[..], &points].concat(),
        arabic.clone(),
        [&arabic[..], &letters("ـ لا للا\u{200D}\u{200C}١٢٣")].concat(),
        letters("日本語漢字かなカナガギグゲゴ、。「」한국어제목각갂ㄱㅏ"),
        music,
    ]
}

/// Letters that make the bidirectional rules work: every class is among them.
const BIDI_LETTERS: &str = "abאבגابج123١٢٣+-,.:%$()[]<>{} \t\u{A0}!?\u{301}\u{200B}\u{200E}\u{200F}\u{202A}\u{202B}\u{202C}\u{202D}\u{202E}\u{2066}\u{2067}\u{2068}\u{2069}\u{2028}\u{2329}\u{232A}\u{3008}\u{3009}";

/// Texts for the bidirectional rules, half of them without the controls.
pub fn bidi_texts(dice: &mut Dice, count: usize, longest: usize) -> Vec<String> {
    let all: Vec<char> = BIDI_LETTERS.chars().collect();
    let plain: Vec<char> = all.iter().copied().take(36).collect();
    (0..count)
        .map(|i| dice.text(if i % 2 == 0 { &all } else { &plain }, longest))
        .collect()
}
