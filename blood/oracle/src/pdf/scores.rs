//! The drawing lists of whole scores with their places on paper, and the files that the Rust
//! crate makes of them.

use std::fmt::Write;
use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, io};

use tabslinger_core::{Song, long_sample_song, sample_song, technique_song};
use tabslinger_engrave::{
    Bounds, DrawItem, HeaderItem, HeaderRole, LineRole, Point, Segment, TextRole, header_items,
};

use krilla::Document;
use krilla::page::PageSettings;
use krilla::paint::Fill;

use crate::cases::TITLES;
use crate::check_files::bundled;
use crate::fonts::{Fonts, Style, advance};
use crate::sheets::{Paper, SPACE, Sheets};

fn point(at: Point) -> String {
    format!("{:?}\t{:?}", at.x, at.y)
}

fn bounds(b: Bounds) -> String {
    format!("{}\t{:?}\t{:?}", point(b.at), b.width, b.height)
}

fn polygon(points: &[Point]) -> String {
    let points: Vec<String> = points.iter().map(|&at| point(at)).collect();
    format!("poly\t{}", points.join("\t"))
}

fn text_role(role: TextRole) -> &'static str {
    match role {
        TextRole::Fret => "fret",
        TextRole::BarNumber => "bar",
        TextRole::SectionLetter => "letter",
        TextRole::SectionName => "section",
        TextRole::Tempo => "tempo",
        TextRole::Label => "label",
        TextRole::Italic => "italic",
        TextRole::BoldItalic => "bold-italic",
        TextRole::Chord => "chord",
    }
}

fn line_role(role: LineRole) -> &'static str {
    match role {
        LineRole::String | LineRole::Staff | LineRole::Ledger => "staff",
        LineRole::Barline | LineRole::Repeat | LineRole::Stem => "ink",
    }
}

fn item(item: &DrawItem) -> Option<String> {
    Some(match item {
        DrawItem::Glyph {
            origin,
            codepoint,
            em,
            ..
        }
        | DrawItem::BarRest {
            origin,
            codepoint,
            em,
            ..
        } => format!("glyph\t{}\t{}\t{em:?}", point(*origin), *codepoint as u32),
        DrawItem::Text {
            at,
            role,
            value,
            size,
            ..
        } => format!(
            "text\t{}\t{}\t{size:?}\t{value}",
            text_role(*role),
            point(*at)
        ),
        DrawItem::Line {
            from,
            to,
            role,
            thickness,
            ..
        } => {
            let role = line_role(*role);
            format!(
                "line\t{role}\t{}\t{}\t{thickness:?}",
                point(*from),
                point(*to)
            )
        }
        DrawItem::Rect {
            at, width, height, ..
        } => format!("mask\t{}\t{width:?}\t{height:?}", point(*at)),
        DrawItem::SectionBox {
            at, width, height, ..
        } => format!("box\t{}\t{width:?}\t{height:?}", point(*at)),
        DrawItem::Beam { corners, .. } => polygon(corners),
        DrawItem::Polygon { points, .. } => polygon(points),
        DrawItem::Stroke {
            start,
            segments,
            thickness,
            dash,
            ..
        } => {
            let (on, off) = dash.unwrap_or_default();
            let mut out = format!("stroke\t{thickness:?}\t{on:?}\t{off:?}\t{}", point(*start));
            for segment in segments {
                match *segment {
                    Segment::Line(end) => write!(out, "\tL\t{}", point(end)),
                    Segment::Quad(control, end) => {
                        write!(out, "\tQ\t{}\t{}", point(control), point(end))
                    }
                }
                .expect("a string");
            }
            out
        }
        DrawItem::GhostRest { .. } | DrawItem::BarPill { .. } => return None,
    })
}

fn header(item: HeaderItem) -> String {
    match item {
        HeaderItem::Text {
            at,
            role,
            value,
            width,
        } => {
            let name = match role {
                HeaderRole::Title => "title",
                HeaderRole::Subtitle => "subtitle",
                HeaderRole::Label => "caption",
                HeaderRole::Value => "value",
            };
            let (at, size) = (point(at), role.size());
            format!("heading\t{name}\t{at}\t{size:?}\t{width:?}\t{value}")
        }
        HeaderItem::Glyph {
            origin,
            codepoint,
            em,
        } => format!("glyph\t{}\t{}\t{em:?}", point(origin), codepoint as u32),
        HeaderItem::Rule { bounds: b, .. } => format!("rule\t{}", bounds(b)),
    }
}

/// The page breaks of a song as `width height,...|x y|system x y space,...;...`: the sizes of the
/// systems, the corner of the header, and the rows of each page. Places are the bits of floats.
fn breaks(song: &Song, paper: Paper) -> String {
    let sheets = Sheets::lay_out(song, 0, paper);
    let systems = sheets.layout.systems.iter();
    let sizes = systems.map(|system| format!("{:?} {:?}", system.width, system.height));
    let pages = sheets.pages.iter().map(|rows| {
        let rows = rows.iter().map(|row| {
            let [x, y, space] = [row.at.0, row.at.1, row.space].map(f32::to_bits);
            format!("{} {x} {y} {space}", row.system)
        });
        rows.collect::<Vec<_>>().join(",")
    });
    let (x, y) = sheets.header_at;
    let sizes = sizes.collect::<Vec<_>>().join(",");
    let pages = pages.collect::<Vec<_>>().join(";");
    format!("{sizes}|{} {}|{pages}", x.to_bits(), y.to_bits())
}

