//! The commands for song, bar and track settings.

use super::{Applied, bar_index, refinger, track_index};
use crate::{
    CommandError, KeepOnRetune, MAX_CAPO, MAX_TEMPO, MAX_TEXT_CHARS, MIN_TEMPO, MasterBar, SetKey,
    SetSection, SetSongInfo, SetSwing, SetTempo, SetTimeSignature, SetTrack, Song,
};

pub(super) fn bounded(field: &'static str, text: &str) -> Result<String, CommandError> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(CommandError::TextTooLong { field });
    }
    Ok(text.to_string())
}

/// Set `target` when a text is given.
fn replace_text(
    target: &mut String,
    field: &'static str,
    text: Option<&String>,
) -> Result<(), CommandError> {
    if let Some(text) = text {
        *target = bounded(field, text)?;
    }
    Ok(())
}

/// Give bar `bar` the value, and every bar after it that shared its old value, up to the first
/// one that differs.
fn set_until_change<T: Clone + PartialEq>(
    song: &mut Song,
    bar: u32,
    field: fn(&mut MasterBar) -> &mut T,
    value: T,
) -> Result<Applied, CommandError> {
    let start = bar_index(song, bar)?;
    let old = field(&mut song.bars[start]).clone();
    for master in &mut song.bars[start..] {
        let current = field(master);
        if *current != old {
            break;
        }
        *current = value.clone();
    }
    Ok(Applied::default())
}

pub(super) fn set_song_info(
    song: &mut Song,
    command: &SetSongInfo,
) -> Result<Applied, CommandError> {
    replace_text(&mut song.title, "title", command.title.as_ref())?;
    replace_text(&mut song.subtitle, "subtitle", command.subtitle.as_ref())?;
    replace_text(&mut song.artist, "artist", command.artist.as_ref())?;
    Ok(Applied::default())
}

pub(super) fn set_tempo(song: &mut Song, command: &SetTempo) -> Result<Applied, CommandError> {
    if !(MIN_TEMPO..=MAX_TEMPO).contains(&command.bpm) {
        return Err(CommandError::InvalidTempo { bpm: command.bpm });
    }
    set_until_change(song, command.bar, |bar| &mut bar.tempo_bpm, command.bpm)
}

pub(super) fn set_swing(song: &mut Song, command: &SetSwing) -> Result<Applied, CommandError> {
    set_until_change(song, command.bar, |bar| &mut bar.swing, command.swing)
}

pub(super) fn set_key(song: &mut Song, command: &SetKey) -> Result<Applied, CommandError> {
    set_until_change(song, command.bar, |bar| &mut bar.key, command.key)
}

pub(super) fn set_time_signature(
    song: &mut Song,
    command: &SetTimeSignature,
) -> Result<Applied, CommandError> {
    set_until_change(song, command.bar, |bar| &mut bar.meter, command.sig)
}

pub(super) fn set_section(song: &mut Song, command: &SetSection) -> Result<Applied, CommandError> {
    let index = bar_index(song, command.bar)?;
    let name = command.name.as_deref().map(str::trim).unwrap_or_default();
    let name = bounded("section name", name)?;
    song.bars[index].section = (!name.is_empty()).then_some(name);
    Ok(Applied::default())
}

pub(super) fn set_track(song: &mut Song, command: &SetTrack) -> Result<Applied, CommandError> {
    let index = track_index(song, command.track)?;
    let track = &mut song.tracks[index];
    replace_text(&mut track.name, "track name", command.name.as_ref())?;
    replace_text(
        &mut track.instrument,
        "instrument",
        command.instrument.as_ref(),
    )?;
    let tuning = command.tuning.unwrap_or(track.tuning);
    let capo = command.capo.unwrap_or(track.capo);
    if capo > MAX_CAPO {
        return Err(CommandError::InvalidCapo { capo });
    }
    if !tuning.fits_capo(capo) {
        return Err(CommandError::TuningTooHigh { capo });
    }
    track.mix = track.mix.changed(command.mix);
    let old = track.sounding_tuning();
    track.tuning = tuning;
    track.capo = capo;
    let new = track.sounding_tuning();
    let unfit = match command.keep {
        KeepOnRetune::Pitches if old != new => {
            refinger::keep_pitches(&mut track.bars, command.track, old, new)
        }
        KeepOnRetune::Pitches | KeepOnRetune::Frets => Vec::new(),
    };
    Ok(Applied {
        unfit,
        ..Applied::default()
    })
}

