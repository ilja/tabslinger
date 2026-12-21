//! A stable text form of a layout, for snapshot tests.

use tabslinger_core::Address;

use crate::ScoreLayout;
use crate::draw_item::{DrawItem, LineRole, PillTone, Point, Segment, TextRole};

/// The whole layout as text: one line per page, system and drawing item.
pub fn dump_layout(layout: &ScoreLayout) -> String {
    let mut out = String::new();
    let options = &layout.options;
    out.push_str(&format!(
        "page {} {} {} {} {} {}\n",
        fmt_len(options.page_width),
        fmt_len(options.margin),
        fmt_len(options.header_height),
        fmt_len(options.system_gap),
        fmt_len(options.bottom_margin),
        fmt_len(layout.height),
    ));
    for system in &layout.systems {
        out.push_str(&format!(
            "system {} {} {} {} {} {}\n",
            system.bars.start,
            system.bars.end,
            fmt_len(system.y),
            fmt_len(system.height),
            fmt_len(system.width),
            system.overfull,
        ));
        for item in &system.items {
            let line = match item {
                DrawItem::Line {
                    from,
                    to,
                    role,
                    thickness,
                    address,
                } => format!(
                    "line {} {} {} {} {} {} {}",
                    line_role(*role),
                    fmt_len(from.x),
                    fmt_len(from.y),
                    fmt_len(to.x),
                    fmt_len(to.y),
                    fmt_len(*thickness),
                    fmt_address(*address),
                ),
                DrawItem::Rect {
                    at,
                    width,
                    height,
                    address,
                } => format!(
                    "rect {} {} {} {} {}",
                    fmt_len(at.x),
                    fmt_len(at.y),
                    fmt_len(*width),
                    fmt_len(*height),
                    fmt_address(*address),
                ),
                DrawItem::Beam { corners, address } => format!(
                    "beam {} {}",
                    corners
                        .iter()
                        .map(|corner| format!("{} {}", fmt_len(corner.x), fmt_len(corner.y)))
                        .collect::<Vec<_>>()
                        .join(" "),
                    fmt_address(*address),
                ),
                DrawItem::Glyph {
                    origin,
                    codepoint,
                    em,
                    address,
                } => format!(
                    "glyph {} {} {} {} {}",
                    fmt_code(*codepoint),
                    fmt_len(origin.x),
                    fmt_len(origin.y),
                    fmt_len(*em),
                    fmt_address(*address),
                ),
                DrawItem::Text {
                    at,
                    role,
                    value,
                    size,
                    address,
                } => format!(
                    "text {} {} {} {} {:?} {}",
                    text_role(*role),
                    fmt_len(at.x),
                    fmt_len(at.y),
                    fmt_len(*size),
                    value,
                    fmt_address(*address),
                ),
                DrawItem::Polygon {
                    points: outline,
                    address,
                } => {
                    let mut parts = vec![format!("polygon {}", outline.len())];
                    for point in outline {
                        parts.push(format!("{} {}", fmt_len(point.x), fmt_len(point.y)));
                    }
                    parts.push(fmt_address(*address));
                    parts.join(" ")
                }
                DrawItem::Stroke {
                    start,
                    segments,
                    thickness,
                    dash,
                    address,
                } => {
                    let mut parts = vec![format!(
                        "stroke {} {} {}",
                        fmt_len(*thickness),
                        dash.map_or("solid".to_string(), |(on, off)| {
                            format!("dash {} {}", fmt_len(on), fmt_len(off))
                        }),
                        fmt_point(*start),
                    )];
                    for segment in segments {
                        parts.push(match *segment {
                            Segment::Line(end) => format!("line {}", fmt_point(end)),
                            Segment::Quad(control, end) => {
                                format!("quad {} {}", fmt_point(control), fmt_point(end))
                            }
                        });
                    }
                    parts.push(fmt_address(*address));
                    parts.join(" ")
                }
                DrawItem::BarRest {
                    origin,
                    codepoint,
                    em,
                    bar,
                    voice,
                } => format!(
                    "bar-rest {} {} {} {} {bar} {voice}",
                    fmt_code(*codepoint),
                    fmt_len(origin.x),
                    fmt_len(origin.y),
                    fmt_len(*em),
                ),
                DrawItem::GhostRest {
                    origin,
                    codepoint,
                    em,
                    staff,
                    tab,
                    bar,
                    voice,
                } => format!(
                    "ghost {} {} {} {} {} {} {} {} {} {}{}",
                    fmt_code(*codepoint),
                    fmt_len(origin.x),
                    fmt_len(origin.y),
                    fmt_len(*em),
                    fmt_len(staff.at.x),
                    fmt_len(staff.at.y),
                    fmt_len(staff.width),
                    fmt_len(staff.height),
                    tab.map_or_else(
                        || "-".to_string(),
                        |tab| {
                            [tab.at.x, tab.at.y, tab.width, tab.height]
                                .map(fmt_len)
                                .join(" ")
                        }
                    ),
                    bar,
                    fmt_voice(*voice),
                ),
                DrawItem::SectionBox {
                    at,
                    width,
                    height,
                    bar,
                } => format!(
                    "section {} {} {} {} {}",
                    fmt_len(at.x),
                    fmt_len(at.y),
                    fmt_len(*width),
                    fmt_len(*height),
                    bar,
                ),
                DrawItem::BarPill {
                    at,
                    width,
                    tone,
                    label,
                    bar,
                    voice,
                } => format!(
                    "pill {} {} {} {} {:?} {}{}",
                    pill_tone(*tone),
                    fmt_len(at.x),
                    fmt_len(at.y),
                    fmt_len(*width),
                    label,
                    bar,
                    fmt_voice(*voice),
                ),
            };
            out.push_str(&line);
            out.push('\n');
        }
        for column in &system.columns {
            out.push_str(&format!(
                "column {} {} {}{}\n",
                column.bar,
                column.beat,
                fmt_len(column.x),
                fmt_voice(column.voice),
            ));
        }
    }
    out
}

