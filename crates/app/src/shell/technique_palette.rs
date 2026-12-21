//! The technique palette: the note under the cursor, the groups of techniques and the legend.
//! A tile presses the editor key that the keyboard would.

use rune::{El, ScrollSpec, Tx};
use rune_kit::Kit;
use tabslinger_core::{CursorReadout, EditorKey, LensKind, technique_status};
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_4, SPACE_8, SPACE_12, bar_button, disabled_unless,
    frame_text, key_cap, key_names, section_label,
};

use crate::app_state::AppState;
use crate::shell::actions::{Action, Facts, Group, Run, in_group};

/// Key names are words off the Mac, so the tiles need more room there.
pub const PALETTE_WIDTH: f32 = if cfg!(target_os = "macos") {
    256.0
} else {
    300.0
};
const TOP_PADDING: f32 = 11.0;
const CARD_PADDING: (f32, f32) = (9.0, 7.0);
const CARD_RADIUS: f32 = 6.0;
const CARD_LINE_GAP: f32 = 2.0;
const GROUP_GAP: f32 = 13.0;
const TILE_GAP: f32 = 5.0;
const TILE_HEIGHT: f32 = 26.0;
const TILE_PADDING: (f32, f32) = (8.0, 5.0);
const TILE_RADIUS: f32 = 5.0;
const SWATCH: f32 = 9.0;
const SWATCH_RADIUS: f32 = 2.0;

/// The groups of the palette, in order; their tiles are the actions of the group.
const GROUPS: [Group; 4] = [
    Group::LeftHand,
    Group::RightHand,
    Group::Fingering,
    Group::Marks,
];

/// What the palette shows.
pub struct Palette<'a> {
    pub facts: &'a Facts,
    /// The lens that is open.
    pub open: Option<LensKind>,
}

/// How a tile draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TileState {
    Off,
    /// On the note.
    Lit,
    /// Being edited.
    Current,
}

