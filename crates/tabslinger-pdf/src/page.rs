//! Paints one page.

use krilla::color::rgb;
use krilla::geom::{Path, PathBuilder, Point as PdfPoint, Rect};
use krilla::paint::{Fill, LineCap, LineJoin, Stroke, StrokeDash};
use krilla::surface::Surface;
use tabslinger_core::Song;
use tabslinger_engrave::{
    Bounds, DrawItem, HeaderItem, HeaderRole, LineRole, Point, Segment, SystemLayout, TextRole,
    header_items,
};

use crate::fonts::{Fonts, Run, Style, advance};
use crate::sheets::{MARGIN, Paper, Row, SPACE, Sheets};

type Color = [u8; 3];

const INK: Color = [0x1b, 0x1a, 0x18];
/// Bar numbers, the subtitle and the page number.
const SECONDARY: Color = [0x5d, 0x5a, 0x53];
/// Staff and string lines: dark enough for a printer to draw them whole.
const LINES: Color = [0x6f, 0x6b, 0x62];
const RULE: Color = [0xb9, 0xb4, 0xa8];
const WHITE: Color = [0xff, 0xff, 0xff];

const SECTION_BOX_RADIUS: f64 = 0.375;
const SECTION_BOX_LINE: f64 = 0.1875;
const FOOTER_SIZE: f32 = 8.0;
/// The footer's baseline above the bottom of the page.
const FOOTER_BASELINE: f32 = 22.0;

/// Staff spaces to points: where the drawing's corner is and how big a space is.
#[derive(Clone, Copy)]
struct Place {
    at: (f32, f32),
    space: f32,
}

impl Place {
    fn point(self, point: Point) -> PdfPoint {
        PdfPoint::from_xy(
            self.at.0 + point.x as f32 * self.space,
            self.at.1 + point.y as f32 * self.space,
        )
    }

    fn length(self, length: f64) -> f32 {
        length as f32 * self.space
    }
}

pub(crate) struct PagePainter<'a> {
    surface: Surface<'a>,
    fonts: &'a Fonts,
}

impl<'a> PagePainter<'a> {
    pub fn new(surface: Surface<'a>, fonts: &'a Fonts) -> Self {
        Self { surface, fonts }
    }

    pub fn finish(self) {
        self.surface.finish();
    }

    /// The title and the track's facts.
    pub fn header(&mut self, song: &Song, track: usize, sheets: &Sheets) {
        let place = Place {
            at: sheets.header_at,
            space: SPACE,
        };
        let measure = |role: HeaderRole, text: &str| {
            let runs = self.fonts.shape(role.into(), text);
            f64::from(advance(&runs)) * role.size()
        };
        for item in header_items(song, track, sheets.layout.options.page_width, measure) {
            match item {
                HeaderItem::Text {
                    at,
                    role,
                    value,
                    width,
                } => {
                    let color = match role {
                        HeaderRole::Title | HeaderRole::Value => INK,
                        HeaderRole::Subtitle | HeaderRole::Label => SECONDARY,
                    };
                    let room = (width / role.size()) as f32;
                    let runs = self.fonts.shape_within(role.into(), &value, room);
                    let size = place.length(role.size());
                    self.runs(&runs, place.point(at), size, color);
                }
                HeaderItem::Glyph {
                    origin,
                    codepoint,
                    em,
                } => self.symbol(codepoint, origin, em, place),
                HeaderItem::Rule { bounds, .. } => self.bounds(bounds, place, RULE),
            }
        }
    }

