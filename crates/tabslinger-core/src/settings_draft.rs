//! The typed values of the Song Settings and Bar Settings dialogs, and the commands that a
//! change to them needs.

use std::collections::BTreeSet;

use crate::{
    ClearSign, Command, EndSign, KeepOnRetune, Key, MAX_CAPO, MAX_TEMPO, MIN_TEMPO, MixChange,
    NotePosition, SetKey, SetSection, SetSign, SetSongInfo, SetSwing, SetTempo, SetTimeSignature,
    SetTrack, Sign, SignPlace, Song, StartSign, Swing, TimeSignature, TrackSound, Tuning, Volume,
    parse_pitch_name,
};

mod repeat;

pub use repeat::RepeatDraft;

/// An entry that is not a value; the text says what to type.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum InvalidEntry {
    #[error("Tempo is a number from 20 to 400.")]
    Tempo,
    #[error("A time signature has a top of 1 to 64 and a bottom of 1, 2, 4, 8, 16, 32 or 64.")]
    TimeSignature,
    #[error("String {string} needs a note name such as E2.")]
    Note { string: usize },
    #[error("Capo is a fret from 0 to 12.")]
    Capo,
    #[error("Volume is a number from 0 to 100.")]
    Volume,
    #[error("A repeat is played 2 to 16 times.")]
    Times,
    #[error("Ending numbers are from 1 to 8, such as 1, 2.")]
    Ending,
    #[error("The ending's last bar is this bar or a later one.")]
    EndingLastBar,
}

/// A time signature picked from a list, or typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MeterDraft {
    Listed(TimeSignature),
    Typed {
        numerator: String,
        denominator: String,
    },
}

impl MeterDraft {
    pub fn parse(&self) -> Result<TimeSignature, InvalidEntry> {
        match self {
            Self::Listed(sig) => Ok(*sig),
            Self::Typed {
                numerator,
                denominator,
            } => numerator
                .trim()
                .parse()
                .ok()
                .zip(denominator.trim().parse().ok())
                .and_then(|(top, bottom)| TimeSignature::new(top, bottom))
                .ok_or(InvalidEntry::TimeSignature),
        }
    }
}

/// A preset tuning, or six typed note names, string 6 (the lowest) first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TuningDraft {
    Preset(Tuning),
    Typed([String; 6]),
}

impl TuningDraft {
    pub fn parse(&self) -> Result<Tuning, InvalidEntry> {
        let names = match self {
            Self::Preset(tuning) => return Ok(*tuning),
            Self::Typed(names) => names,
        };
        let mut open_midi = [0; 6];
        for (index, name) in names.iter().enumerate() {
            let string = 6 - index;
            open_midi[string - 1] = note_midi(name).ok_or(InvalidEntry::Note { string })?;
        }
        Ok(Tuning { open_midi })
    }
}

/// The MIDI pitch of a typed note name; the letter may be lower case.
pub fn note_midi(text: &str) -> Option<u8> {
    let mut chars = text.trim().chars();
    let letter = chars.next()?.to_ascii_uppercase();
    parse_pitch_name(&format!("{letter}{}", chars.as_str()))
}

/// The tempo, key and time signature of one bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BarValues {
    pub tempo: String,
    pub key: Key,
    pub meter: MeterDraft,
}

impl BarValues {
    /// The values of bar `index`, from 0.
    pub fn of(song: &Song, index: usize) -> Self {
        let bar = &song.bars[index];
        Self {
            tempo: bar.tempo_bpm.to_string(),
            key: bar.key,
            meter: MeterDraft::Listed(bar.meter),
        }
    }

