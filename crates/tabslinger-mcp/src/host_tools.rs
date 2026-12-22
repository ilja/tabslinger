//! The tools only the running app can carry out: playing, stopping and exporting. This checks
//! the call against the song and the disk, and hands the app a [`HostRequest`]; the app answers
//! with [`playback_reply`] or [`host_error`]. None of them ever opens a dialog.

use std::path::PathBuf;

use serde_json::{Map, Value, json};
use tabslinger_core::OpenDocument;

use crate::args::{ExportArgs, PlayArgs, ReadArgs};
use crate::call_tool::{Effect, ToolReply, check_guard, check_read_document, parse};
use crate::files;
use crate::replies::{error_reply, invalid_arguments, ok_map, reply};

/// The slowest and fastest play, in percent.
const SPEEDS: std::ops::RangeInclusive<u16> = 25..=200;

/// What the app is asked to do. Bars and tracks count from 0.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HostRequest {
    Play {
        from: usize,
        /// The last bar to play; None is the end of the song.
        to: Option<usize>,
        looping: Option<bool>,
        /// Percent.
        speed: Option<u16>,
    },
    Stop,
    Report,
    Export {
        path: PathBuf,
        /// None is the mix as the song plays it.
        tracks: Option<Vec<usize>>,
        from: usize,
        to: Option<usize>,
    },
}

/// What playback and the last export do now.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackReport {
    /// "stopped", "paused", "counting_in" or "playing".
    pub state: &'static str,
    /// The sounding bar from 0, and the transport's counter there.
    pub place: Option<(usize, String)>,
    pub speed: u16,
    pub looping: bool,
    /// The sound switch: "as_written", "clean" or "distorted".
    pub listening: &'static str,
    pub export: Option<ExportReport>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportReport {
    pub path: String,
    /// "exporting", "done", "failed" or "cancelled".
    pub state: &'static str,
    /// 0 to 1.
    pub progress: f64,
    /// Length of the finished file.
    pub seconds: Option<f64>,
    /// Why it failed.
    pub message: Option<String>,
}

pub fn playback_reply(open: &OpenDocument, report: &PlaybackReport) -> ToolReply {
    let mut map = ok_map(open);
    map.insert("state".into(), json!(report.state));
    if let Some((bar, counter)) = &report.place {
        map.insert("bar".into(), json!(bar + 1));
        map.insert("counter".into(), json!(counter));
    }
    map.insert("speed".into(), json!(report.speed));
    map.insert("loop".into(), json!(report.looping));
    map.insert("listening".into(), json!(report.listening));
    if let Some(export) = &report.export {
        let mut about = Map::new();
        about.insert("path".into(), json!(export.path));
        about.insert("state".into(), json!(export.state));
        about.insert(
            "progress".into(),
            json!((export.progress * 100.0).round() / 100.0),
        );
        if let Some(seconds) = export.seconds {
            about.insert("seconds".into(), json!((seconds * 10.0).round() / 10.0));
        }
        if let Some(message) = &export.message {
            about.insert("message".into(), json!(message));
        }
        map.insert("export".into(), Value::Object(about));
    }
    reply(false, map, Effect::None)
}

/// The app could not do what was asked.
pub fn host_error(open: &OpenDocument, code: &str, message: &str) -> ToolReply {
    error_reply(open, code, message, None)
}

pub(crate) fn play_tool(open: &mut OpenDocument, arguments: Map<String, Value>) -> ToolReply {
    let args: PlayArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_read_document(open, args.document.as_deref()) {
        return reply;
    }
    let (from, to) = match bars(open, args.from_bar, args.to_bar) {
        Ok(bars) => bars,
        Err(reply) => return reply,
    };
    if let Some(speed) = args.speed
        && !SPEEDS.contains(&speed)
    {
        return invalid_arguments(open, "speed is a percentage from 25 to 200.");
    }
    host(
        open,
        HostRequest::Play {
            from,
            to,
            looping: args.looping,
            speed: args.speed,
        },
    )
}

pub(crate) fn stop_playback_tool(
    open: &mut OpenDocument,
    arguments: Map<String, Value>,
) -> ToolReply {
    read_only(open, arguments, HostRequest::Stop)
}

pub(crate) fn get_playback_tool(
    open: &mut OpenDocument,
    arguments: Map<String, Value>,
) -> ToolReply {
    read_only(open, arguments, HostRequest::Report)
}

