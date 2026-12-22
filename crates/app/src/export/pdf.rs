//! The score on paper: File > Export PDF… and File > Print….

use std::path::PathBuf;

use rune::{El, FileDialogOptions, FileDialogResult, PaperSize, PrintJob, PrintOutcome, Tx};
use rune_kit::{Button, ButtonVariant, Dialog, Kit, SegmentedControl};
use tabslinger_core::DocumentId;
use tabslinger_mcp::write_atomic;
use tabslinger_pdf::{BundledFonts, Paper, score_pdf};
use tabslinger_ui::{BRAVURA, INTER, INTER_SEMIBOLD, PLEX_MONO, SPACE_8, SPACE_12, frame_text};

use super::with_extension;
use crate::app_state::AppState;

const EXTENSION: &str = "pdf";
const DIALOG_WIDTH: f32 = 380.0;
const LABEL_WIDTH: f32 = 90.0;

impl AppState {
    /// File > Export PDF….
    pub fn show_pdf_export(&mut self) {
        if self.has_modal() {
            return;
        }
        self.apply_lens_or_report();
        self.popup = None;
        self.pdf_dialog = true;
    }

    fn close_pdf_export(&mut self) {
        self.pdf_dialog = false;
    }

    /// The shown track as a PDF on the paper of the settings.
    fn pdf(&self) -> Result<Vec<u8>, String> {
        let fonts = BundledFonts {
            music: BRAVURA,
            mono: PLEX_MONO,
            sans: INTER,
            sans_bold: INTER_SEMIBOLD,
        };
        let track = self.open.session().cursor().track;
        let song = self.open.document().song();
        score_pdf(song, track, &self.open.name(), self.settings.paper, fonts)
    }

    /// The dialog's button: ask where, then write.
    fn choose_pdf_file(&mut self, tx: &mut Tx) {
        let asked_for = self.open.id();
        let name = format!("{}.{EXTENSION}", self.open.name());
        let options = FileDialogOptions {
            title: "Export PDF".into(),
            file_name: Some(name.replace(['/', ':'], "-")),
            ..FileDialogOptions::default()
        }
        .filter("PDF Document", &[EXTENSION])
        .confirm_label("Export");
        tx.save_file(options, move |state: &mut AppState, result, tx| {
            state.pdf_file_chosen(asked_for, result, tx);
        });
    }

    fn pdf_file_chosen(&mut self, asked_for: DocumentId, result: FileDialogResult, tx: &mut Tx) {
        let chosen = match result {
            Ok(Some(chosen)) => chosen,
            Ok(None) => return,
            Err(error) => return self.report(Some(error.to_string()), tx),
        };
        // Another song was opened behind the panel, or the dialog was closed.
        if self.open.id() != asked_for || !self.pdf_dialog {
            return;
        }
        let path = with_extension(&chosen, EXTENSION);
        // The panel asked about replacing the chosen name, not the one with the extension.
        if path != chosen && path.exists() {
            let reason = "A file with that name exists. Choose it in the panel to replace it.";
            return self.report(Some(reason.into()), tx);
        }
        self.close_pdf_export();
        self.write_pdf(path);
    }

    pub(super) fn write_pdf(&mut self, path: PathBuf) {
        let written = self
            .pdf()
            .and_then(|pdf| write_atomic(&path, &pdf).map_err(|error| error.to_string()));
        if let Err(reason) = written {
            self.show_file_error("export", &path, reason);
        }
    }

    /// File > Print…: the system's print panel with the same pages.
    pub fn print_score(&mut self, tx: &mut Tx) {
        if self.has_modal() {
            return;
        }
        self.apply_lens_or_report();
        self.popup = None;
        let paper = match self.settings.paper {
            Paper::A4 => PaperSize::A4,
            Paper::Letter => PaperSize::Letter,
        };
        let printed = self.pdf().and_then(|pdf| {
            let job = PrintJob::pdf(pdf)
                .job_name(self.open.name())
                .paper_size(paper);
            job.print().map_err(|error| error.to_string())
        });
        self.print_done(printed, tx);
    }

    fn print_done(&mut self, printed: Result<PrintOutcome, String>, tx: &mut Tx) {
        let problem = match printed {
            Ok(outcome) if outcome.is_unsupported() => {
                Some("Printing is not available here.".into())
            }
            Ok(_) => None,
            Err(reason) => Some(reason),
        };
        // Without a problem, an error of the lens that was left stays to be read.
        if problem.is_some() {
            self.report(problem, tx);
        }
    }
}

