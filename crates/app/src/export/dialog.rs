//! The export dialog: what to write, then the progress and the outcome.

use rune::{El, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, Progress, SegmentedControl};
use tabslinger_sound::BitDepth;
use tabslinger_ui::{SPACE_8, SPACE_12, frame_text};

use super::{ExportJob, Outcome};
use crate::app_state::AppState;

const DIALOG_WIDTH: f32 = 420.0;
const LABEL_WIDTH: f32 = 90.0;

/// Mount the dialog, when open, into `layer`.
pub fn export_dialog_view(state: &AppState, layer: &mut Vec<El>) {
    if !state.export.open {
        return;
    }
    let kit = state.appearance.kit();
    let (body, footer) = match &state.export.job {
        Some(job) => job_view(job, kit),
        None => (choices(state, kit), buttons(state, kit)),
    };
    Dialog::new("export", "Export Audio")
        .open(true)
        .width(DIALOG_WIDTH)
        .fit()
        .body_padded(true)
        .child(body)
        .footer(footer)
        .on_close(AppState::close_export)
        .build(kit, layer);
}

fn choices(state: &AppState, kit: &Kit) -> El {
    let choice = state.export.choice;
    let has_selection = state.open.session().selection().is_some();
    let ranges: &[&str] = if has_selection {
        &["Whole song", "Selection"]
    } else {
        &["Whole song"]
    };
    let range = SegmentedControl::new(ranges, Some(usize::from(choice.selection)))
        .label("Range")
        .fit()
        .on_pick(|state: &mut AppState, index: usize, _: &mut Tx| {
            state.export.choice.selection = index == 1;
        })
        .build(kit);
    let depths = [BitDepth::Sixteen, BitDepth::TwentyFour];
    let selected = depths.iter().position(|&depth| depth == choice.depth);
    let depth = SegmentedControl::new(&["16-bit", "24-bit"], selected)
        .label("Format")
        .fit()
        .on_pick(move |state: &mut AppState, index: usize, _: &mut Tx| {
            if let Some(&depth) = depths.get(index) {
                state.export.choice.depth = depth;
            }
        })
        .build(kit);
    let field = |label: &str, control: El| {
        rune::row()
            .w_full()
            .items_center()
            .gap(SPACE_12)
            .child(frame_text(label.to_string(), 13.0, 400.0, kit.c.text_muted).w(LABEL_WIDTH))
            .child(control)
    };
    rune::col()
        .w_full()
        .gap(SPACE_12)
        .child(field("Range", range))
        .child(field("WAV", depth))
}

fn buttons(state: &AppState, kit: &Kit) -> El {
    rune::row()
        .gap(SPACE_8)
        .child(button("Cancel", "export-cancel", ButtonVariant::Ghost, kit))
        .child(
            Button::new("Export…")
                .variant(ButtonVariant::Contrast)
                .on_press(|state: &mut AppState, tx: &mut Tx| state.choose_export_file(tx))
                .build(state.appearance.kit())
                .key("export-choose")
                .default_button(),
        )
}

/// The progress of a running export, or how it ended.
fn job_view(job: &ExportJob, kit: &Kit) -> (El, El) {
    let name = job
        .path
        .file_name()
        .unwrap_or(job.path.as_os_str())
        .to_string_lossy();
    let line = |text: String| frame_text(text, 13.0, 400.0, kit.c.text_base).truncate();
    let close = button("Close", "export-cancel", ButtonVariant::Contrast, kit);
    match job.outcome() {
        None => {
            let body = rune::col()
                .key("export-progress")
                .w_full()
                .gap(SPACE_8)
                .child(line(format!("Writing {name}…")))
                .child(Progress::new(Some(job.progress() as f32)).build(kit));
            let cancel = button("Cancel", "export-cancel", ButtonVariant::Neutral, kit);
            (body, cancel)
        }
        Some(Outcome::Done(seconds)) => {
            let whole = seconds.round() as u64;
            let length = format!("{}:{:02}", whole / 60, whole % 60);
            (line(format!("Wrote {name}, {length}.")), close)
        }
        Some(Outcome::Cancelled) => (line("The export was cancelled.".into()), close),
        Some(Outcome::Failed(reason)) => {
            let message = frame_text(
                format!("Couldn’t write {name}: {reason}"),
                13.0,
                400.0,
                kit.c.danger.fg,
            )
            .wrap()
            .w_full();
            (message, close)
        }
    }
}

/// A button that closes the dialog.
fn button(label: &str, key: &str, variant: ButtonVariant, kit: &Kit) -> El {
    Button::new(label)
        .variant(variant)
        .on_press(AppState::close_export)
        .build(kit)
        .key(key)
}