/// Nothing for the first voice.
fn fmt_voice(voice: usize) -> String {
    match voice {
        0 => String::new(),
        voice => format!(" voice {voice}"),
    }
}

fn fmt_len(value: f64) -> String {
    let text = format!("{value:.3}");
    if text == "-0.000" {
        "0.000".to_string()
    } else {
        text
    }
}

fn fmt_code(codepoint: char) -> String {
    format!("U+{:04X}", codepoint as u32)
}

fn fmt_point(point: Point) -> String {
    format!("{} {}", fmt_len(point.x), fmt_len(point.y))
}

fn fmt_address(address: Option<Address>) -> String {
    match address {
        None => "-".to_string(),
        Some(address) => {
            let string = match address.string {
                Some(string) => string.to_string(),
                None => "-".to_string(),
            };
            format!(
                "{}/{}/{}/{}/{}",
                address.track, address.bar, address.voice, address.beat, string
            )
        }
    }
}

fn line_role(role: LineRole) -> &'static str {
    match role {
        LineRole::String => "String",
        LineRole::Barline => "Barline",
        LineRole::Repeat => "Repeat",
        LineRole::Staff => "Staff",
        LineRole::Ledger => "Ledger",
        LineRole::Stem => "Stem",
    }
}

fn text_role(role: TextRole) -> &'static str {
    match role {
        TextRole::Fret => "Fret",
        TextRole::BarNumber => "BarNumber",
        TextRole::SectionLetter => "SectionLetter",
        TextRole::SectionName => "SectionName",
        TextRole::Tempo => "Tempo",
        TextRole::Label => "Label",
        TextRole::Italic => "Italic",
        TextRole::BoldItalic => "BoldItalic",
        TextRole::Chord => "Chord",
    }
}

