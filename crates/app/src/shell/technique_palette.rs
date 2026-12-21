//! The technique palette: the note under the cursor, the groups of techniques and the legend.
//! A tile presses the editor key that the keyboard would.

use rune::{El, ScrollSpec, Tx};
use rune_kit::Kit;
use tabslinger_core::{
    Attack, CursorReadout, EditorKey, LensKind, LensTargets, Toggle, technique_status,
};
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_4, SPACE_8, SPACE_12, bar_button, disabled_unless,
    frame_text, key_cap, section_label,
};

use crate::app_state::AppState;

pub const PALETTE_WIDTH: f32 = 256.0;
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

/// One tile of the palette: a click presses `command`, as the key in `cap` does.
struct Tile {
    label: &'static str,
    /// The key's name; empty for a technique with no key.
    cap: &'static str,
    command: EditorKey,
}

const fn toggle(label: &'static str, cap: &'static str, toggle: Toggle) -> Tile {
    Tile {
        label,
        cap,
        command: EditorKey::Toggle(toggle),
    }
}

const fn lens(label: &'static str, cap: &'static str, lens: LensKind) -> Tile {
    Tile {
        label,
        cap,
        command: EditorKey::Lens(lens),
    }
}

/// The palette's content, one entry a line.
const GROUPS: &[(&str, &[Tile])] = &[
    (
        "Left hand",
        &[
            toggle("Hammer / pull", "H", Toggle::HammerPull),
            lens("Slide…", "S", LensKind::Slide),
            lens("Bend…", "B", LensKind::Bend),
            toggle("Vibrato", "V", Toggle::Vibrato),
            toggle("Trill", "⇧T", Toggle::Trill),
            lens("Grace…", "G", LensKind::Grace),
            lens("Harmonic…", "N", LensKind::Harmonic),
            toggle("Tap", "A", Toggle::Attack(Attack::Tap)),
        ],
    ),
    (
        "Right hand",
        &[
            toggle("Palm mute", "P", Toggle::PalmMute),
            toggle("Let ring", "L", Toggle::LetRing),
            toggle("Dead note", "X", Toggle::Dead),
            toggle("Ghost note", "O", Toggle::Ghost),
            toggle("Slap", "K", Toggle::Attack(Attack::Slap)),
            toggle("Pop", "⇧K", Toggle::Attack(Attack::Pop)),
            toggle("Strum", "U", Toggle::Strum),
            lens("Rasgueado", "⇧U", LensKind::Rasgueado),
            toggle("Accent", ">", Toggle::Accent),
            toggle("Staccato", "'", Toggle::Staccato),
            toggle("Tremolo pick", "⇧R", Toggle::TremoloPicking),
            lens("Whammy…", "W", LensKind::Whammy),
        ],
    ),
    (
        "Fingering",
        &[
            lens("Left 1 2 3 4", "F", LensKind::LeftFinger),
            lens("Right p i m a", "⇧F", LensKind::RightFinger),
        ],
    ),
    (
        "Marks",
        &[
            lens("Dynamic…", "D", LensKind::Dynamic),
            toggle("Hairpin", "<", Toggle::Hairpin),
            toggle("Fermata", "M", Toggle::Fermata),
            lens("Chord name…", "", LensKind::ChordName),
            lens("Text…", "", LensKind::Text),
        ],
    ),
];

/// What the palette shows.
pub struct Palette<'a> {
    pub readout: &'a CursorReadout,
    pub targets: &'a LensTargets,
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
        .child(cursor_card(shown.readout, kit, chrome))
        .children(
            GROUPS
                .iter()
                .map(|&(name, tiles)| technique_group(name, tiles, shown, kit, chrome)),
        );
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

fn technique_group(
    name: &str,
    tiles: &[Tile],
    shown: &Palette,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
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
        .child(section_label(name, kit.c.text_muted))
        .children(rows)
}

fn tile(entry: &Tile, shown: &Palette, kit: &Kit, chrome: &ChromeColors) -> El {
    let status = technique_status(entry.command, shown.targets);
    let state = if shown.open.map(EditorKey::Lens) == Some(entry.command) {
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
    let command = entry.command;
    let mut button = bar_button(&format!("technique-{}", entry.label), entry.label, kit)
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
        .child(frame_text(entry.label, 11.8, 400.0, ink));
    if !entry.cap.is_empty() {
        button = button.child(key_cap(entry.cap, cap));
    }
    // The open lens's tile stays pressable, to close it.
    match status.blocked.filter(|_| state != TileState::Current) {
        Some(reason) => disabled_unless(button, false).help(reason),
        None => button.on_press(move |s: &mut AppState, tx: &mut Tx| s.press_key(command, tx)),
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

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, KeyEvent, Mods};

    #[test]
    fn every_tile_presses_what_its_key_would() {
        for tile in GROUPS.iter().flat_map(|(_, tiles)| tiles.iter()) {
            if tile.cap.is_empty() {
                continue;
            }
            let (text, mods) = match tile.cap.strip_prefix('⇧') {
                Some(letter) => (letter.to_string(), Mods::SHIFT),
                None => (tile.cap.to_ascii_lowercase(), Mods::NONE),
            };
            let event = KeyEvent {
                key: Key::Text(text),
                mods,
            };
            assert_eq!(
                tabslinger_ui::editor_key(&event),
                Some(tile.command),
                "{}",
                tile.label
            );
        }
    }
}