    /// Commands for the values that differ from `before`, from bar `bar`, numbered from 1.
    fn commands(&self, before: &Self, bar: u32) -> Result<Vec<Command>, InvalidEntry> {
        let bpm = parse_tempo(&self.tempo)?;
        let sig = self.meter.parse()?;
        let mut commands = Vec::new();
        if bpm != parse_tempo(&before.tempo)? {
            commands.push(Command::SetTempo(SetTempo { bar, bpm }));
        }
        if self.key != before.key {
            commands.push(Command::SetKey(SetKey { bar, key: self.key }));
        }
        if sig != before.meter.parse()? {
            commands.push(Command::SetTimeSignature(SetTimeSignature { bar, sig }));
        }
        Ok(commands)
    }
}

/// What the Song Settings dialog holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SongDraft {
    pub title: String,
    pub subtitle: String,
    pub artist: String,
    /// Bar 1's values.
    pub opening: BarValues,
    /// The track that the track values belong to, from 0.
    pub track: usize,
    pub track_name: String,
    pub instrument: String,
    pub tuning: TuningDraft,
    pub capo: String,
    pub keep: KeepOnRetune,
    pub sound: TrackSound,
    pub double_take: bool,
    pub volume: String,
}

impl SongDraft {
    /// The settings of the song and of the track at zero-based index `index`.
    pub fn of(song: &Song, index: usize) -> Self {
        let track = &song.tracks[index];
        Self {
            track: index,
            title: song.title.clone(),
            subtitle: song.subtitle.clone(),
            artist: song.artist.clone(),
            opening: BarValues::of(song, 0),
            track_name: track.name.clone(),
            instrument: track.instrument.clone(),
            tuning: TuningDraft::Preset(track.tuning),
            capo: track.capo.to_string(),
            keep: KeepOnRetune::default(),
            sound: track.mix.sound,
            double_take: track.mix.double_take,
            volume: track.mix.volume.to_string(),
        }
    }

    /// True when OK would retune a track of `song` that has notes, so the user chooses what
    /// the notes keep.
    pub fn asks_what_to_keep(&self, before: &Self, song: &Song) -> bool {
        let has_notes = song
            .tracks
            .get(self.track)
            .into_iter()
            .flat_map(|track| &track.bars)
            .flat_map(|bar| &bar.voices)
            .flat_map(|voice| &voice.beats)
            .any(|beat| beat.content.notes().next().is_some());
        has_notes && self.retunes(before)
    }

    /// True when the tuning or the capo differs from `before`.
    fn retunes(&self, before: &Self) -> bool {
        let tuning = changed(self.tuning.parse(), before.tuning.parse());
        let capo = changed(parse_capo(&self.capo), parse_capo(&before.capo));
        matches!(tuning, Ok(Some(_))) || matches!(capo, Ok(Some(_)))
    }

    /// One command per changed setting; settings left as in `before` make none.
    pub fn commands(&self, before: &Self) -> Result<Vec<Command>, InvalidEntry> {
        let mut commands = Vec::new();
        let info = SetSongInfo {
            title: new_text(&self.title, &before.title),
            subtitle: new_text(&self.subtitle, &before.subtitle),
            artist: new_text(&self.artist, &before.artist),
        };
        if info != SetSongInfo::default() {
            commands.push(Command::SetSongInfo(info));
        }
        commands.extend(self.opening.commands(&before.opening, 1)?);
        commands.extend(self.track_command(before)?);
        Ok(commands)
    }

    fn track_command(&self, before: &Self) -> Result<Option<Command>, InvalidEntry> {
        let track = SetTrack {
            track: u32::try_from(self.track).expect("track index fits u32") + 1,
            name: new_text(&self.track_name, &before.track_name),
            instrument: new_text(&self.instrument, &before.instrument),
            tuning: changed(self.tuning.parse(), before.tuning.parse())?,
            capo: changed(parse_capo(&self.capo), parse_capo(&before.capo))?,
            keep: self.keep,
            mix: self.mix_change(before)?,
        };
        let unchanged = track.name.is_none()
            && track.instrument.is_none()
            && track.tuning.is_none()
            && track.capo.is_none()
            && track.mix == MixChange::default();
        Ok((!unchanged).then_some(Command::SetTrack(track)))
    }