/// The page breaks of songs without bars, with a few and with many, on both papers.
pub fn all_breaks() -> Vec<String> {
    let mut empty = sample_song();
    empty.bars.clear();
    empty.tracks.iter_mut().for_each(|track| track.bars.clear());
    let songs = [
        empty,
        sample_song(),
        technique_song(),
        long_sample_song(120),
    ];
    let of_song = |song: &Song| Paper::ALL.map(|paper| breaks(song, paper));
    songs.iter().flat_map(of_song).collect()
}

fn dump(song: &Song, fonts: &Fonts, paper: Paper) -> String {
    let sheets = Sheets::lay_out(song, 0, paper);
    let width = sheets.layout.options.page_width;
    let measure = |role: HeaderRole, text: &str| {
        f64::from(advance(&fonts.shape(role.into(), text))) * role.size()
    };
    let mut lines = Vec::new();
    for (index, rows) in sheets.pages.iter().enumerate() {
        lines.push("page".to_owned());
        if index == 0 {
            let (x, y) = sheets.header_at;
            lines.push(format!("at\t{x:?}\t{y:?}\t{SPACE:?}"));
            lines.extend(
                header_items(song, 0, width, measure)
                    .into_iter()
                    .map(header),
            );
        }
        for row in rows {
            let (x, y) = row.at;
            lines.push(format!("at\t{x:?}\t{y:?}\t{:?}", row.space));
            let system = &sheets.layout.systems[row.system];
            lines.extend(system.items.iter().filter_map(item));
        }
    }
    lines.join("\n")
}

/// The shortest of some runs.
fn fastest(mut run: impl FnMut()) -> Duration {
    let times = (0..20).map(|_| {
        let start = Instant::now();
        run();
        start.elapsed()
    });
    times.min().expect("a run")
}

/// A page with every title in two faces, one of them the serif, as krilla writes it, and the same
/// page as a list.
fn write_titles(directory: &Path, fonts: &Fonts) -> io::Result<()> {
    let size = 13.0;
    let mut list = String::from("\npage\nat\t0.0\t0.0\t1.0");
    let mut document = Document::new();
    let settings = PageSettings::from_wh(595.28, 841.89).expect("a size");
    let mut page = document.start_page_with(settings);
    let mut surface = page.surface();
    surface.set_fill(Some(Fill::default()));
    for (index, title) in TITLES.into_iter().enumerate() {
        let y = 40.0 + 22.5 * index as f32;
        for (x, style, role) in [
            (30.0, Style::SerifItalic, "italic"),
            (310.0, Style::SansBold, "plain-label"),
        ] {
            let mut at = krilla::geom::Point::from_xy(x, y);
            for run in fonts.shape(style, title) {
                let slice = std::slice::from_ref(&run);
                let reach = advance(slice) * size;
                surface.draw_glyphs(at, &run.glyphs, run.font, &run.text, size, false);
                at.x += reach;
            }
            write!(list, "\ntext\t{role}\t{x:?}\t{y:?}\t{size:?}\t{title}").expect("a string");
        }
    }
    surface.finish();
    page.finish();
    let pdf = document.finish();
    let pdf = pdf.map_err(|error| io::Error::other(format!("{error:?}")))?;
    fs::write(directory.join("titles-rust.pdf"), pdf)?;
    fs::write(directory.join("titles.txt"), list)
}

pub fn write(directory: &Path) -> io::Result<()> {
    let fonts = Fonts::load(bundled()).map_err(io::Error::other)?;
    let songs = [
        ("sample", sample_song()),
        ("techniques", technique_song()),
        ("long", long_sample_song(60)),
        ("ten", long_sample_song(210)),
    ];
    for (name, song) in songs {
        let list = format!("{}\n{}", song.artist, dump(&song, &fonts, Paper::A4));
        fs::write(directory.join(format!("{name}.txt")), list)?;
        let of_crate = bundled();
        let of_crate = tabslinger_pdf::BundledFonts {
            music: of_crate.music,
            mono: of_crate.mono,
            sans: of_crate.sans,
            sans_bold: of_crate.sans_bold,
        };
        let paper = tabslinger_pdf::Paper::A4;
        let make = || tabslinger_pdf::score_pdf(&song, 0, name, paper, of_crate);
        let whole = fastest(|| drop(make()));
        let engraved = fastest(|| drop(Sheets::lay_out(&song, 0, Paper::A4)));
        println!("{name}: {whole:?}, of which {engraved:?} to engrave");
        let pdf = make().map_err(io::Error::other)?;
        fs::write(directory.join(format!("{name}-rust.pdf")), pdf)?;
    }
    write_titles(directory, &fonts)
}