    /// The song's name on the left and the page number on the right.
    pub fn footer(&mut self, paper: Paper, name: &str, page: usize, pages: usize) {
        let (width, height) = paper.points();
        let y = height - FOOTER_BASELINE;
        let number = self.fonts.shape(Style::Sans, &format!("{page} / {pages}"));
        let number_width = advance(&number) * FOOTER_SIZE;
        let right = PdfPoint::from_xy(width - MARGIN - number_width, y);
        self.runs(&number, right, FOOTER_SIZE, SECONDARY);
        // The first page has the title.
        if page > 1 {
            let room = (width - 3.0 * MARGIN - number_width) / FOOTER_SIZE;
            let name = self.fonts.shape_within(Style::Sans, name, room);
            self.runs(&name, PdfPoint::from_xy(MARGIN, y), FOOTER_SIZE, SECONDARY);
        }
    }

    /// Shapes first and text over them, as on screen.
    pub fn system(&mut self, system: &SystemLayout, row: &Row) {
        let place = Place {
            at: row.at,
            space: row.space,
        };
        for item in &system.items {
            self.shape(item, place);
        }
        for item in &system.items {
            self.words(item, place);
        }
    }

    fn shape(&mut self, item: &DrawItem, place: Place) {
        match item {
            DrawItem::Line {
                from,
                to,
                role,
                thickness,
                ..
            } => {
                let color = match role {
                    LineRole::String | LineRole::Staff | LineRole::Ledger => LINES,
                    LineRole::Barline | LineRole::Repeat | LineRole::Stem => INK,
                };
                self.bounds(line_bounds(*from, *to, *thickness), place, color);
            }
            DrawItem::Rect {
                at, width, height, ..
            } => {
                let bounds = Bounds {
                    at: *at,
                    width: *width,
                    height: *height,
                };
                self.bounds(bounds, place, WHITE);
            }
            DrawItem::Beam { corners, .. } => self.fill(polygon(corners, place), INK),
            DrawItem::Polygon { points, .. } => self.fill(polygon(points, place), INK),
            DrawItem::Stroke {
                start,
                segments,
                thickness,
                dash,
                ..
            } => {
                let dash = dash.map(|(dash, gap)| StrokeDash {
                    array: vec![place.length(dash), place.length(gap)],
                    offset: 0.0,
                });
                let width = place.length(*thickness);
                self.stroke(open_path(*start, segments, place), width, dash);
            }
            DrawItem::SectionBox {
                at, width, height, ..
            } => {
                let bounds = Bounds {
                    at: *at,
                    width: *width,
                    height: *height,
                };
                let path = rounded(bounds, SECTION_BOX_RADIUS, place);
                self.stroke(path, place.length(SECTION_BOX_LINE), None);
            }
            DrawItem::Glyph { .. }
            | DrawItem::Text { .. }
            | DrawItem::BarRest { .. }
            | DrawItem::GhostRest { .. }
            | DrawItem::BarPill { .. } => {}
        }
    }

    fn words(&mut self, item: &DrawItem, place: Place) {
        match item {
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
            } => self.symbol(*codepoint, *origin, *em, place),
            DrawItem::Text {
                at,
                role,
                value,
                size,
                ..
            } => {
                let runs = self.fonts.shape((*role).into(), value);
                let size = place.length(*size);
                let mut start = place.point(*at);
                if centred(*role) {
                    start.x -= advance(&runs) * size / 2.0;
                }
                let color = match role {
                    TextRole::BarNumber => SECONDARY,
                    _ => INK,
                };
                self.runs(&runs, start, size, color);
            }
            _ => {}
        }
    }

    fn symbol(&mut self, codepoint: char, origin: Point, em: f64, place: Place) {
        let runs = self.fonts.shape(Style::Music, &codepoint.to_string());
        self.runs(&runs, place.point(origin), place.length(em), INK);
    }

    fn runs(&mut self, runs: &[Run], start: PdfPoint, size: f32, color: Color) {
        self.paint(Some(color), None);
        let mut at = start;
        for run in runs {
            let font = run.font.clone();
            self.surface
                .draw_glyphs(at, &run.glyphs, font, &run.text, size, false);
            at.x += advance(std::slice::from_ref(run)) * size;
        }
    }

    fn bounds(&mut self, bounds: Bounds, place: Place, color: Color) {
        let corner = place.point(bounds.at);
        let (width, height) = (place.length(bounds.width), place.length(bounds.height));
        let path = Rect::from_xywh(corner.x, corner.y, width, height).and_then(|rect| {
            let mut path = PathBuilder::new();
            path.push_rect(rect);
            path.finish()
        });
        self.fill(path, color);
    }

    fn fill(&mut self, path: Option<Path>, color: Color) {
        self.paint(Some(color), None);
        self.draw(path);
    }

    fn stroke(&mut self, path: Option<Path>, width: f32, dash: Option<StrokeDash>) {
        let stroke = Stroke {
            paint: rgb_of(INK).into(),
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            dash,
            ..Stroke::default()
        };
        self.paint(None, Some(stroke));
        self.draw(path);
    }

    fn paint(&mut self, fill: Option<Color>, stroke: Option<Stroke>) {
        self.surface.set_fill(fill.map(|color| Fill {
            paint: rgb_of(color).into(),
            ..Fill::default()
        }));
        self.surface.set_stroke(stroke);
    }

    /// A path without extent has nothing to draw.
    fn draw(&mut self, path: Option<Path>) {
        if let Some(path) = path {
            self.surface.draw_path(&path);
        }
    }
}

