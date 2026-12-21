//! The toolbar: note lengths and the rhythm commands. A click presses the key that the
//! keyboard would.

use rune::{Color, El, LineCap, Path, Shape, Tx};
use rune_kit::Kit;
use tabslinger_core::{CursorReadout, EditorKey, LensKind};
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_16, bar_button, disabled_unless, frame_text, glyph_box,
    key_cap, mono_text, section_label,
};

use crate::app_state::AppState;

const TOOL_BAR_HEIGHT: f32 = 52.0;
const LABEL_GAP: f32 = 10.0;
const SEPARATOR: (f32, f32) = (1.0, 24.0);
const SEPARATOR_GAP: f32 = 14.0;
const LENGTH_SIZE: (f32, f32) = (46.0, 44.0);
const LENGTH_GLYPH: (f32, f32) = (24.0, 30.0);
const LENGTH_EM: f32 = 19.0;
const LENGTH_BASELINE: f32 = 26.0;
const LENGTH_BOTTOM: f32 = 2.0;
const CHIP_HEIGHT: f32 = 30.0;
const CHIP_GAP: f32 = 7.0;
const CHIP_PADDING: (f32, f32) = (9.0, 7.0);
const CHIP_MARGIN: f32 = 6.0;

/// Name and Bravura note glyph of the lengths that `⌃1` to `⌃8` write.
const LENGTHS: [(&str, char); 8] = [
    ("Whole note", '\u{E1D2}'),
    ("Half note", '\u{E1D3}'),
    ("Quarter note", '\u{E1D5}'),
    ("Eighth note", '\u{E1D7}'),
    ("16th note", '\u{E1D9}'),
    ("32nd note", '\u{E1DB}'),
    ("64th note", '\u{E1DD}'),
    ("128th note", '\u{E1DF}'),
];

struct Chip {
    key: &'static str,
    label: &'static str,
    cap: &'static str,
    command: EditorKey,
    lit: bool,
    enabled: bool,
    icon: El,
}

pub struct ToolBar<'a> {
    pub readout: &'a CursorReadout,
    pub scale: f32,
    pub compact: bool,
}

pub fn tool_bar(bar: &ToolBar, kit: &Kit, chrome: &ChromeColors) -> El {
    let lengths = LENGTHS
        .into_iter()
        .zip(1..)
        .map(|((name, glyph), number)| length_button(name, glyph, number, bar, kit, chrome));
    let chips = chips(bar, kit, chrome)
        .into_iter()
        .map(|chip| chip_button(chip, bar.compact, kit, chrome));
    let mut row = rune::row()
        .key("tool-bar")
        .h(TOOL_BAR_HEIGHT)
        .w_full()
        .shrink_by(0.0)
        .items_center()
        .px(SPACE_16)
        .fill(chrome.panel)
        .border_sides([0.0, 0.0, 1.0, 0.0], kit.c.border_base);
    if !bar.compact {
        row = row.child(
            rune::col()
                .mr(LABEL_GAP)
                .child(section_label("Note", kit.c.text_muted))
                .child(section_label("Length", kit.c.text_muted)),
        );
    }
    row = row.child(rune::row().children(lengths)).child(
        rune::el()
            .size(SEPARATOR.0, SEPARATOR.1)
            .mx(SEPARATOR_GAP)
            .shrink_by(0.0)
            .fill(chrome.strong_border),
    );
    if !bar.compact {
        row = row.child(section_label("Rhythm", kit.c.text_muted).mr(LABEL_GAP));
    }
    row.children(chips)
}

fn length_button(
    name: &str,
    glyph: char,
    number: u8,
    bar: &ToolBar,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    let current = bar.readout.length_key() == Some(number);
    let hint_color = if current {
        kit.c.text_base
    } else {
        kit.c.text_muted
    };
    let button = bar_button(&format!("length-{number}"), name, kit)
        .size(LENGTH_SIZE.0, LENGTH_SIZE.1)
        .items_end()
        .justify_center()
        .pb(LENGTH_BOTTOM)
        .checked(current)
        .on_press(move |s: &mut AppState, tx: &mut Tx| {
            s.press_key(EditorKey::NoteLength(number), tx)
        })
        .child(
            rune::col()
                .items_center()
                .child(glyph_box(
                    glyph,
                    LENGTH_GLYPH,
                    LENGTH_EM,
                    LENGTH_BASELINE,
                    bar.scale,
                    kit.c.text_base,
                ))
                .child(mono_text(format!("⌃{number}"), 9.5, 400.0, hint_color)),
        );
    if current {
        button
            .fill(chrome.selected_fill)
            .border(1.0, chrome.selected_ring)
    } else {
        button.hover_fill(chrome.control_fill)
    }
}