pub fn technique_palette(shown: &Palette, kit: &Kit, chrome: &ChromeColors) -> El {
    let list = rune::col()
        .key("technique-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .pt(TOP_PADDING)
        .px(SPACE_12)
        .child(header(kit, chrome))
        .child(cursor_card(&shown.facts.readout, kit, chrome))
        .children(GROUPS.map(|group| technique_group(group, shown, kit, chrome)));
    rune::col()
        .key("palette")
        .w(PALETTE_WIDTH)
        .h_full()
        .shrink_by(0.0)
        .fill(chrome.panel)
        .border_sides([0.0, 0.0, 0.0, 1.0], kit.c.border_base)
        .child(list)
        .child(legend(kit, chrome))
}

fn header(kit: &Kit, chrome: &ChromeColors) -> El {
    rune::row()
        .w_full()
        .justify_between()
        .items_center()
        .child(section_label("Techniques", kit.c.text_muted))
        .child(frame_text(
            "press the key or click",
            10.5,
            500.0,
            chrome.faint_text,
        ))
}

fn cursor_card(readout: &CursorReadout, kit: &Kit, chrome: &ChromeColors) -> El {
    let muted = kit.c.text_muted;
    rune::col()
        .key("cursor-card")
        .w_full()
        .mt(SPACE_8)
        .px(CARD_PADDING.0)
        .py(CARD_PADDING.1)
        .gap(CARD_LINE_GAP)
        .radius(CARD_RADIUS)
        .fill(chrome.inset_well)
        .border(1.0, kit.c.border_base)
        .child(
            rune::row()
                .child(frame_text("Cursor note: ", 11.5, 400.0, muted))
                .child(frame_text(
                    readout.note_name(),
                    11.5,
                    650.0,
                    kit.c.text_base,
                ))
                .child(frame_text(readout.note_place(), 11.5, 400.0, muted)),
        )
        .child(frame_text(readout.detail_text(), 11.5, 400.0, muted).w_full())
}

fn technique_group(group: Group, shown: &Palette, kit: &Kit, chrome: &ChromeColors) -> El {
    let tiles: Vec<&Action> = in_group(group).collect();
    let rows = tiles.chunks(2).map(|pair| {
        let tiles = pair.iter().map(|entry| tile(entry, shown, kit, chrome));
        let row = rune::row().w_full().gap(TILE_GAP).children(tiles);
        if pair.len() == 1 {
            row.child(rune::el().w(0.0).grow(1.0))
        } else {
            row
        }
    });
    rune::col()
        .w_full()
        .mt(GROUP_GAP)
        .gap(TILE_GAP)
        .child(section_label(group.name(), kit.c.text_muted))
        .children(rows)
}

fn tile(action: &Action, shown: &Palette, kit: &Kit, chrome: &ChromeColors) -> El {
    let Run::Key(command) = action.run else {
        unreachable!("a technique is an editor key");
    };
    let label: &str = &action.label;
    let status = technique_status(command, &shown.facts.targets);
    let state = if shown.open.map(EditorKey::Lens) == Some(command) {
        TileState::Current
    } else if status.lit {
        TileState::Lit
    } else {
        TileState::Off
    };
    let (fill, border, ink) = match state {
        TileState::Off => (chrome.control_fill, chrome.control_border, kit.c.text_base),
        TileState::Lit => (chrome.control_fill, chrome.accent, chrome.accent_weak),
        TileState::Current => (chrome.accent, chrome.accent, chrome.accent_ink),
    };
    let cap = match state {
        TileState::Current => KeyCapColors {
            fill: chrome.accent_ink,
            border: chrome.accent_ink,
            text: chrome.accent_soft,
        },
        TileState::Off | TileState::Lit => KeyCapColors::of(chrome),
    };
    let mut button = bar_button(&format!("technique-{label}"), label, kit)
        .w(0.0)
        .grow(1.0)
        .h(TILE_HEIGHT)
        .items_center()
        .justify_between()
        .pl(TILE_PADDING.0)
        .pr(TILE_PADDING.1)
        .radius(TILE_RADIUS)
        .fill(fill)
        .border(1.0, border)
        .hover_border(chrome.strong_border)
        .checked(state != TileState::Off)
        .child(frame_text(label.to_string(), 11.8, 400.0, ink));
    if !action.keys.is_empty() {
        button = button.child(key_cap(action.keys, cap));
    }
    // The open lens's tile stays pressable, to close it.
    match status.blocked.filter(|_| state != TileState::Current) {
        Some(reason) => disabled_unless(button, false).help(reason),
        None => button
            .help(tooltip(action))
            .on_press(move |s: &mut AppState, tx: &mut Tx| s.run_key_command(command, tx)),
    }
}

/// "Palm mute (P)".
fn tooltip(action: &Action) -> String {
    let label = action.label.trim_end_matches('…');
    match action.keys {
        "" => label.to_string(),
        keys => format!("{label} ({})", key_names(keys)),
    }
}

fn legend(kit: &Kit, chrome: &ChromeColors) -> El {
    let faint = chrome.faint_text;
    let strong = kit.c.text_base;
    let line = |lead: El, text: &str| {
        rune::row()
            .items_center()
            .gap(SPACE_4)
            .child(lead)
            .child(frame_text(text, 10.8, 400.0, faint))
    };
    let swatch = rune::el()
        .size(SWATCH, SWATCH)
        .radius(SWATCH_RADIUS)
        .fill(chrome.accent);
    rune::col()
        .key("palette-legend")
        .shrink_by(0.0)
        .mx(SPACE_12)
        .py(SPACE_8)
        .gap(SPACE_4)
        .border_sides([1.0, 0.0, 0.0, 0.0], kit.c.border_base)
        .child(line(swatch, "Orange is on the cursor note."))
        .child(line(
            frame_text("…", 10.8, 600.0, strong),
            "opens a lens next to the note.",
        ))
}