fn rgb_of([red, green, blue]: Color) -> rgb::Color {
    rgb::Color::new(red, green, blue)
}

/// Whether text of `role` is anchored at its middle rather than its left end.
fn centred(role: TextRole) -> bool {
    matches!(
        role,
        TextRole::Fret | TextRole::SectionLetter | TextRole::Label
    )
}

/// The box of a horizontal or vertical line.
fn line_bounds(from: Point, to: Point, thickness: f64) -> Bounds {
    let (width, height) = ((to.x - from.x).abs(), (to.y - from.y).abs());
    let corner = Point {
        x: from.x.min(to.x),
        y: from.y.min(to.y),
    };
    if height <= width {
        Bounds {
            at: Point {
                y: corner.y - thickness / 2.0,
                ..corner
            },
            width,
            height: thickness,
        }
    } else {
        Bounds {
            at: Point {
                x: corner.x - thickness / 2.0,
                ..corner
            },
            width: thickness,
            height,
        }
    }
}

fn polygon(points: &[Point], place: Place) -> Option<Path> {
    let mut path = PathBuilder::new();
    for (index, &point) in points.iter().enumerate() {
        let point = place.point(point);
        if index == 0 {
            path.move_to(point.x, point.y);
        } else {
            path.line_to(point.x, point.y);
        }
    }
    path.close();
    path.finish()
}

fn open_path(start: Point, segments: &[Segment], place: Place) -> Option<Path> {
    let mut path = PathBuilder::new();
    let start = place.point(start);
    path.move_to(start.x, start.y);
    for segment in segments {
        match *segment {
            Segment::Line(end) => {
                let end = place.point(end);
                path.line_to(end.x, end.y);
            }
            Segment::Quad(control, end) => {
                let (control, end) = (place.point(control), place.point(end));
                path.quad_to(control.x, control.y, end.x, end.y);
            }
        }
    }
    path.finish()
}

fn rounded(bounds: Bounds, radius: f64, place: Place) -> Option<Path> {
    let PdfPoint { x, y } = place.point(bounds.at);
    let (right, bottom) = (
        x + place.length(bounds.width),
        y + place.length(bounds.height),
    );
    let radius = place.length(radius);
    let mut path = PathBuilder::new();
    path.move_to(x + radius, y);
    path.line_to(right - radius, y);
    path.quad_to(right, y, right, y + radius);
    path.line_to(right, bottom - radius);
    path.quad_to(right, bottom, right - radius, bottom);
    path.line_to(x + radius, bottom);
    path.quad_to(x, bottom, x, bottom - radius);
    path.line_to(x, y + radius);
    path.quad_to(x, y, x + radius, y);
    path.close();
    path.finish()
}
