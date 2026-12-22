//! TabSlinger's functional core: the song model (song > track > bar > voice > beat > note), exact
//! musical time, addresses and the sample songs. It depends on no UI, network or runtime crate.

mod address;
mod beat_marks;
mod bounded;
mod changed_bars;
mod command;
mod command_error;
mod course;
mod curve;
mod document;
mod editor;
mod execute;
mod file_format;
mod fill;
mod fraction;
mod gestures;
mod history;
mod key;
mod lens;
mod marks;
mod mix;
mod open_document;
mod overview;
mod pedals;
mod pitch;
mod playability;
mod position;
mod rake;
mod read_model;
mod readout;
mod sample_song;
mod settings_draft;
mod song;
mod sounds;
mod staff_signs;
mod technique_song;
mod techniques;
mod time_signature;
mod tuning;
mod tuplets;
mod unsaved_guard;

pub use address::Address;
pub use beat_marks::{
    BeatMarks, GraceLength, GraceNote, GraceTransition, Rasgueado, StringNumber, Strum, Tremolo,
};
pub use command::{
    AddTrack, ClearMark, ClearRange, ClearSign, ClearTechnique, Command, DeleteBars, DeleteBeat,
    DeleteNote, DeleteTime, DeleteTrack, DuplicateTrack, InsertBars, InsertTime, KeepOnRetune,
    MakeTuplet, Mark, MarkKind, MoveTrack, RangeEnd, RemoveTuplet, SetDuration, SetEnding, SetKey,
    SetMark, SetNote, SetRepeat, SetSection, SetSign, SetSongInfo, SetSwing, SetTechnique,
    SetTempo, SetTie, SetTimeSignature, SetTrack, SetVoicesEnabled, Technique, TechniqueKind,
    WriteBeat,
};
pub use command_error::CommandError;
pub use course::{
    EndSign, PlacedSign, Sign, SignPlace, StartSign, Swing, Until, coda_for, segno_for,
};
pub use curve::{BendCurve, Curve, CurveError, CurvePoint, WhammyCurve};
pub use document::{
    AgentHistoryError, BarId, Document, HistoryError, HistoryOutcome, Outcome, Plan, StepError,
    TrackId,
};
pub use editor::{
    BeatRef, Cursor, EditError, EditorKey, EditorSession, KeyEffect, LensKind, PlayStart,
    Selection, Toggle,
};
pub use execute::{Applied, Replaced, execute};
pub use file_format::{
    FORMAT_VERSION, SongFileError, decode_song, encode_song, looks_like_document,
};
pub(crate) use fill::gap_durations;
pub use fill::{BarFill, FillWarning, fill_durations, fill_warnings, tie_source};
pub use fraction::{Duration, Fraction, ParseFractionError};
pub use gestures::{Arpeggio, ArpeggioSpeed, Swell, Wah};
pub use history::{
    Author, BarRef, Revision, StepInfo, StepKind, Touched, TrackBars, diff_touched, touched_bars,
};
pub use key::{Key, Mode, ParseKeyError};
pub use lens::{
    ArpeggioDraft, BarreDraft, ChooserDraft, ChooserKind, ChooserOption, ChooserValue, CurveDraft,
    CurveLensDraft, CurvePreset, CurveSegment, CurveTab, GraceDraft, GraceSlot, HarmonicDraft,
    HarmonicKind, LensDraft, LensKey, LensTargets, RakeDraft, SegmentKind, SlideChoice, SlideDraft,
    TUPLET_PRESETS, TargetBeat, TargetNote, TechniqueStatus, TextDraft, TextKind, TimeAxis,
    TupletDraft, beat_place, curve_path, draft_song, note_place, pitch_label, shown_beat_place,
    technique_status,
};
pub use marks::{Dynamic, Endings, Hairpin, MarkText, PlayCount};
pub use mix::{Mix, MixChange, TrackSound, Volume};
pub use open_document::{DocumentId, OpenDocument};
pub use overview::{OverviewBar, OverviewSection, OverviewTick, overview};
pub use pedals::{PedalLine, PedalSegment};
pub use pitch::{
    Accidental, BeatNotation, Letter, NotatedNote, WrittenPitch, notate_voice, notate_voices,
};
pub use playability::{PlayabilityWarning, playability_warnings};
pub use position::{BeatPosition, NoteInput, NotePosition, NoteValue};
pub use rake::{Rake, RakeStrings};
pub use read_model::{
    BarView, BarsView, BeatView, DanglingTechnique, KeyChange, MeterChange, NoteView, OutlineView,
    SectionStart, TempoChange, TrackOutline, ValidateView, VoiceView, bars_text, bars_view,
    beat_text, outline, validate,
};
pub use readout::{CursorReadout, counter_at, cursor_readout, song_summary, tuning_name};
#[cfg(test)]
pub(crate) use sample_song::plain_sample_song;
pub use sample_song::{long_sample_song, new_document_song, sample_song};
pub use settings_draft::{
    BarDraft, BarValues, InvalidEntry, MeterDraft, RepeatDraft, SongDraft, TuningDraft, note_midi,
    unfit_message,
};
pub use song::{
    Bar, Beat, BeatContent, Fret, MAX_BARS, MAX_CAPO, MAX_FRET, MAX_TEMPO, MAX_TEXT_CHARS,
    MAX_TRACKS, MAX_VOICES, MIN_TEMPO, MasterBar, Note, STRING_COUNT, Song, Track, Voice,
};
pub use sounds::Sounds;
pub use staff_signs::{Barre, BarreFret, HALF_BARRE_STRINGS, Ottava};
pub use technique_song::technique_song;
pub use techniques::{
    Accent, Attack, FretNumber, Harmonic, LeftFinger, NoteMarks, RightFinger, SlideIn, SlideOut,
    Touch, Trill, TrillSpeed, Vibrato, next_note,
};
pub use time_signature::TimeSignature;
pub use tuning::{
    TUNING_PRESETS, Tuning, TuningPreset, parse_pitch_name, pitch_name, tuning_preset,
};
pub use tuplets::{ParseTupletError, Tuplet, TupletGroup, Tuplets, tuplet_groups};
pub use unsaved_guard::{Answer, Pending, Step, UnsavedGuard};