fn pill_tone(tone: PillTone) -> &'static str {
    match tone {
        PillTone::Full => "Full",
        PillTone::Short => "Short",
        PillTone::Long => "Long",
        PillTone::Empty => "Empty",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::SystemFrame;
    use crate::{LayoutOptions, LineRole, Point, ScoreLayout, SystemLayout, TextRole};
    use tabslinger_core::Address;

    fn overlay_layout(items: Vec<DrawItem>, columns: Vec<crate::BeatColumn>) -> ScoreLayout {
        ScoreLayout {
            options: LayoutOptions::default(),
            track: 0,
            height: 26.0,
            systems: vec![SystemLayout {
                bars: 0..1,
                y: 10.0,
                height: 12.0,
                width: 100.0,
                overfull: false,
                items,
                frame: SystemFrame::PLAIN,
                marks: Vec::new(),
                columns,
            }],
        }
    }

    #[test]
    fn overlay_dump_productions_follow_the_grammar() {
        use crate::{BeatColumn, Bounds, PillTone};

        let layout = overlay_layout(
            vec![
                DrawItem::Polygon {
                    points: vec![Point { x: 10.0, y: 12.0 }, Point { x: 15.0, y: 12.5 }],
                    address: Some(address(0, 1, Some(3))),
                },
                DrawItem::GhostRest {
                    origin: Point { x: 10.0, y: 5.75 },
                    codepoint: '\u{E4E6}',
                    em: 4.0,
                    staff: Bounds {
                        at: Point { x: 8.75, y: 5.25 },
                        width: 2.5,
                        height: 5.0,
                    },
                    tab: Some(Bounds {
                        at: Point { x: 9.0, y: 16.625 },
                        width: 2.0,
                        height: 8.125,
                    }),
                    bar: 0,
                    voice: 0,
                },
                DrawItem::BarPill {
                    at: Point {
                        x: 6.375,
                        y: -0.125,
                    },
                    width: 13.425,
                    tone: PillTone::Short,
                    label: "\u{2212}1/8".to_string(),
                    bar: 0,
                    voice: 0,
                },
            ],
            vec![
                BeatColumn {
                    bar: 0,
                    voice: 0,
                    beat: 0,
                    x: 12.0,
                },
                BeatColumn {
                    bar: 0,
                    voice: 0,
                    beat: 1,
                    x: 20.5,
                },
            ],
        );
        let expected = "\
page 142.500 4.000 10.000 1.000 4.000 26.000
system 0 1 10.000 12.000 100.000 false
polygon 2 10.000 12.000 15.000 12.500 0/0/0/1/3
ghost U+E4E6 10.000 5.750 4.000 8.750 5.250 2.500 5.000 9.000 16.625 2.000 8.125 0
pill Short 6.375 -0.125 13.425 \"\u{2212}1/8\" 0
column 0 0 12.000
column 0 1 20.500
";
        assert_eq!(dump_layout(&layout), expected);

        let mut full = layout.clone();
        if let DrawItem::BarPill { tone, label, .. } = &mut full.systems[0].items[2] {
            *tone = PillTone::Full;
            *label = "4/4".to_string();
        }
        assert!(dump_layout(&full).contains("pill Full 6.375 -0.125 13.425 \"4/4\" 0\n"));

        let mut long = layout;
        if let DrawItem::BarPill { tone, .. } = &mut long.systems[0].items[2] {
            *tone = PillTone::Long;
        }
        assert!(dump_layout(&long).contains("pill Long 6.375 -0.125 13.425 \"\u{2212}1/8\" 0\n"));
    }

    fn address(bar: usize, beat: usize, string: Option<u8>) -> Address {
        Address {
            track: 0,
            bar,
            voice: 0,
            beat,
            string,
        }
    }

    #[test]
    fn lengths_round_to_three_decimals_without_negative_zero() {
        assert_eq!(fmt_len(-0.0001), "0.000");
        assert_eq!(fmt_len(-0.0), "0.000");
        assert_eq!(fmt_len(1.23456), "1.235");
        assert_eq!(fmt_len(43.0), "43.000");
        assert_eq!(fmt_len(106.2), "106.200");
    }

    #[test]
    fn glyph_codes_have_at_least_four_uppercase_hex_digits() {
        assert_eq!(fmt_code('A'), "U+0041");
        assert_eq!(fmt_code('\u{E06D}'), "U+E06D");
        assert_eq!(fmt_code('\u{1F600}'), "U+1F600");
    }

    #[test]
    fn dump_follows_the_grammar() {
        let layout = ScoreLayout {
            options: LayoutOptions {
                page_width: 142.5,
                margin: 4.0,
                header_height: 10.0,
                system_gap: 5.0,
                bottom_margin: 4.0,
            },
            track: 0,
            height: 43.0,
            systems: vec![SystemLayout {
                bars: 0..4,
                y: 10.0,
                height: 17.0,
                width: 134.5,
                overfull: false,
                items: vec![
                    DrawItem::Line {
                        from: Point { x: 4.0, y: 3.5 },
                        to: Point { x: 138.5, y: 3.5 },
                        role: LineRole::String,
                        thickness: 0.125,
                        address: None,
                    },
                    DrawItem::Line {
                        from: Point { x: 4.0, y: 3.5 },
                        to: Point { x: 4.0, y: 10.375 },
                        role: LineRole::Barline,
                        thickness: 0.15,
                        address: Some(address(0, 0, None)),
                    },
                    DrawItem::Rect {
                        at: Point { x: 10.0, y: 2.75 },
                        width: 1.7,
                        height: 1.5,
                        address: Some(address(0, 0, Some(1))),
                    },
                    DrawItem::Glyph {
                        origin: Point { x: 5.69, y: 6.9 },
                        codepoint: '\u{E06D}',
                        em: 4.0,
                        address: None,
                    },
                    DrawItem::Text {
                        at: Point { x: 4.375, y: 1.75 },
                        role: TextRole::BarNumber,
                        value: "1".to_string(),
                        size: 1.5,
                        address: Some(address(0, 0, None)),
                    },
                    DrawItem::Text {
                        at: Point { x: 12.0, y: 4.05 },
                        role: TextRole::Fret,
                        value: "x".to_string(),
                        size: 1.5,
                        address: Some(address(0, 0, Some(6))),
                    },
                ],
                frame: SystemFrame::PLAIN,
                marks: Vec::new(),
                columns: Vec::new(),
            }],
        };
        let expected = "\
page 142.500 4.000 10.000 5.000 4.000 43.000
system 0 4 10.000 17.000 134.500 false
line String 4.000 3.500 138.500 3.500 0.125 -
line Barline 4.000 3.500 4.000 10.375 0.150 0/0/0/0/-
rect 10.000 2.750 1.700 1.500 0/0/0/0/1
glyph U+E06D 5.690 6.900 4.000 -
text BarNumber 4.375 1.750 1.500 \"1\" 0/0/0/0/-
text Fret 12.000 4.050 1.500 \"x\" 0/0/0/0/6
";
        assert_eq!(dump_layout(&layout), expected);
    }

    #[test]
    fn overfull_prints_true() {
        let layout = ScoreLayout {
            options: LayoutOptions::default(),
            track: 0,
            height: 26.0,
            systems: vec![SystemLayout {
                bars: 0..1,
                y: 10.0,
                height: 12.0,
                width: 200.0,
                overfull: true,
                items: Vec::new(),
                frame: SystemFrame::PLAIN,
                marks: Vec::new(),
                columns: Vec::new(),
            }],
        };
        let text = dump_layout(&layout);
        assert!(text.contains("system 0 1 10.000 12.000 200.000 true\n"));
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn beam_ledger_and_stem_follow_the_dump_grammar() {
        let layout = ScoreLayout {
            options: LayoutOptions::default(),
            track: 0,
            height: 26.0,
            systems: vec![SystemLayout {
                bars: 0..1,
                y: 10.0,
                height: 12.0,
                width: 100.0,
                overfull: false,
                items: vec![
                    DrawItem::Line {
                        from: Point { x: 5.0, y: 4.75 },
                        to: Point { x: 9.0, y: 4.75 },
                        role: LineRole::Ledger,
                        thickness: 0.16,
                        address: Some(address(1, 2, None)),
                    },
                    DrawItem::Line {
                        from: Point { x: 5.0, y: 6.0 },
                        to: Point { x: 5.0, y: 2.5 },
                        role: LineRole::Stem,
                        thickness: 0.12,
                        address: Some(address(1, 2, None)),
                    },
                    DrawItem::Beam {
                        corners: [
                            Point { x: 4.94, y: 2.0 },
                            Point { x: 7.0, y: 2.25 },
                            Point { x: 7.0, y: 2.75 },
                            Point { x: 4.94, y: 2.5 },
                        ],
                        address: Some(address(1, 2, None)),
                    },
                    DrawItem::Beam {
                        corners: [
                            Point { x: 6.94, y: 2.75 },
                            Point { x: 8.0, y: 2.9 },
                            Point { x: 8.0, y: 3.4 },
                            Point { x: 6.94, y: 3.25 },
                        ],
                        address: Some(address(1, 3, Some(2))),
                    },
                ],
                frame: SystemFrame::PLAIN,
                marks: Vec::new(),
                columns: Vec::new(),
            }],
        };
        let expected = "\
page 142.500 4.000 10.000 1.000 4.000 26.000
system 0 1 10.000 12.000 100.000 false
line Ledger 5.000 4.750 9.000 4.750 0.160 0/1/0/2/-
line Stem 5.000 6.000 5.000 2.500 0.120 0/1/0/2/-
beam 4.940 2.000 7.000 2.250 7.000 2.750 4.940 2.500 0/1/0/2/-
beam 6.940 2.750 8.000 2.900 8.000 3.400 6.940 3.250 0/1/0/3/2
";
        assert_eq!(dump_layout(&layout), expected);
    }
}