    /// The playback settings that differ from `before`. The dialog has no mute or solo.
    fn mix_change(&self, before: &Self) -> Result<MixChange, InvalidEntry> {
        Ok(MixChange {
            sound: (self.sound != before.sound).then_some(self.sound),
            double_take: (self.double_take != before.double_take).then_some(self.double_take),
            volume: changed(parse_volume(&self.volume), parse_volume(&before.volume))?,
            muted: None,
            solo: None,
        })
    }
}

/// What the Bar Settings dialog holds.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BarDraft {
    pub values: BarValues,
    pub section: String,
    pub repeats: RepeatDraft,
    pub swing: Swing,
    pub start_sign: Option<StartSign>,
    pub end_sign: Option<EndSign>,
}

impl BarDraft {
    /// The settings of bar `index`, from 0.
    pub fn of(song: &Song, index: usize) -> Self {
        Self {
            values: BarValues::of(song, index),
            section: song.bars[index].section.clone().unwrap_or_default(),
            repeats: RepeatDraft::of(song, index),
            swing: song.bars[index].swing,
            start_sign: song.bars[index].start_sign,
            end_sign: song.bars[index].end_sign,
        }
    }

    /// Commands for the changed settings of bar `bar`, numbered from 1.
    pub fn commands(&self, before: &Self, bar: u32) -> Result<Vec<Command>, InvalidEntry> {
        let mut commands = self.values.commands(&before.values, bar)?;
        if self.section.trim() != before.section.trim() {
            let name = self.section.trim();
            commands.push(Command::SetSection(SetSection {
                bar,
                name: (!name.is_empty()).then(|| name.to_string()),
            }));
        }
        commands.extend(self.repeats.commands(&before.repeats, bar)?);
        if self.swing != before.swing {
            let swing = self.swing;
            commands.push(Command::SetSwing(SetSwing { bar, swing }));
        }
        commands.extend(sign_commands(
            bar,
            SignPlace::Start,
            before.start_sign.map(Sign::from),
            self.start_sign.map(Sign::from),
        ));
        commands.extend(sign_commands(
            bar,
            SignPlace::End,
            before.end_sign.map(Sign::from),
            self.end_sign.map(Sign::from),
        ));
        Ok(commands)
    }
}

/// The commands that put `now` at one end of bar `bar` where `before` stood.
fn sign_commands(
    bar: u32,
    at: SignPlace,
    before: Option<Sign>,
    now: Option<Sign>,
) -> impl Iterator<Item = Command> {
    let changed = before != now;
    let clear = (changed && before.is_some())
        .then_some(Command::ClearSign(ClearSign { bar, at: Some(at) }));
    let set = now
        .filter(|_| changed)
        .map(|sign| Command::SetSign(SetSign { bar, sign }));
    clear.into_iter().chain(set)
}

/// What to tell the user about notes a retune could not keep at their pitch.
pub fn unfit_message(unfit: &[NotePosition]) -> Option<String> {
    if unfit.is_empty() {
        return None;
    }
    let bars: BTreeSet<u32> = unfit.iter().map(|note| note.beat.bar).collect();
    let listed: Vec<String> = bars.iter().map(u32::to_string).collect();
    let listed = listed.join(", ");
    let bar_word = if bars.len() == 1 { "bar" } else { "bars" };
    Some(match unfit.len() {
        1 => format!("1 note in {bar_word} {listed} did not fit the new tuning and kept its fret."),
        count => format!(
            "{count} notes in {bar_word} {listed} did not fit the new tuning and kept their frets."
        ),
    })
}

/// The new text, when it differs.
fn new_text(now: &str, before: &str) -> Option<String> {
    (now != before).then(|| now.to_string())
}

/// The new value, when it differs.
fn changed<T: PartialEq>(
    now: Result<T, InvalidEntry>,
    before: Result<T, InvalidEntry>,
) -> Result<Option<T>, InvalidEntry> {
    let now = now?;
    Ok((now != before?).then_some(now))
}