pub(crate) fn export_audio_tool(
    open: &mut OpenDocument,
    arguments: Map<String, Value>,
) -> ToolReply {
    let args: ExportArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    if let Err(reply) = check_guard(open, &args.guard) {
        return reply;
    }
    let (from, to) = match bars(open, args.from_bar, args.to_bar) {
        Ok(bars) => bars,
        Err(reply) => return reply,
    };
    let count = open.document().song().tracks.len();
    let tracks = match args.tracks {
        None => None,
        Some(numbers) => {
            let known = |&number: &u32| (1..=count).contains(&(number as usize));
            if numbers.is_empty() || !numbers.iter().all(known) {
                let message = format!("tracks lists track numbers from 1 to {count}.");
                return invalid_arguments(open, &message);
            }
            let mut tracks: Vec<usize> = numbers.iter().map(|&n| n as usize - 1).collect();
            tracks.sort_unstable();
            tracks.dedup();
            Some(tracks)
        }
    };
    let path = match files::check_wav_path(&args.path) {
        Ok(path) => path,
        Err(message) => return error_reply(open, "invalid_path", &message, None),
    };
    if files::exists(&path) {
        if !args.overwrite {
            return error_reply(
                open,
                "file_exists",
                &format!("{} exists.", args.path),
                Some("Pass overwrite true to replace it."),
            );
        }
        if !files::is_wav(&path) {
            let message = format!("{} is not a WAV file; it was not replaced.", args.path);
            return error_reply(open, "not_a_wav", &message, None);
        }
    }
    host(
        open,
        HostRequest::Export {
            path,
            tracks,
            from,
            to,
        },
    )
}

fn read_only(
    open: &mut OpenDocument,
    arguments: Map<String, Value>,
    request: HostRequest,
) -> ToolReply {
    let args: ReadArgs = match parse(arguments) {
        Ok(args) => args,
        Err(message) => return invalid_arguments(open, &message),
    };
    match check_read_document(open, args.document.as_deref()) {
        Ok(()) => host(open, request),
        Err(reply) => reply,
    }
}

/// A reply for the app to replace with what came of `request`.
fn host(open: &OpenDocument, request: HostRequest) -> ToolReply {
    reply(false, ok_map(open), Effect::Host(request))
}

/// Bars `first` to `last` from 1 as indices; the whole song by default.
fn bars(
    open: &OpenDocument,
    first: Option<u32>,
    last: Option<u32>,
) -> Result<(usize, Option<usize>), ToolReply> {
    let count = open.document().song().bars.len();
    let first = first.unwrap_or(1) as usize;
    let end = last.map_or(count, |last| last as usize);
    if first < 1 || first > end || end > count {
        let message = format!("from_bar and to_bar lie in 1 to {count}, in that order.");
        return Err(invalid_arguments(open, &message));
    }
    Ok((first - 1, last.map(|last| last as usize - 1)))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;
    use tabslinger_core::sample_song;

    use super::*;
    use crate::call_tool;

    fn call(open: &mut OpenDocument, tool: &str, arguments: Value) -> ToolReply {
        let arguments = arguments.as_object().cloned().expect("an object");
        call_tool(open, true, tool, arguments)
    }

    #[test]
    fn play_asks_the_app_for_bars_inside_the_song() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "play",
            json!({"from_bar": 2, "to_bar": 3, "loop": true, "speed": 50}),
        );
        assert_eq!(
            reply.effect,
            Effect::Host(HostRequest::Play {
                from: 1,
                to: Some(2),
                looping: Some(true),
                speed: Some(50),
            })
        );
        for wrong in [
            json!({"from_bar": 0}),
            json!({"from_bar": 9}),
            json!({"from_bar": 3, "to_bar": 2}),
            json!({"speed": 24}),
        ] {
            let reply = call(&mut open, "play", wrong);
            assert_eq!(reply.result["code"], "invalid_arguments");
            assert_eq!(reply.effect, Effect::None);
        }
    }

    #[test]
    fn export_follows_the_file_rules_of_save_as() {
        let dir = std::env::temp_dir().join(format!("tsm-export-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("a folder");
        let notes = dir.join("notes.wav");
        fs::write(&notes, "hello").expect("written");
        let mut open = OpenDocument::new(sample_song());
        let mut export = |path: &str, overwrite: bool, tracks: Value| {
            let mut arguments = json!({
                "document": "d1",
                "expected_revision": 0,
                "path": path,
                "overwrite": overwrite,
            });
            if !tracks.is_null() {
                arguments["tracks"] = tracks;
            }
            call(&mut open, "export_audio", arguments)
        };
        let code = |reply: ToolReply| reply.result["code"].clone();
        let notes = notes.to_string_lossy().into_owned();
        assert_eq!(code(export("song.wav", false, Value::Null)), "invalid_path");
        assert_eq!(
            code(export("/tmp/song.mp3", false, Value::Null)),
            "invalid_path"
        );
        assert_eq!(code(export(&notes, false, Value::Null)), "file_exists");
        assert_eq!(code(export(&notes, true, Value::Null)), "not_a_wav");
        assert_eq!(
            code(export("/tmp/song.wav", false, json!([2]))),
            "invalid_arguments"
        );
        let fine = dir.join("song.wav");
        let reply = export(&fine.to_string_lossy(), false, json!([1, 1]));
        assert_eq!(
            reply.effect,
            Effect::Host(HostRequest::Export {
                path: fine,
                tracks: Some(vec![0]),
                from: 0,
                to: None,
            })
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
