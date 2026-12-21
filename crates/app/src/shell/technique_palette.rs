//! The technique palette: the note under the cursor, the groups of techniques and the legend.

use rune::{El, ScrollSpec, Tx};
use rune_kit::Kit;
use tabslinger_core::CursorReadout;
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_4, SPACE_8, SPACE_12, bar_button, frame_text, key_cap,
    section_label,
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

/// How a technique stands on the cursor note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the techniques arrive with their commands")
)]
enum TileState {
    Off,
    /// On the note.
    Lit,
    /// Being edited.
    Current,
}

/// One tile of the palette.
struct Technique {
    label: &'static str,
    key: &'static str,
    state: fn(&CursorReadout) -> TileState,
    action: fn(&mut AppState, &mut Tx),
}

struct TechniqueGroup {
    name: &'static str,
    entries: &'static [Technique],
}

/// The palette's content, one entry a line.
const GROUPS: &[TechniqueGroup] = &[];

pub fn technique_palette(readout: &CursorReadout, kit: &Kit, chrome: &ChromeColors) -> El {
    palette(GROUPS, readout, kit, chrome)
}

fn palette(
    groups: &[TechniqueGroup],
    readout: &CursorReadout,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    let list = rune::col()
        .key("technique-list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .pt(TOP_PADDING)
        .px(SPACE_12)
        .child(header(kit, chrome))
        .child(cursor_card(readout, kit, chrome))
        .children(
            groups
                .iter()
                .map(|group| technique_group(group, readout, kit, chrome)),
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
        .child(frame_text(readout.value_text(), 11.5, 400.0, muted))
}

fn technique_group(
    group: &TechniqueGroup,
    readout: &CursorReadout,
    kit: &Kit,
    chrome: &ChromeColors,
) -> El {
    let rows = group.entries.chunks(2).map(|pair| {
        let tiles = pair
            .iter()
            .map(|technique| tile(technique, readout, kit, chrome));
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
        .child(section_label(group.name, kit.c.text_muted))
        .children(rows)
}

fn tile(technique: &Technique, readout: &CursorReadout, kit: &Kit, chrome: &ChromeColors) -> El {
    let state = (technique.state)(readout);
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
    let action = technique.action;
    bar_button(
        &format!("technique-{}", technique.label),
        technique.label,
        kit,
    )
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
    .on_press(move |s: &mut AppState, tx: &mut Tx| action(s, tx))
    .child(frame_text(technique.label, 11.8, 400.0, ink))
    .child(key_cap(technique.key, cap))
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
    use rune::{App, AppSpec, Env, Runtime};

    const SAMPLE: &[TechniqueGroup] = &[TechniqueGroup {
        name: "Right hand",
        entries: &[
            Technique {
                label: "Palm mute",
                key: "P",
                state: |_| TileState::Lit,
                action: |s, _| s.toggle_agent_edits(),
            },
            Technique {
                label: "Let ring",
                key: "L",
                state: |_| TileState::Current,
                action: |_, _| {},
            },
            Technique {
                label: "Accent",
                key: ">",
                state: |_| TileState::Off,
                action: |_, _| {},
            },
        ],
    }];

    #[test]
    fn a_table_entry_draws_a_tile_that_runs_its_action() {
        let spec = AppSpec::new("test", (256.0, 500.0), AppState::blank, |s, _| {
            let readout = s.readout();
            palette(SAMPLE, &readout, s.appearance.kit(), s.appearance.chrome())
        });
        let mut rt: Runtime<AppState> =
            App::new(spec).headless_runtime((256.0, 500.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("technique-Palm mute").expect("the tile");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        assert!(!rt.state.allow_agent_edits);
    }
}
