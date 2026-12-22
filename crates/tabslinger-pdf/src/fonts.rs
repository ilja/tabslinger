//! The faces of the page, and text shaped in them. A character that a face lacks is set in the
//! next one that has it.

use std::cell::OnceCell;
use std::ops::Range;

use krilla::Data;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use rustybuzz::{Direction, UnicodeBuffer};
use tabslinger_engrave::{HeaderRole, TextRole};
use unicode_bidi::BidiInfo;

/// The page's serif on a Mac: its faces in this file are roman, bold, italic and bold italic.
/// Its licence bits allow a PDF to carry it.
const SERIF_FILE: &str = "/System/Library/Fonts/Supplemental/Iowan Old Style.ttc";
/// For scripts that no other face has.
const LAST_FILE: &str = "/System/Library/Fonts/Supplemental/Arial Unicode.ttf";

/// The font files inside the app.
#[derive(Clone, Copy)]
pub struct BundledFonts {
    pub music: &'static [u8],
    pub mono: &'static [u8],
    pub sans: &'static [u8],
    pub sans_bold: &'static [u8],
}

/// A face of the page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Style {
    Music,
    Mono,
    Sans,
    SansBold,
    Serif,
    SerifBold,
    SerifItalic,
    SerifBoldItalic,
}

impl From<TextRole> for Style {
    fn from(role: TextRole) -> Self {
        match role {
            TextRole::Fret | TextRole::SectionLetter | TextRole::Label => Self::SansBold,
            TextRole::BarNumber => Self::Mono,
            TextRole::SectionName | TextRole::Italic => Self::SerifItalic,
            TextRole::Tempo => Self::Serif,
            TextRole::Chord => Self::SerifBold,
            TextRole::BoldItalic => Self::SerifBoldItalic,
        }
    }
}

impl From<HeaderRole> for Style {
    fn from(role: HeaderRole) -> Self {
        match role {
            HeaderRole::Title | HeaderRole::Value => Self::SerifBold,
            HeaderRole::Subtitle => Self::SerifItalic,
            HeaderRole::Label => Self::SansBold,
        }
    }
}

struct Face {
    font: Font,
    data: Data,
    index: u32,
}

impl Face {
    fn new(data: Data, index: u32) -> Option<Self> {
        let font = Font::new(data.clone(), index)?;
        rustybuzz::Face::from_slice(data.as_ref(), index)?;
        Some(Self { font, data, index })
    }

    fn shaper(&self) -> rustybuzz::Face<'_> {
        rustybuzz::Face::from_slice(self.data.as_ref(), self.index).expect("read when loaded")
    }

    fn has(&self, character: char) -> bool {
        self.shaper().glyph_index(character).is_some()
    }

    fn shape(&self, text: &str, direction: Direction) -> Vec<KrillaGlyph> {
        let shaper = self.shaper();
        let em = shaper.units_per_em() as f32;
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.set_direction(direction);
        let shaped = rustybuzz::shape(&shaper, &[], buffer);
        let (infos, places) = (shaped.glyph_infos(), shaped.glyph_positions());
        // A glyph stands for the text up to the next cluster, whichever way the text runs.
        let end = |start: usize| {
            let later = infos.iter().map(|info| info.cluster as usize);
            later
                .filter(|&other| other > start)
                .min()
                .unwrap_or(text.len())
        };
        let glyph = |(info, place): (&rustybuzz::GlyphInfo, &rustybuzz::GlyphPosition)| {
            let start = info.cluster as usize;
            KrillaGlyph::new(
                GlyphId::new(info.glyph_id),
                place.x_advance as f32 / em,
                place.x_offset as f32 / em,
                place.y_offset as f32 / em,
                place.y_advance as f32 / em,
                start..end(start),
                None,
            )
        };
        infos.iter().zip(places).map(glyph).collect()
    }
}

/// A piece of text in one face. Its advance is for a font size of 1.
pub(crate) struct Run {
    pub font: Font,
    pub text: String,
    pub glyphs: Vec<KrillaGlyph>,
}

impl Run {
    fn advance(&self) -> f32 {
        self.glyphs.iter().map(|glyph| glyph.x_advance).sum()
    }
}

/// How far `runs` reach at font size 1.
pub(crate) fn advance(runs: &[Run]) -> f32 {
    runs.iter().map(Run::advance).sum()
}

pub(crate) struct Fonts {
    music: Face,
    mono: Face,
    sans: Face,
    sans_bold: Face,
    /// Roman, bold, italic and bold italic; None where the sans stands in for it, as it does
    /// on screen.
    serif: Option<[Face; 4]>,
    last: OnceCell<Option<Face>>,
}

