//! The playability notes of the song: their count in the status bar, and the list that takes
//! the cursor to each.

use std::rc::Rc;

use rune::{El, ScrollSpec, Tx};
use rune_kit::{Placement, Popover};
use tabslinger_core::{
    Cursor, DocumentId, OpenDocument, PlayabilityWarning, Revision, Song, Touched,
    playability_warnings,
};
use tabslinger_ui::{SPACE_4, SPACE_8, SPACE_12, bar_button, frame_text};

use crate::app_state::AppState;
use crate::shell::Popup;

/// The status bar item that the list opens from.
pub const COUNT_KEY: &str = "status-playability";
const WIDTH: f32 = 440.0;
const LIST_HEIGHT: f32 = 280.0;

/// The warnings of the whole song, checked once per document revision.
#[derive(Debug, Default)]
pub struct Playability {
    of: Option<(DocumentId, Revision)>,
    pub warnings: Rc<[PlayabilityWarning]>,
}

impl Playability {
    pub fn follow(&mut self, open: &OpenDocument) {
        let now = (open.id(), open.document().revision());
        if self.of != Some(now) {
            self.of = Some(now);
            let song = open.document().song();
            self.warnings = playability_warnings(song, &Touched::AllBars).into();
        }
    }

    /// "2 playability notes"; None without any.
    pub fn count_text(&self) -> Option<String> {
        match self.warnings.len() {
            0 => None,
            1 => Some("1 playability note".to_string()),
            count => Some(format!("{count} playability notes")),
        }
    }
}

/// The warning's place as the list names it; the track only when there are several.
fn place(song: &Song, warning: &PlayabilityWarning) -> String {
    let bar = warning.bar as usize - 1;
    let denominator = i128::from(song.bars[bar].meter.denominator);
    let beat = warning.pos.numer() * denominator / warning.pos.denom() + 1;
    let place = format!("Bar {} · beat {beat}", warning.bar);
    if song.tracks.len() > 1 {
        format!("{} · {place}", song.tracks[warning.track as usize - 1].name)
    } else {
        place
    }
}

/// The cursor on the warning's beat, on the string of its first note.
fn cursor_at(song: &Song, warning: &PlayabilityWarning, string: u8) -> Cursor {
    let (track, bar, voice) = (
        warning.track as usize - 1,
        warning.bar as usize - 1,
        warning.voice as usize - 1,
    );
    let beats = &song.tracks[track].bars[bar].voices[voice];
    let note = beats
        .beat_at(warning.pos)
        .and_then(|index| beats.beats[index].content.notes().next());
    Cursor {
        track,
        bar,
        voice,
        pos: warning.pos,
        string: note.map_or(string, |note| note.string),
    }
}

impl AppState {
    /// Put the cursor where `warning` is and show it.
    pub fn go_to_warning(&mut self, warning: &PlayabilityWarning, tx: &mut Tx) {
        self.close_popup();
        self.apply_lens_or_report();
        let string = self.open.session().cursor().string;
        let cursor = cursor_at(self.open.document().song(), warning, string);
        self.open.session_mut().set_cursor(cursor);
        self.refresh_score();
        self.scroll_to_bar(cursor.bar, tx);
    }
}

/// Mount the list, when open, into `layer`.
pub fn playability_list(state: &AppState, layer: &mut Vec<El>) {
    if !matches!(state.popup, Some(Popup::Warnings)) {
        return;
    }
    let kit = state.appearance.kit();
    let song = state.open.document().song();
    let rows = state
        .playability
        .warnings
        .iter()
        .enumerate()
        .map(|(index, warning)| {
            let place = place(song, warning);
            let chosen = warning.clone();
            bar_button(&format!("warning-{index}"), &place, kit)
                .w_full()
                .px(SPACE_8)
                .py(SPACE_4)
                .on_press(move |s: &mut AppState, tx: &mut Tx| s.go_to_warning(&chosen, tx))
                .child(
                    rune::col()
                        .w_full()
                        .gap(SPACE_4)
                        .child(frame_text(place, 12.0, 650.0, kit.c.text_base))
                        .child(
                            frame_text(warning.message.clone(), 12.0, 400.0, kit.c.text_muted)
                                .wrap()
                                .w_full(),
                        ),
                )
        });
    let list = rune::col()
        .key("warning-list")
        .w_full()
        .max_h(LIST_HEIGHT)
        .scroll(ScrollSpec::default())
        .gap(SPACE_4)
        .children(rows);
    Popover::new("playability")
        .anchor_key(COUNT_KEY)
        .open(true)
        .placement(Placement::TopStart)
        .label("Playability notes")
        .width(WIDTH)
        .padding(SPACE_12 - SPACE_4)
        .child(list)
        .on_close(AppState::close_popup)
        .build_overlay(kit, layer);
}