fn parse_tempo(text: &str) -> Result<u16, InvalidEntry> {
    text.trim()
        .parse()
        .ok()
        .filter(|bpm| (MIN_TEMPO..=MAX_TEMPO).contains(bpm))
        .ok_or(InvalidEntry::Tempo)
}

fn parse_volume(text: &str) -> Result<Volume, InvalidEntry> {
    text.trim()
        .parse()
        .ok()
        .and_then(Volume::new)
        .ok_or(InvalidEntry::Volume)
}

fn parse_capo(text: &str) -> Result<u8, InvalidEntry> {
    text.trim()
        .parse()
        .ok()
        .filter(|&capo| capo <= MAX_CAPO)
        .ok_or(InvalidEntry::Capo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BeatPosition, Fraction, Mode, new_document_song, sample_song, tuning_preset};
    use crate::{Endings, PlayCount, SetEnding, SetRepeat};

    fn typed_strings(names: [&str; 6]) -> TuningDraft {
        TuningDraft::Typed(names.map(String::from))
    }

    #[test]
    fn an_untouched_draft_needs_no_command() {
        let before = SongDraft::of(&sample_song(), 0);
        assert_eq!(before.commands(&before), Ok(Vec::new()));
        let bar = BarDraft::of(&sample_song(), 2);
        assert_eq!(bar.commands(&bar, 3), Ok(Vec::new()));
    }

    #[test]
    fn retyping_the_same_values_needs_no_command() {
        let before = SongDraft::of(&sample_song(), 0);
        let mut draft = before.clone();
        draft.opening.tempo = " 096".into();
        draft.opening.meter = MeterDraft::Typed {
            numerator: "4".into(),
            denominator: "4".into(),
        };
        draft.tuning = typed_strings(["e2", "A2", "D3", "G3", "B3", "E4"]);
        draft.capo = "00".into();
        draft.keep = KeepOnRetune::Pitches;
        assert_eq!(draft.commands(&before), Ok(Vec::new()));
        assert!(!draft.asks_what_to_keep(&before, &sample_song()));
    }

    #[test]
    fn each_changed_setting_makes_its_command_with_only_the_changed_fields() {
        let before = SongDraft::of(&sample_song(), 0);
        let mut draft = before.clone();
        let key = Key::new(-1, Mode::Minor).unwrap();
        draft.artist = "Me".into();
        draft.opening.tempo = "140".into();
        draft.opening.key = key;
        draft.opening.meter = MeterDraft::Listed(TimeSignature::new(7, 8).unwrap());
        draft.tuning = typed_strings(["D2", "A2", "D3", "G3", "B3", "E4"]);
        draft.keep = KeepOnRetune::Pitches;
        assert!(draft.asks_what_to_keep(&before, &sample_song()));
        assert!(!draft.asks_what_to_keep(&before, &new_document_song()));
        assert_eq!(
            draft.commands(&before).unwrap(),
            [
                Command::SetSongInfo(SetSongInfo {
                    artist: Some("Me".into()),
                    ..SetSongInfo::default()
                }),
                Command::SetTempo(SetTempo { bar: 1, bpm: 140 }),
                Command::SetKey(SetKey { bar: 1, key }),
                Command::SetTimeSignature(SetTimeSignature {
                    bar: 1,
                    sig: TimeSignature::new(7, 8).unwrap(),
                }),
                Command::SetTrack(SetTrack {
                    track: 1,
                    name: None,
                    instrument: None,
                    tuning: tuning_preset("drop_d"),
                    capo: None,
                    keep: KeepOnRetune::Pitches,
                    mix: MixChange::default(),
                }),
            ]
        );
    }

    #[test]
    fn a_bar_draft_addresses_its_bar_and_an_empty_name_removes_the_section() {
        let mut song = sample_song();
        song.bars[2].section = Some("Verse".into());
        let before = BarDraft::of(&song, 2);
        let mut draft = before.clone();
        draft.values.tempo = "80".into();
        draft.section = "  ".into();
        assert_eq!(
            draft.commands(&before, 3).unwrap(),
            [
                Command::SetTempo(SetTempo { bar: 3, bpm: 80 }),
                Command::SetSection(SetSection { bar: 3, name: None }),
            ]
        );
    }

    #[test]
    fn a_bar_draft_swaps_a_sign_by_clearing_its_end_first() {
        let mut song = sample_song();
        song.bars[2].end_sign = Some(EndSign::Fine);
        let before = BarDraft::of(&song, 2);
        let mut draft = before.clone();
        draft.swing = Swing::Eighths;
        draft.start_sign = Some(StartSign::Segno);
        draft.end_sign = Some(EndSign::Dc);
        assert_eq!(
            draft.commands(&before, 3).unwrap(),
            [
                Command::SetSwing(SetSwing {
                    bar: 3,
                    swing: Swing::Eighths
                }),
                Command::SetSign(SetSign {
                    bar: 3,
                    sign: Sign::Segno
                }),
                Command::ClearSign(ClearSign {
                    bar: 3,
                    at: Some(SignPlace::End)
                }),
                Command::SetSign(SetSign {
                    bar: 3,
                    sign: Sign::Dc
                }),
            ]
        );
    }

    #[test]
    fn entries_that_are_no_value_are_refused() {
        let before = SongDraft::of(&sample_song(), 0);
        let refused = |change: fn(&mut SongDraft)| {
            let mut draft = before.clone();
            change(&mut draft);
            draft.commands(&before).unwrap_err()
        };
        assert_eq!(
            refused(|d| d.opening.tempo = "19".into()),
            InvalidEntry::Tempo
        );
        assert_eq!(
            refused(|d| d.opening.tempo = "401".into()),
            InvalidEntry::Tempo
        );
        assert_eq!(refused(|d| d.capo = "13".into()), InvalidEntry::Capo);
        assert_eq!(
            refused(|d| d.opening.meter = MeterDraft::Typed {
                numerator: "4".into(),
                denominator: "3".into(),
            }),
            InvalidEntry::TimeSignature
        );
        assert_eq!(
            refused(|d| d.tuning = typed_strings(["E2", "H2", "D3", "G3", "B3", "E4"])),
            InvalidEntry::Note { string: 5 }
        );
    }

    #[test]
    fn the_draft_of_a_later_track_reads_and_changes_that_track() {
        let mut song = sample_song();
        let mut bass = song.tracks[0].clone();
        bass.name = "Bass".into();
        bass.capo = 2;
        song.tracks.push(bass);
        let before = SongDraft::of(&song, 1);
        assert_eq!(
            (before.track_name.as_str(), before.capo.as_str()),
            ("Bass", "2")
        );
        let mut draft = before.clone();
        draft.tuning = typed_strings(["D2", "A2", "D3", "G3", "B3", "E4"]);
        assert!(draft.asks_what_to_keep(&before, &song));
        assert_eq!(
            draft.commands(&before).unwrap(),
            [Command::SetTrack(SetTrack {
                track: 2,
                name: None,
                instrument: None,
                tuning: tuning_preset("drop_d"),
                capo: None,
                keep: KeepOnRetune::default(),
                mix: MixChange::default(),
            })]
        );
    }

    #[test]
    fn unfit_notes_are_counted_with_their_bars() {
        let note = |bar, string| NotePosition {
            beat: BeatPosition {
                track: 1,
                bar,
                voice: 1,
                pos: Fraction::ZERO,
            },
            string,
        };
        assert_eq!(unfit_message(&[]), None);
        assert_eq!(
            unfit_message(&[note(2, 1)]).unwrap(),
            "1 note in bar 2 did not fit the new tuning and kept its fret."
        );
        assert_eq!(
            unfit_message(&[note(2, 1), note(2, 2), note(5, 1)]).unwrap(),
            "3 notes in bars 2, 5 did not fit the new tuning and kept their frets."
        );
    }

    #[test]
    fn sound_double_take_and_volume_go_into_one_set_track() {
        let before = SongDraft::of(&sample_song(), 0);
        assert_eq!(before.volume, "80");
        let mut draft = before.clone();
        draft.sound = TrackSound::Distorted;
        draft.double_take = true;
        draft.volume = " 65".into();
        assert_eq!(
            draft.commands(&before).unwrap(),
            [Command::SetTrack(SetTrack {
                track: 1,
                name: None,
                instrument: None,
                tuning: None,
                capo: None,
                keep: KeepOnRetune::default(),
                mix: MixChange {
                    sound: Some(TrackSound::Distorted),
                    double_take: Some(true),
                    volume: Volume::new(65),
                    ..MixChange::default()
                },
            })]
        );
        draft.volume = "101".into();
        assert_eq!(draft.commands(&before), Err(InvalidEntry::Volume));
    }

    #[test]
    fn repeats_and_endings_go_into_their_commands() {
        let before = BarDraft::of(&sample_song(), 2);
        let mut draft = before.clone();
        draft.repeats.start = true;
        draft.repeats.end = true;
        draft.repeats.times = "3".into();
        draft.repeats.ending = "1, 2".into();
        draft.repeats.ending_last_bar = "4".into();
        assert_eq!(
            draft.commands(&before, 3).unwrap(),
            [
                Command::SetRepeat(SetRepeat {
                    bar: 3,
                    start: Some(true),
                    end: Some(Some(true)),
                    count: PlayCount::new(3),
                }),
                Command::SetEnding(SetEnding {
                    bar: 3,
                    last_bar: Some(4),
                    numbers: Endings::new([1, 2]).unwrap(),
                }),
            ]
        );
    }

    #[test]
    fn a_shorter_or_removed_ending_clears_the_bars_it_leaves() {
        let mut song = sample_song();
        for bar in &mut song.bars[2..5] {
            bar.ending = Endings::new([1]).unwrap();
        }
        song.bars[2].repeat_end = PlayCount::new(4);
        let before = BarDraft::of(&song, 2);
        assert_eq!(
            (
                before.repeats.ending.as_str(),
                before.repeats.ending_last_bar.as_str()
            ),
            ("1", "5")
        );
        assert_eq!(before.repeats.times, "4");

        let mut draft = before.clone();
        draft.repeats.ending_last_bar = "3".into();
        draft.repeats.end = false;
        assert_eq!(
            draft.commands(&before, 3).unwrap(),
            [
                Command::SetRepeat(SetRepeat {
                    bar: 3,
                    start: None,
                    end: Some(Some(false)),
                    count: None,
                }),
                Command::SetEnding(SetEnding {
                    bar: 4,
                    last_bar: Some(5),
                    numbers: Endings::default(),
                }),
            ]
        );

        let mut draft = before.clone();
        draft.repeats.ending = " ".into();
        assert_eq!(
            draft.commands(&before, 3).unwrap(),
            [Command::SetEnding(SetEnding {
                bar: 3,
                last_bar: Some(5),
                numbers: Endings::default(),
            })]
        );
    }

    #[test]
    fn repeat_and_ending_entries_that_are_no_value_are_refused() {
        let before = BarDraft::of(&sample_song(), 2);
        let refused = |change: fn(&mut BarDraft)| {
            let mut draft = before.clone();
            change(&mut draft);
            draft.commands(&before, 3).unwrap_err()
        };
        assert_eq!(
            refused(|d| {
                d.repeats.end = true;
                d.repeats.times = "17".into();
            }),
            InvalidEntry::Times
        );
        assert_eq!(
            refused(|d| d.repeats.ending = "9".into()),
            InvalidEntry::Ending
        );
        assert_eq!(
            refused(|d| {
                d.repeats.ending = "1".into();
                d.repeats.ending_last_bar = "2".into();
            }),
            InvalidEntry::EndingLastBar
        );
    }
}