#[cfg(test)]
mod tests {
    use crate::{
        Command, CommandError, InsertBars, KeepOnRetune, Key, Mode, SetKey, SetSection,
        SetSongInfo, SetTempo, SetTimeSignature, SetTrack, Song, TimeSignature, Tuning, execute,
        new_document_song,
    };

    fn run(song: &mut Song, command: Command) {
        execute(song, &command).unwrap();
    }

    fn tempos(song: &Song) -> Vec<u16> {
        song.bars.iter().map(|bar| bar.tempo_bpm).collect()
    }

    fn tempo(bar: u32, bpm: u16) -> Command {
        Command::SetTempo(SetTempo { bar, bpm })
    }

    fn section(bar: u32, name: &str) -> Command {
        Command::SetSection(SetSection {
            bar,
            name: Some(name.into()),
        })
    }

    fn retune(tuning: Option<Tuning>, capo: Option<u8>) -> Command {
        Command::SetTrack(SetTrack {
            track: 1,
            name: None,
            instrument: None,
            tuning,
            capo,
            keep: KeepOnRetune::Frets,
            mix: Default::default(),
        })
    }

    #[test]
    fn a_setting_reaches_up_to_the_next_change() {
        let mut song = new_document_song();
        run(&mut song, tempo(3, 90));
        assert_eq!(tempos(&song), [120, 120, 90, 90]);
        run(&mut song, tempo(1, 80));
        assert_eq!(tempos(&song), [80, 80, 90, 90]);
        run(&mut song, tempo(2, 70));
        assert_eq!(tempos(&song), [80, 70, 90, 90]);

        let d_minor = Key::new(-1, Mode::Minor).unwrap();
        run(
            &mut song,
            Command::SetKey(SetKey {
                bar: 2,
                key: d_minor,
            }),
        );
        let keys: Vec<Key> = song.bars.iter().map(|bar| bar.key).collect();
        assert_eq!(keys, [Key::C_MAJOR, d_minor, d_minor, d_minor]);

        let waltz = TimeSignature {
            numerator: 3,
            denominator: 4,
        };
        let command = Command::SetTimeSignature(SetTimeSignature { bar: 4, sig: waltz });
        run(&mut song, command);
        assert_eq!(song.bars[2].meter, TimeSignature::COMMON);
        assert_eq!(song.bars[3].meter, waltz);
    }

    #[test]
    fn inserted_bars_copy_the_bar_before_and_have_no_section() {
        let mut song = new_document_song();
        run(&mut song, tempo(2, 90));
        run(&mut song, section(1, "  Intro "));
        run(&mut song, section(2, "Verse"));
        run(
            &mut song,
            Command::InsertBars(InsertBars { bar: 1, count: 1 }),
        );
        run(
            &mut song,
            Command::InsertBars(InsertBars { bar: 3, count: 1 }),
        );
        assert_eq!(tempos(&song), [120, 120, 120, 90, 90, 90]);
        let sections: Vec<Option<&str>> =
            song.bars.iter().map(|bar| bar.section.as_deref()).collect();
        assert_eq!(
            sections,
            [None, Some("Intro"), None, Some("Verse"), None, None]
        );
        assert_eq!(song.tracks[0].bars.len(), 6);
        run(&mut song, section(4, " "));
        assert_eq!(song.bars[3].section, None);
    }

    #[test]
    fn song_info_changes_only_the_given_texts() {
        let mut song = new_document_song();
        song.subtitle = "kept".into();
        let command = Command::SetSongInfo(SetSongInfo {
            title: Some("Night".into()),
            artist: Some("Me".into()),
            subtitle: None,
        });
        run(&mut song, command);
        assert_eq!(
            (&*song.title, &*song.subtitle, &*song.artist),
            ("Night", "kept", "Me")
        );
    }

    #[test]
    fn out_of_range_settings_are_rejected() {
        let high = Tuning {
            open_midi: [100, 59, 55, 50, 45, 40],
        };
        for (command, expected) in [
            (tempo(1, 19), CommandError::InvalidTempo { bpm: 19 }),
            (tempo(1, 401), CommandError::InvalidTempo { bpm: 401 }),
            (tempo(9, 90), CommandError::NoBar { bar: 9, bars: 4 }),
            (
                retune(None, Some(13)),
                CommandError::InvalidCapo { capo: 13 },
            ),
            (
                retune(Some(high), Some(4)),
                CommandError::TuningTooHigh { capo: 4 },
            ),
            (
                Command::SetSongInfo(SetSongInfo {
                    title: Some("x".repeat(201)),
                    ..SetSongInfo::default()
                }),
                CommandError::TextTooLong { field: "title" },
            ),
        ] {
            assert_eq!(execute(&mut new_document_song(), &command), Err(expected));
        }
    }
}
