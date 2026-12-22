//! The Song Settings and Bar Settings dialogs: what they hold, and applying it on OK.

#[cfg(test)]
mod tests;
mod view;

pub use view::song_dialog_view;

use rune::TextEdit;
use rune_kit::SelectState;
use tabslinger_core::{
    Author, BarDraft, BarId, BarValues, Command, DocumentId, EndSign, InvalidEntry, KeepOnRetune,
    Key, MeterDraft, RepeatDraft, Song, SongDraft, StartSign, Swing, TimeSignature, TrackId,
    TrackSound, TuningDraft, TuningPreset, pitch_name, unfit_message,
};

use crate::app_state::AppState;

/// The dialogs about the song: at most one form, and the report after a retune.
#[derive(Debug, Default)]
pub struct SongDialogs {
    form: Form,
    /// Notes a retune could not keep, in words.
    report: Option<String>,
}

impl SongDialogs {
    /// True while the song keys belong to a dialog.
    pub fn is_open(&self) -> bool {
        self.form.opened.is_some() || self.report.is_some()
    }
}

/// The values the dialog opened with; OK sends what differs from them.
#[derive(Debug)]
enum Opened {
    Song(Box<SongDraft>, TrackId),
    /// The current track's part of the song settings.
    Track(Box<SongDraft>, TrackId),
    Bar {
        draft: BarDraft,
        bar: u32,
        id: BarId,
    },
}

/// The entries of the open dialog. Bar Settings uses the bar values and the section.
#[derive(Debug, Default)]
struct Form {
    opened: Option<(DocumentId, Opened)>,
    title: TextEdit,
    subtitle: TextEdit,
    artist: TextEdit,
    tempo: TextEdit,
    key: Option<Key>,
    /// None while the time signature is typed.
    meter: Option<TimeSignature>,
    numerator: TextEdit,
    denominator: TextEdit,
    section: TextEdit,
    swing: Swing,
    start_sign: Option<StartSign>,
    end_sign: Option<EndSign>,
    repeat_start: bool,
    repeat_end: bool,
    times: TextEdit,
    ending: TextEdit,
    ending_last_bar: TextEdit,
    track_name: TextEdit,
    instrument: TextEdit,
    /// None while the tuning is typed.
    preset: Option<&'static TuningPreset>,
    /// Note names, string 6 first.
    strings: [TextEdit; 6],
    capo: TextEdit,
    keep: KeepOnRetune,
    sound: TrackSound,
    double_take: bool,
    volume: TextEdit,
    key_picker: SelectState,
    meter_picker: SelectState,
    tuning_picker: SelectState,
    start_sign_picker: SelectState,
    end_sign_picker: SelectState,
    error: Option<String>,
}

impl Form {
    fn set_bar_values(&mut self, values: &BarValues) {
        self.tempo = TextEdit::new(&values.tempo);
        self.key = Some(values.key);
        let MeterDraft::Listed(sig) = values.meter else {
            return;
        };
        self.set_meter_terms(sig);
        self.meter = view::is_common_meter(sig).then_some(sig);
    }

    /// Fill the typed fields, so that "Other…" starts from the listed time signature.
    fn set_meter_terms(&mut self, sig: TimeSignature) {
        self.numerator = TextEdit::new(sig.numerator.to_string());
        self.denominator = TextEdit::new(sig.denominator.to_string());
    }

    fn set_strings(&mut self, open_midi: [u8; 6]) {
        for (field, &midi) in self.strings.iter_mut().zip(open_midi.iter().rev()) {
            *field = TextEdit::new(pitch_name(midi));
        }
    }

    fn bar_values(&self) -> BarValues {
        BarValues {
            tempo: self.tempo.text.clone(),
            key: self.key.expect("an open form has a key"),
            meter: self.meter.map_or_else(
                || MeterDraft::Typed {
                    numerator: self.numerator.text.clone(),
                    denominator: self.denominator.text.clone(),
                },
                MeterDraft::Listed,
            ),
        }
    }

    fn tuning_draft(&self) -> TuningDraft {
        self.preset.map_or_else(
            || TuningDraft::Typed(self.strings.each_ref().map(|field| field.text.clone())),
            |preset| TuningDraft::Preset(preset.tuning),
        )
    }