/// Mount the dialog, when open, into `layer`.
pub fn pdf_dialog_view(state: &AppState, layer: &mut Vec<El>) {
    if !state.pdf_dialog {
        return;
    }
    let kit = state.appearance.kit();
    Dialog::new("export-pdf", "Export PDF")
        .open(true)
        .width(DIALOG_WIDTH)
        .fit()
        .body_padded(true)
        .child(paper_choice(state, kit))
        .footer(buttons(kit))
        .on_close(AppState::close_pdf_export)
        .build(kit, layer);
}

fn paper_choice(state: &AppState, kit: &Kit) -> El {
    let chosen = Paper::ALL
        .iter()
        .position(|&paper| paper == state.settings.paper);
    let control = SegmentedControl::new(&Paper::ALL.map(Paper::label), chosen)
        .label("Paper")
        .fit()
        .on_pick(|state: &mut AppState, index: usize, _: &mut Tx| {
            state.change_settings(|settings| settings.paper = Paper::ALL[index]);
        })
        .build(kit);
    rune::row()
        .w_full()
        .items_center()
        .gap(SPACE_12)
        .child(frame_text("Paper", 13.0, 400.0, kit.c.text_muted).w(LABEL_WIDTH))
        .child(control)
}

fn buttons(kit: &Kit) -> El {
    rune::row()
        .gap(SPACE_8)
        .child(
            Button::new("Cancel")
                .variant(ButtonVariant::Ghost)
                .on_press(AppState::close_pdf_export)
                .build(kit)
                .key("export-pdf-cancel"),
        )
        .child(
            Button::new("Export…")
                .variant(ButtonVariant::Contrast)
                .on_press(|state: &mut AppState, tx: &mut Tx| state.choose_pdf_file(tx))
                .build(kit)
                .key("export-pdf-choose")
                .default_button(),
        )
}

#[cfg(test)]
mod tests {
    use rune::{App, Env, Runtime};

    use super::*;
    use crate::app_spec;
    use crate::test_dir::TestDir;

    fn runtime() -> Runtime<AppState> {
        let mut rt = App::new(app_spec()).headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    fn settle(rt: &mut Runtime<AppState>) {
        for _ in 0..60 {
            rt.frame(1.0 / 60.0);
        }
    }

    #[test]
    fn the_dialog_writes_the_song_on_the_chosen_paper() {
        let dir = TestDir::new();
        let mut rt = runtime();
        rt.update(|state, _| {
            state.show_pdf_export();
            state.change_settings(|settings| settings.paper = Paper::Letter);
        });
        settle(&mut rt);
        rt.click("export-pdf-choose");
        settle(&mut rt);
        rt.resolve_file_dialog(Some(dir.path().join("song")))
            .expect("a file panel is up");
        settle(&mut rt);
        assert!(!rt.state.pdf_dialog);
        let pdf = std::fs::read(dir.path().join("song.pdf")).expect("the file");
        assert!(pdf.starts_with(b"%PDF-"));
        let page = b"/MediaBox[0 0 612 792]";
        assert!(pdf.windows(page.len()).any(|part| part == page));
    }

    #[test]
    fn a_print_without_a_problem_keeps_the_error_that_shows() {
        let mut state = AppState::default();
        state.report_until_a_key("The lens could not be applied".into());
        let mut rt = runtime();
        rt.state = state;
        rt.update(|state, tx| state.print_done(Ok(PrintOutcome::Cancelled), tx));
        assert!(rt.state.status_error.is_some());
        rt.update(|state, tx| state.print_done(Ok(PrintOutcome::Unsupported), tx));
        let message = &rt.state.status_error.as_ref().expect("an error").message;
        assert_eq!(message, "Printing is not available here.");
    }

    #[test]
    fn a_file_that_cannot_be_written_says_why() {
        let dir = TestDir::new();
        let mut rt = runtime();
        let path = dir.path().join("missing/song.pdf");
        rt.update(move |state, _| state.write_pdf(path));
        let error = rt.state.files.error.as_ref().expect("an error");
        assert_eq!(error.title, "Couldn’t export “song.pdf”");
    }
}
