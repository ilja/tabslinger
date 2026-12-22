//! Every key, by group, on one sheet (`?`).

use rune::{Cx, El};
use rune_kit::{Dialog, Kit};
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_4, SPACE_8, SPACE_16, frame_text, key_cap, key_cap_width,
    section_label,
};

use crate::app_state::AppState;
use crate::shell::Popup;
use crate::shell::actions::{Group, in_group};

const WIDTH: f32 = 1040.0;
const HEIGHT: f32 = 600.0;
/// Room kept around the sheet in a small window.
const MARGIN: f32 = 48.0;
/// Below this sheet width the four columns become two.
const FOUR_COLUMNS: f32 = 900.0;
/// The narrowest column of keys, and the least room between a key and its meaning.
const CAP_WIDTH: f32 = 74.0;
const CAP_GAP: f32 = SPACE_4;
const ROW_HEIGHT: f32 = 21.0;

/// One block of the sheet: a heading and lines of key and meaning.
struct Block {
    name: &'static str,
    rows: Vec<(String, String)>,
}

impl Block {
    fn of(name: &'static str, groups: &[Group]) -> Self {
        let actions = groups.iter().flat_map(|&group| in_group(group));
        let rows = actions
            .filter(|action| !action.keys.is_empty())
            .map(|action| {
                let label = action.label.trim_end_matches('…');
                (action.keys.to_string(), label.to_string())
            })
            .collect();
        Self { name, rows }
    }

    /// Keys that are not actions of their own, or that one line says for many.
    fn listed(name: &'static str, rows: &[(&str, &str)]) -> Self {
        let rows = rows
            .iter()
            .map(|&(keys, label)| (keys.to_string(), label.to_string()))
            .collect();
        Self { name, rows }
    }

    fn and(mut self, more: Block) -> Self {
        self.rows.extend(more.rows);
        self
    }
}

/// The blocks in their four columns.
fn columns() -> [Vec<Block>; 4] {
    [
        vec![
            Block::of("File", &[Group::File]),
            Block::of("Edit", &[Group::History, Group::Edit]),
            Block::of("Song and track", &[Group::Song, Group::Track]),
            Block::of("Bar", &[Group::Bar]),
            Block::of("View", &[Group::View, Group::Help]),
        ],
        vec![
            Block::listed(
                "Notes and cursor",
                &[
                    ("0–9", "Fret"),
                    ("← →", "Beat"),
                    ("↑ ↓", "String"),
                    ("⇧← →", "Select beats"),
                    ("Esc", "Clear selection"),
                    ("⇧A S D G H", "Chord note on a string"),
                    ("A S D F G H", "Move fret to string"),
                ],
            ),
            Block::listed("Note length", &[("⌃1–8", "Whole to 128th")])
                .and(Block::of("Rhythm", &[Group::Rhythm])),
            Block::listed("Voice", &[("⌃⌥1–4", "Voice 1 to 4")]),
            Block::of("Play", &[Group::Play]),
        ],
        vec![
            Block::of("Left hand", &[Group::LeftHand]),
            Block::of("Fingering", &[Group::Fingering]),
            Block::of("Marks", &[Group::Marks]),
        ],
        vec![
            Block::of("Right hand", &[Group::RightHand]),
            Block::of("Volume and wah", &[Group::Controls]),
        ],
    ]
}

/// Mount the sheet, when open, into `layer`.
pub fn key_sheet(state: &AppState, cx: &mut Cx<AppState>, layer: &mut Vec<El>) {
    if !matches!(state.popup, Some(Popup::Keys)) {
        return;
    }
    let kit = state.appearance.kit();
    let chrome = state.appearance.chrome();
    let (window_width, window_height) = cx.window_size();
    let width = WIDTH.min(window_width - MARGIN);
    let height = HEIGHT.min(window_height - MARGIN);
    let [first, second, third, fourth] = columns();
    let columns = if width >= FOUR_COLUMNS {
        vec![first, second, third, fourth]
    } else {
        let left = first.into_iter().chain(second).collect();
        let right = third.into_iter().chain(fourth).collect();
        vec![left, right]
    };
    let columns = columns.into_iter().map(|blocks| {
        let cap_width = cap_width(&blocks);
        rune::col().w(0.0).grow(1.0).gap(SPACE_8).children(
            blocks
                .into_iter()
                .map(|block| block_view(&block, cap_width, kit, chrome)),
        )
    });
    let body = rune::row()
        .key("key-sheet")
        .w_full()
        .items_start()
        .gap(SPACE_16)
        .children(columns);
    Dialog::new("keys", "Keyboard Shortcuts")
        .open(true)
        .width(width)
        .height(height)
        .body_padded(true)
        .body_scrollable(true)
        .child(body)
        .on_close(AppState::close_popup)
        .build(kit, layer);
}

/// The room for the keys of one column of the sheet.
fn cap_width(blocks: &[Block]) -> f32 {
    let caps = blocks.iter().flat_map(|block| &block.rows);
    let widest = caps
        .map(|(keys, _)| key_cap_width(keys))
        .fold(0.0, f32::max);
    (widest + CAP_GAP - SPACE_8).ceil().max(CAP_WIDTH)
}

fn block_view(block: &Block, cap_width: f32, kit: &Kit, chrome: &ChromeColors) -> El {
    let rows = block.rows.iter().map(|(keys, label)| {
        rune::row()
            .h(ROW_HEIGHT)
            .w_full()
            .items_center()
            .gap(SPACE_8)
            .child(
                rune::row()
                    .key(format!("key-room:{keys}"))
                    .w(cap_width)
                    .shrink_by(0.0)
                    .child(key_cap(keys, KeyCapColors::of(chrome)).key(format!("key-cap:{keys}"))),
            )
            .child(frame_text(label.clone(), 12.0, 400.0, kit.c.text_base).truncate())
    });
    rune::col()
        .w_full()
        .gap(SPACE_4)
        .child(section_label(block.name, kit.c.text_muted))
        .child(rune::col().w_full().children(rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::actions::actions;
    use rune::{App, Env};

    #[test]
    fn every_key_of_an_action_is_on_the_sheet() {
        let shown: Vec<(String, String)> = columns()
            .into_iter()
            .flatten()
            .flat_map(|block| block.rows)
            .collect();
        for action in actions().filter(|action| !action.keys.is_empty()) {
            let summed = matches!(action.group, Group::Length | Group::Voice);
            let listed = shown.iter().any(|(keys, _)| keys == action.keys);
            assert!(summed || listed, "{}", action.id);
        }
    }

    #[test]
    fn a_column_of_keys_is_as_wide_as_its_longest_key() {
        tabslinger_ui::register_bundled_fonts();
        let window = crate::WINDOW_SIZE;
        let mut rt = App::new(crate::app_spec()).headless_runtime(window, Env::new(false, 1.0));
        rt.frame(0.0);
        rt.update(|state, _| state.popup = Some(Popup::Keys));
        rt.frame(0.0);
        let centre = |key: String| rt.find(&key).unwrap_or_else(|| panic!("no {key}")).0;
        for (keys, _) in columns().into_iter().flatten().flat_map(|block| block.rows) {
            // The cap starts where its room does, so the centres tell how wide the room is.
            let cap = key_cap_width(&keys);
            let left = centre(format!("key-cap:{keys}")) - cap / 2.0;
            let room = 2.0 * (centre(format!("key-room:{keys}")) - left);
            assert!(
                cap + CAP_GAP <= room + SPACE_8 + 0.5,
                "{keys}: {cap} in {room}"
            );
        }
    }
}