    /// Fill the track's part from the track at `index`.
    fn set_track_values(&mut self, song: &Song, index: usize, draft: &SongDraft) {
        let tuning = song.tracks[index].tuning;
        self.track_name = TextEdit::new(&draft.track_name);
        self.instrument = TextEdit::new(&draft.instrument);
        self.capo = TextEdit::new(&draft.capo);
        self.sound = draft.sound;
        self.double_take = draft.double_take;
        self.volume = TextEdit::new(&draft.volume);
        self.preset = tuning.preset();
        self.set_strings(tuning.open_midi);
    }

    /// Move the track's part of Song Settings to another track; the song's entries stay.
    fn repoint_track(&mut self, song: &Song, index: usize, id: TrackId) {
        let fresh = SongDraft::of(song, index);
        self.set_track_values(song, index, &fresh);
        if let Some((_, Opened::Song(before, track))) = &mut self.opened {
            *track = id;
            before.track = fresh.track;
            before.track_name = fresh.track_name;
            before.instrument = fresh.instrument;
            before.tuning = fresh.tuning;
            before.capo = fresh.capo;
            before.sound = fresh.sound;
            before.double_take = fresh.double_take;
            before.volume = fresh.volume;
        }
        self.error = Some("Its track is gone. The track fields now show another track.".into());
    }

    /// The entries as a draft for the track of `before`.
    fn song_draft(&self, before: &SongDraft) -> SongDraft {
        SongDraft {
            track: before.track,
            title: self.title.text.clone(),
            subtitle: self.subtitle.text.clone(),
            artist: self.artist.text.clone(),
            opening: self.bar_values(),
            track_name: self.track_name.text.clone(),
            instrument: self.instrument.text.clone(),
            tuning: self.tuning_draft(),
            capo: self.capo.text.clone(),
            keep: self.keep,
            sound: self.sound,
            double_take: self.double_take,
            volume: self.volume.text.clone(),
        }
    }

    fn bar_draft(&self) -> BarDraft {
        BarDraft {
            values: self.bar_values(),
            section: self.section.text.clone(),
            swing: self.swing,
            start_sign: self.start_sign,
            end_sign: self.end_sign,
            repeats: RepeatDraft {
                start: self.repeat_start,
                end: self.repeat_end,
                times: self.times.text.clone(),
                ending: self.ending.text.clone(),
                ending_last_bar: self.ending_last_bar.text.clone(),
            },
        }
    }

    fn set_repeats(&mut self, repeats: &RepeatDraft) {
        self.repeat_start = repeats.start;
        self.repeat_end = repeats.end;
        self.times = TextEdit::new(&repeats.times);
        self.ending = TextEdit::new(&repeats.ending);
        self.ending_last_bar = TextEdit::new(&repeats.ending_last_bar);
    }

    /// Keep the dialog's bar numbers on their bars when its bar moved to `bar`.
    fn move_to_bar(&mut self, bar: u32) {
        let mut typed = self.bar_draft().repeats;
        let Some((_, Opened::Bar { draft, bar: at, .. })) = &mut self.opened else {
            return;
        };
        let by = i64::from(bar) - i64::from(*at);
        *at = bar;
        if by == 0 {
            return;
        }
        draft.repeats.move_bars(by);
        typed.move_bars(by);
        self.ending_last_bar = TextEdit::new(typed.ending_last_bar);
    }

    /// The commands for what the user changed, with the undo step's label.
    fn commands(&self) -> Result<(&'static str, Vec<Command>), InvalidEntry> {
        match &self.opened {
            Some((_, Opened::Song(before, _))) => {
                Ok(("Song settings", self.song_draft(before).commands(before)?))
            }
            Some((_, Opened::Track(before, _))) => {
                Ok(("Track settings", self.song_draft(before).commands(before)?))
            }
            Some((_, Opened::Bar { draft, bar, .. })) => {
                Ok(("Bar settings", self.bar_draft().commands(draft, *bar)?))
            }
            None => Ok(("", Vec::new())),
        }
    }
}

impl AppState {
    /// Open Song Settings, unless another dialog has the window.
    pub fn show_song_settings(&mut self) {
        self.show_settings_form(Opened::Song);
    }

    /// Open the settings of the current track.
    pub fn show_track_settings(&mut self) {
        self.show_settings_form(Opened::Track);
    }