impl Fonts {
    pub fn load(bundled: BundledFonts) -> Result<Self, String> {
        let face = |bytes: &'static [u8]| {
            Face::new(bytes.to_vec().into(), 0).ok_or("a font of the app cannot be read")
        };
        Ok(Self {
            music: face(bundled.music)?,
            mono: face(bundled.mono)?,
            sans: face(bundled.sans)?,
            sans_bold: face(bundled.sans_bold)?,
            serif: serif(),
            last: OnceCell::new(),
        })
    }

    fn face(&self, style: Style) -> &Face {
        let serif = |index: usize, stand_in| {
            let faces = self.serif.as_ref();
            faces.map_or(stand_in, |faces| &faces[index])
        };
        match style {
            Style::Music => &self.music,
            Style::Mono => &self.mono,
            Style::Sans => &self.sans,
            Style::SansBold => &self.sans_bold,
            Style::Serif => serif(0, &self.sans),
            Style::SerifBold => serif(1, &self.sans_bold),
            Style::SerifItalic => serif(2, &self.sans),
            Style::SerifBoldItalic => serif(3, &self.sans_bold),
        }
    }

    /// The face for `character` in text of `style`.
    fn face_for(&self, style: Style, character: char) -> &Face {
        let own = self.face(style);
        if own.has(character) {
            return own;
        }
        let bold = matches!(
            style,
            Style::SansBold | Style::SerifBold | Style::SerifBoldItalic
        );
        let sans = if bold { &self.sans_bold } else { &self.sans };
        if sans.has(character) {
            return sans;
        }
        let last = self.last.get_or_init(|| {
            let bytes = std::fs::read(LAST_FILE).ok()?;
            Face::new(bytes.into(), 0)
        });
        let last = last.as_ref().filter(|face| face.has(character));
        last.unwrap_or(own)
    }

    /// `text` as one line in the faces that have its characters: its runs from left to right,
    /// also where it is read from right to left.
    pub fn shape(&self, style: Style, text: &str) -> Vec<Run> {
        let text = text.replace(char::is_control, " ");
        let bidi = BidiInfo::new(&text, None);
        let Some(line) = bidi.paragraphs.first() else {
            return Vec::new();
        };
        let (levels, parts) = bidi.visual_runs(line, line.range.clone());
        let shaped = parts.into_iter().flat_map(|part| {
            let backwards = levels[part.start].is_rtl();
            self.shape_part(style, &text[part], backwards)
        });
        shaped.collect()
    }

    /// The runs of a text that is read in one direction, from left to right.
    fn shape_part(&self, style: Style, text: &str, backwards: bool) -> Vec<Run> {
        let mut pieces: Vec<(&Face, Range<usize>)> = Vec::new();
        for (at, character) in text.char_indices() {
            let end = at + character.len_utf8();
            let face = self.face_for(style, character);
            match pieces.last_mut() {
                Some((before, range)) if std::ptr::eq(*before, face) => range.end = end,
                _ => pieces.push((face, at..end)),
            }
        }
        let direction = if backwards {
            pieces.reverse();
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        };
        let run = |(face, range): (&Face, Range<usize>)| Run {
            font: face.font.clone(),
            glyphs: face.shape(&text[range.clone()], direction),
            text: text[range].to_owned(),
        };
        pieces.into_iter().map(run).collect()
    }

    /// `text` shaped to fit `room` at font size 1, ending in an ellipsis when it is longer.
    pub fn shape_within(&self, style: Style, text: &str, room: f32) -> Vec<Run> {
        let whole = self.shape(style, text);
        if advance(&whole) <= room {
            return whole;
        }
        let cuts = text.char_indices().rev().map(|(at, _)| &text[..at]);
        cuts.map(|start| self.shape(style, &format!("{}…", start.trim_end())))
            .find(|runs| advance(runs) <= room)
            .unwrap_or_default()
    }
}

fn serif() -> Option<[Face; 4]> {
    let data: Data = std::fs::read(SERIF_FILE).ok()?.into();
    let [roman, bold, italic, bold_italic] =
        [0, 1, 2, 3].map(|index| Face::new(data.clone(), index));
    Some([roman?, bold?, italic?, bold_italic?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fonts() -> Fonts {
        let fonts = Fonts::load(BundledFonts {
            music: include_bytes!("../../tabslinger-ui/fonts/Bravura.otf"),
            mono: include_bytes!("../../tabslinger-ui/fonts/IBMPlexMono-Regular.ttf"),
            sans: include_bytes!("../../tabslinger-ui/fonts/Inter-Regular.ttf"),
            sans_bold: include_bytes!("../../tabslinger-ui/fonts/Inter-SemiBold.ttf"),
        });
        fonts.expect("the bundled fonts")
    }

    fn words(runs: &[Run]) -> String {
        runs.iter().map(|run| &*run.text).collect()
    }

    #[test]
    fn a_long_text_is_cut_to_its_room() {
        let fonts = fonts();
        let title = "Night Signal and the Very Long Road Home";
        let whole = fonts.shape(Style::SerifBold, title);
        assert_eq!(words(&whole), title);
        let room = advance(&whole) / 2.0;
        let cut = fonts.shape_within(Style::SerifBold, title, room);
        assert!(advance(&cut) <= room);
        assert!(words(&cut).starts_with("Night Signal") && words(&cut).ends_with('…'));
        assert!(fonts.shape_within(Style::Sans, title, 0.0).is_empty());
    }

    #[test]
    fn words_read_from_the_right_start_on_the_right() {
        let fonts = fonts();
        let order = |text: &str| {
            let runs = fonts.shape(Style::Sans, text);
            let words = runs.iter().map(|run| run.text.trim().to_owned());
            words
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join("|")
        };
        let hebrew = order("אבג 123");
        assert!(
            hebrew.starts_with("123") && hebrew.ends_with("אבג"),
            "{hebrew}"
        );
        assert_eq!(order("Riff 123"), "Riff 123");
        assert_eq!(order("Lead\tone\n"), "Lead one");
    }

    #[test]
    fn a_character_the_face_lacks_comes_from_another_one() {
        let fonts = fonts();
        // The music font has no letters.
        let runs = fonts.shape(Style::Music, "\u{E050}A");
        let pieces: Vec<&str> = runs.iter().map(|run| &*run.text).collect();
        assert_eq!(pieces, ["\u{E050}", "A"]);
        let glyphs = runs.iter().flat_map(|run| &run.glyphs);
        assert!(glyphs.into_iter().all(|glyph| glyph.glyph_id.to_u32() != 0));
    }
}