fn chips(bar: &ToolBar, kit: &Kit, chrome: &ChromeColors) -> [Chip; 6] {
    let readout = bar.readout;
    let ink = kit.c.text_base;
    let soft = chrome.kbd_text;
    [
        Chip {
            key: "dot",
            label: "Dot",
            cap: ".",
            command: EditorKey::Dot,
            lit: readout.dotted(),
            enabled: true,
            icon: rune::canvas(dot_icon(soft, ink)).size(14.0, 14.0),
        },
        Chip {
            key: "tie",
            label: "Tie",
            cap: "T",
            command: EditorKey::Tie,
            lit: readout.tied(),
            enabled: true,
            icon: rune::canvas(tie_icon(ink)).size(18.0, 14.0),
        },
        Chip {
            key: "rest",
            label: "Rest",
            cap: "R",
            command: EditorKey::Rest,
            lit: readout.rest,
            enabled: true,
            icon: glyph_box('\u{E4E5}', (9.0, 18.0), 20.0, 9.0, bar.scale, ink),
        },
        Chip {
            key: "tuplet",
            label: "Tuplet…",
            cap: "/",
            command: EditorKey::Lens(LensKind::Tuplet),
            lit: readout.in_tuplet(),
            enabled: readout.on_beat,
            icon: tuplet_icon(soft, bar.scale),
        },
        Chip {
            key: "halve",
            label: "Halve",
            cap: "[",
            command: EditorKey::Halve,
            lit: false,
            enabled: readout.can_halve(),
            icon: mono_text("÷2", 11.0, 400.0, soft),
        },
        Chip {
            key: "double",
            label: "Double",
            cap: "]",
            command: EditorKey::Double,
            lit: false,
            enabled: readout.can_double(),
            icon: mono_text("×2", 11.0, 400.0, soft),
        },
    ]
}

/// In a compact window a chip shows its icon and key; its name moves to the tooltip.
fn chip_button(chip: Chip, compact: bool, kit: &Kit, chrome: &ChromeColors) -> El {
    let Chip {
        key,
        label,
        cap,
        command,
        lit,
        enabled,
        icon,
    } = chip;
    let (fill, border) = if lit {
        (chrome.selected_fill, chrome.selected_ring)
    } else {
        (chrome.control_fill, chrome.control_border)
    };
    let button = bar_button(key, label, kit)
        .h(CHIP_HEIGHT)
        .items_center()
        .gap(CHIP_GAP)
        .pl(CHIP_PADDING.0)
        .pr(CHIP_PADDING.1)
        .mr(CHIP_MARGIN)
        .fill(fill)
        .border(1.0, border)
        .hover_border(chrome.strong_border)
        .checked(lit)
        .on_press(move |s: &mut AppState, tx: &mut Tx| s.press_key(command, tx))
        .child(icon);
    let button = if compact {
        button.help(label)
    } else {
        button.child(frame_text(label, 12.5, 500.0, kit.c.text_base))
    };
    disabled_unless(
        button.child(key_cap(cap, KeyCapColors::of(chrome))),
        enabled,
    )
}

/// A bracket around the figure 3.
fn tuplet_icon(color: Color, scale: f32) -> El {
    let bracket = Path::new()
        .move_to([1.0, 11.0])
        .line_to([1.0, 6.0])
        .line_to([6.0, 6.0])
        .move_to([16.0, 6.0])
        .line_to([21.0, 6.0])
        .line_to([21.0, 11.0]);
    let lines = Shape::new().stroke_path(&bracket, 1.2, LineCap::Butt, color);
    rune::el()
        .size(22.0, 14.0)
        .shrink_by(0.0)
        .child(rune::canvas(lines).absolute(0.0, 0.0).size(22.0, 14.0))
        .child(glyph_box('\u{E883}', (22.0, 14.0), 20.0, 11.0, scale, color).absolute(0.0, 0.0))
}

/// A notehead with its augmentation dot.
fn dot_icon(head: Color, dot: Color) -> Shape {
    Shape::new()
        .rounded_rect([1.0, 6.0, 8.0, 6.0], 3.0, head)
        .rounded_rect([10.5, 7.5, 3.0, 3.0], 1.5, dot)
}

/// Two noteheads joined by a tie.
fn tie_icon(color: Color) -> Shape {
    let arc = Path::new()
        .move_to([4.0, 9.0])
        .quad_to([9.0, 15.0], [14.0, 9.0]);
    Shape::new()
        .rounded_rect([0.0, 3.0, 7.0, 5.0], 2.5, color)
        .rounded_rect([11.0, 3.0, 7.0, 5.0], 2.5, color)
        .stroke_path(&arc, 1.3, LineCap::Round, color)
}
