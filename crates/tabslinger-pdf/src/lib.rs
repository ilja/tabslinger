//! A track's score as a PDF: the page the app shows, on sheets of paper. Lines, symbols and
//! text stay what they are, so that the file is sharp at any size and its words can be found.
//! What only helps with editing, such as the cursor and the bar length pills, is left out.

mod fonts;
mod page;
mod sheets;

pub use fonts::BundledFonts;
pub use sheets::Paper;

use krilla::Document;
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use tabslinger_core::Song;

use fonts::Fonts;
use page::PagePainter;
use sheets::Sheets;

/// The PDF of track `track` of `song`. `name` goes in the file's properties and on the pages
/// after the first.
pub fn score_pdf(
    song: &Song,
    track: usize,
    name: &str,
    paper: Paper,
    bundled: BundledFonts,
) -> Result<Vec<u8>, String> {
    let fonts = Fonts::load(bundled)?;
    let sheets = Sheets::lay_out(song, track, paper);
    let mut document = Document::new();
    let mut about = Metadata::new()
        .title(name.to_owned())
        .creator("TabSlinger".to_owned());
    if !song.artist.is_empty() {
        about = about.authors(vec![song.artist.clone()]);
    }
    document.set_metadata(about);
    let (width, height) = paper.points();
    let count = sheets.pages.len();
    for (index, rows) in sheets.pages.iter().enumerate() {
        let settings = PageSettings::from_wh(width, height).ok_or("the paper has no size")?;
        let mut page = document.start_page_with(settings);
        let mut painter = PagePainter::new(page.surface(), &fonts);
        if index == 0 {
            painter.header(song, track, &sheets);
        }
        for row in rows {
            painter.system(&sheets.layout.systems[row.system], row);
        }
        if count > 1 {
            painter.footer(paper, name, index + 1, count);
        }
        painter.finish();
        page.finish();
    }
    document.finish().map_err(|error| format!("{error:?}"))
}

#[cfg(test)]
mod tests {
    use tabslinger_core::long_sample_song;

    use super::*;

    #[test]
    fn the_file_has_every_page_and_only_the_characters_it_uses() {
        let bundled = BundledFonts {
            music: include_bytes!("../../tabslinger-ui/fonts/Bravura.otf"),
            mono: include_bytes!("../../tabslinger-ui/fonts/IBMPlexMono-Regular.ttf"),
            sans: include_bytes!("../../tabslinger-ui/fonts/Inter-Regular.ttf"),
            sans_bold: include_bytes!("../../tabslinger-ui/fonts/Inter-SemiBold.ttf"),
        };
        let song = long_sample_song(60);
        let pages = Sheets::lay_out(&song, 0, Paper::A4).pages.len();
        let pdf = score_pdf(&song, 0, "Long", Paper::A4, bundled).expect("a PDF");
        let has = |wanted: &str| {
            let wanted = wanted.as_bytes();
            pdf.windows(wanted.len()).any(|part| part == wanted)
        };
        assert!(has(&format!("/Type/Pages/Count {pages}/")));
        assert!(has("+Bravura") && has("+Inter-SemiBold"));
        assert!(pdf.len() < 300_000, "{}", pdf.len());
    }
}