    fn show_settings_form(&mut self, opened: fn(Box<SongDraft>, TrackId) -> Opened) {
        if self.has_dialog() {
            return;
        }
        let index = self.open.session().cursor().track;
        let id = self
            .open
            .document()
            .track_id(index)
            .expect("the cursor is on a track");
        let song = self.open.document().song();
        let draft = SongDraft::of(song, index);
        let mut form = Form {
            title: TextEdit::new(&draft.title),
            subtitle: TextEdit::new(&draft.subtitle),
            artist: TextEdit::new(&draft.artist),
            ..Form::default()
        };
        form.set_bar_values(&draft.opening);
        form.set_track_values(song, index, &draft);
        form.opened = Some((self.open.id(), opened(Box::new(draft), id)));
        self.song_dialogs.form = form;
    }

    /// Open Bar Settings for the cursor's bar.
    pub fn show_bar_settings(&mut self) {
        if self.has_dialog() {
            return;
        }
        let index = self.open.session().cursor().bar;
        let draft = BarDraft::of(self.open.document().song(), index);
        let id = self
            .open
            .document()
            .bar_id(index)
            .expect("the cursor is on a bar");
        let bar = bar_number(index);
        let mut form = Form {
            section: TextEdit::new(&draft.section),
            ..Form::default()
        };
        form.set_bar_values(&draft.values);
        form.set_repeats(&draft.repeats);
        form.swing = draft.swing;
        form.start_sign = draft.start_sign;
        form.end_sign = draft.end_sign;
        form.opened = Some((self.open.id(), Opened::Bar { draft, bar, id }));
        self.song_dialogs.form = form;
    }

    /// Keep the open dialog on its track or bar after the song changed under it, and close
    /// it when that is gone; Song Settings moves to the cursor's track instead. A dialog of another song says so on OK.
    pub(crate) fn follow_song_dialog(&mut self) {
        let document = self.open.document();
        let Some((opened_on, opened)) = &mut self.song_dialogs.form.opened else {
            return;
        };
        if *opened_on != self.open.id() {
            return;
        }
        if let Opened::Song(_, id) = opened
            && document.track_index(*id).is_none()
        {
            let index = self.open.session().cursor().track;
            let id = document.track_id(index).expect("the cursor is on a track");
            self.song_dialogs
                .form
                .repoint_track(document.song(), index, id);
            return;
        }
        let mut moved_to = None;
        let found = match opened {
            Opened::Song(draft, id) | Opened::Track(draft, id) => {
                document.track_index(*id).map(|index| draft.track = index)
            }
            Opened::Bar { id, .. } => {
                let index = document.bar_index(*id);
                moved_to = index.map(bar_number);
                index.map(|_| ())
            }
        };
        if let Some(bar) = moved_to {
            self.song_dialogs.form.move_to_bar(bar);
        }
        if found.is_none() {
            self.close_song_dialog();
            self.report_until_a_key("The settings closed: what they were for is gone.".into());
        }
    }

    fn close_song_dialog(&mut self) {
        self.song_dialogs.form = Form::default();
    }

    /// Apply the changed entries as one undo step; the dialog stays open with a message when
    /// they cannot be applied.
    fn accept_song_dialog(&mut self) {
        match self.apply_song_dialog() {
            Ok(()) => self.close_song_dialog(),
            Err(message) => self.song_dialogs.form.error = Some(message),
        }
    }

    fn apply_song_dialog(&mut self) -> Result<(), String> {
        let form = &self.song_dialogs.form;
        let Some((document, _)) = &form.opened else {
            return Ok(());
        };
        let (label, commands) = form.commands().map_err(|error| error.to_string())?;
        if commands.is_empty() {
            return Ok(());
        }
        if *document != self.open.id() {
            return Err("Another song is open now. Cancel and open the settings again.".into());
        }
        let outcome = self
            .open
            .session_mut()
            .edit_document(|document| document.apply_all(Author::User, label, &commands))
            .map_err(|step| step.error.to_string())?;
        self.song_dialogs.report = unfit_message(&outcome.unfit);
        self.refresh_score();
        Ok(())
    }
}

/// A bar number as commands count it, from 1.
fn bar_number(index: usize) -> u32 {
    u32::try_from(index).expect("bar index fits u32") + 1
}
