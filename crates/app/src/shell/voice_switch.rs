//! The switch between the four voices, at the end of the toolbar while voices are on.

use rune::{El, Tx};
use rune_kit::Kit;
use tabslinger_ui::{
    ChromeColors, KeyCapColors, SPACE_4, SPACE_8, bar_button, key_cap, key_names, mono_text,
    section_label,
};

use crate::app_state::AppState;
use crate::shell::actions::action;

const GROUP_HEIGHT: f32 = 36.0;
const GROUP_RADIUS: f32 = 8.0;
const BUTTON_SIZE: f32 = 24.0;
const BUTTON_RADIUS: f32 = 5.0;
const EMPTY_DASH: (f32, f32) = (3.0, 2.0);
const VOICES: usize = 4;

/// Which voice the cursor is in, and which voices of its bar hold notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceSwitch {
    pub current: usize,
    pub has_notes: [bool; VOICES],
}

impl VoiceSwitch {
    /// None while the song has one voice.
    pub fn of(state: &AppState) -> Option<Self> {
        let session = state.open.session();
        let song = session.document().song();
        if !song.voices_enabled {
            return None;
        }
        let cursor = session.cursor();
        let voices = &song.tracks[cursor.track].bars[cursor.bar].voices;
        let has_notes = std::array::from_fn(|voice| {
            let beats = voices.get(voice).map(|voice| &voice.beats);
            beats.is_some_and(|beats| {
                beats
                    .iter()
                    .any(|beat| beat.content.notes().next().is_some())
            })
        });
        Some(Self {
            current: cursor.voice,
            has_notes,
        })
    }
}

pub fn voice_switch(voices: VoiceSwitch, compact: bool, kit: &Kit, chrome: &ChromeColors) -> El {
    let mut group = rune::row()
        .key("voice-switch")
        .h(GROUP_HEIGHT)
        .shrink_by(0.0)
        .items_center()
        .gap(SPACE_4)
        .px(SPACE_8)
        .radius(GROUP_RADIUS)
        .fill(chrome.control_fill)
        .border(1.0, chrome.control_border);
    if !compact {
        group = group.child(section_label("Voice", kit.c.text_muted).mr(SPACE_4));
    }
    group = group.children((0..VOICES).map(|voice| button(voice, voices, kit, chrome)));
    if !compact {
        group = group.child(key_cap("⌃⌥1–4", KeyCapColors::of(chrome)).ml(SPACE_4));
    }
    group
}

fn button(voice: usize, voices: VoiceSwitch, kit: &Kit, chrome: &ChromeColors) -> El {
    let number = voice + 1;
    let id = format!("voice-{number}");
    let entry = action(&id);
    let current = voices.current == voice;
    let filled = voices.has_notes[voice];
    let held = if filled { "has notes" } else { "empty" };
    let ink = if current {
        chrome.panel
    } else if filled {
        kit.c.text_base
    } else {
        kit.c.text_muted
    };
    let button = bar_button(&id, &entry.label, kit)
        .size(BUTTON_SIZE, BUTTON_SIZE)
        .center()
        .radius(BUTTON_RADIUS)
        .checked(current)
        .help(format!(
            "{} ({}), {held}",
            entry.label,
            key_names(entry.keys)
        ))
        .on_press(move |s: &mut AppState, tx: &mut Tx| s.run_action(&entry.run, tx))
        .child(mono_text(number.to_string(), 12.0, 700.0, ink));
    if current {
        button.fill(kit.c.text_base).hover_fill(kit.c.text_base)
    } else if filled {
        button.border(1.0, chrome.strong_border)
    } else {
        button
            .border(1.0, chrome.strong_border)
            .border_dash(EMPTY_DASH.0, EMPTY_DASH.1)
    }
}
