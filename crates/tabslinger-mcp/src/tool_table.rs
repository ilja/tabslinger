//! Tool names, descriptions, kinds and input schemas.

use std::sync::Arc;

use rmcp::handler::server::tool::schema_for_input;
use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde_json::{Map, Value};
use tabslinger_core::{
    AddTrack, ClearMark, ClearRange, ClearSign, ClearTechnique, Command, DeleteBars, DeleteBeat,
    DeleteNote, DeleteTime, DeleteTrack, DuplicateTrack, InsertBars, InsertTime, MakeTuplet,
    MoveTrack, OpenDocument, RemoveTuplet, SetDuration, SetEnding, SetKey, SetMark, SetNote,
    SetRepeat, SetSection, SetSign, SetSongInfo, SetSwing, SetTechnique, SetTempo, SetTie,
    SetTimeSignature, SetTrack, SetVoicesEnabled, WriteBeat,
};

use crate::args::{
    BatchArgs, EditArgs, ExportArgs, GetBarsArgs, GetHistoryArgs, Guard, HistoryArgs, OpenArgs,
    PlayArgs, ReadArgs, SaveAsArgs, ValidateArgs,
};
use crate::batch::batch_tool;
use crate::call_tool::{
    ToolReply, history_tool, new_document_tool, open_tool, save_as_tool, save_tool, single_edit,
};
use crate::host_tools::{export_audio_tool, get_playback_tool, play_tool, stop_playback_tool};
use crate::read_tools::{read_bars, read_cursor, read_history, read_outline, read_validate};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToolKind {
    /// Works while agent edits are off; never needs expected_revision; readOnlyHint.
    Read,
    /// Changes the document or the disk; needs document + expected_revision.
    Write,
}

pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub kind: ToolKind,
    /// Root-object input schema.
    pub schema: fn() -> Arc<JsonObject>,
    pub(crate) run: Run,
}

type Arguments = Map<String, Value>;

/// How a tool call runs.
#[derive(Clone, Copy)]
pub(crate) enum Run {
    Call(fn(&mut OpenDocument, Arguments) -> ToolReply),
    /// One editing command, labelled with the tool name; also a batch step.
    Edit(fn(&mut OpenDocument, &'static str, Arguments) -> ToolReply),
}

/// A tool that runs the editing command `$command`.
macro_rules! edit_tool {
    ($name:literal, $command:ident, $description:expr) => {
        ToolDef {
            name: $name,
            description: $description,
            kind: ToolKind::Write,
            schema: || schema_for_input::<EditArgs<$command>>().expect("object schema"),
            run: Run::Edit(|open, label, args| {
                single_edit::<$command>(open, label, args, Command::$command)
            }),
        }
    };
}

/// In this order.
pub static TOOLS: &[ToolDef] = &[
    ToolDef {
        name: "get_outline",
        description: "Document id, revision, path, dirty flag, title, subtitle, artist, bar count, voices_enabled, tracks (tuning, tuning_preset, capo), tempo_changes, key_changes, time_signatures, sections, swing_changes and signs, each with the bar where it starts. Call this first.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
        run: Run::Call(read_outline),
    },
    ToolDef {
        name: "get_bars",
        description: "Read bars of one track. Meter, key and tempo are shown on the first bar read and where they change, a section on the bar it starts. format text (default) prints one line per beat starting with its pos; copy positions from here instead of computing them. A note prints as string:fret (x muted), ~ when tied, then its marks in braces separated by \"; \": legato, scrape down|up (pick scrape), slide shift|legato|down|up, slide-in below|above, vib slight|wide, pm, let-ring, ghost, staccato, accent [heavy], tap|slap|pop, trill <fret> <speed>, harm natural|artificial <semitones>|pinch|tapped <fret>|semi|feedback, lh T|1|2|3|4, rh p|i|m|a|c, bend <quarter tones>@<twelfths of the note> .... Marks of the whole beat follow the notes as beat{...}: whammy 0@0 -4@6 0@12, grace <string:fret length [legato|slide|bend]>, ... [on-beat], trem <speed>, strum down|up, rasg <pattern>, pick down|up, arpeggio down|up <time between strings>, rake down|up <strings asked>, ppp..fff, cresc|dim, fermata, barre <fret> or half barre <fret>, 8va|8vb|15ma|15mb (the staff only), swell in|out|both, wah open|closed|off, sound clean|distorted (the amp from this beat on), chord \"name\", text \"words\". A bar line also shows repeat-start, repeat-end x<plays>, ending 1,2, swing straight|eighths|sixteenths where the feel changes, and sign <name> as set_sign names it. format json returns the same as objects.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<GetBarsArgs>().expect("object schema"),
        run: Run::Call(read_bars),
    },
    ToolDef {
        name: "get_cursor",
        description: "The user's cursor: track, bar, voice, pos and string.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
        run: Run::Call(read_cursor),
    },
    ToolDef {
        name: "validate",
        description: "Warnings for the whole song or for bars first_bar to last_bar, in groups: errors; fill_warnings (bar_short, bar_long; delta = filled minus meter); dangling_techniques (a hammer-on or slide with no note on its string in the following beat); playability (stretch, too_many_fingers, string_conflict, fast_shift, let_ring_conflict, bend_range), each with a message saying what to change; signs (no_target: a D.S. without Segno, To Coda without Coda, al Fine or al Coda without its sign; unused_sign: a sign no jump uses). At most 200 entries; truncated counts the rest.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ValidateArgs>().expect("object schema"),
        run: Run::Call(read_validate),
    },
    ToolDef {
        name: "get_history",
        description: "Recent undo history, newest first: revision, author (user or agent), label, kind, touched bars.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<GetHistoryArgs>().expect("object schema"),
        run: Run::Call(read_history),
    },
    edit_tool!(
        "write_beat",
        WriteBeat,
        "Write a beat at pos with length (1 to 1/128), optional dots and tuplet (\"3:2\", nested outer first \"3:2/5:4\"; length is the written note value) and notes [{string, fret}]; empty notes writes a rest. Replaces beats it overlaps; never moves later beats; a beat crossing the barline is split and tied into the next bar."
    ),
    edit_tool!(
        "set_note",
        SetNote,
        "Put fret on one string of the beat at pos (a rest becomes a note). Replaces a fret already there."
    ),
    edit_tool!(
        "delete_note",
        DeleteNote,
        "Remove the note on one string; the last note leaves a rest of the same length."
    ),
    edit_tool!(
        "set_duration",
        SetDuration,
        "Change the length of the beat at pos, keeping its notes. Lengthening replaces overlapped beats; shortening leaves a rest."
    ),
    edit_tool!(
        "delete_beat",
        DeleteBeat,
        "Turn the beat at pos into a rest of the same length."
    ),
    edit_tool!(
        "set_tie",
        SetTie,
        "Tie the note at pos and string from the previous note on that string (also across a barline), or untie it with tied false."
    ),
    edit_tool!(
        "insert_bars",
        InsertBars,
        "Insert count empty bars before bar on every track; bar = bar count + 1 appends."
    ),
    edit_tool!(
        "delete_bars",
        DeleteBars,
        "Delete count bars starting at bar on every track."
    ),
    edit_tool!(
        "clear_range",
        ClearRange,
        "Empty one voice of one track in bars first_bar to last_bar."
    ),
    edit_tool!(
        "set_song_info",
        SetSongInfo,
        "Set the song's title, subtitle and artist; a field left out stays."
    ),
    edit_tool!(
        "set_tempo",
        SetTempo,
        "Set the tempo (20 to 400 bpm) from bar (default 1) up to the next tempo change: the following bars that had that bar's old tempo change too."
    ),
    edit_tool!(
        "set_key",
        SetKey,
        "Set the key, such as \"E minor\" or \"Bb major\", from bar (default 1) up to the next key change. Notes keep their frets and are respelled."
    ),
    edit_tool!(
        "set_time_signature",
        SetTimeSignature,
        "Set the time signature from bar (default 1) up to the next change. Beats are never moved or deleted; bars that are now short or long come back as warnings."
    ),
    edit_tool!(
        "set_swing",
        SetSwing,
        "Set the swing feel from bar (default 1) up to the next change: straight, eighths or sixteenths (2:1). Written notes and positions stay straight; only playback changes. Tuplets are not swung."
    ),
    edit_tool!(
        "set_section",
        SetSection,
        "Start a section with this name at bar, or remove the one there with name null."
    ),
    edit_tool!(
        "set_track",
        SetTrack,
        "Change a track's name, instrument, tuning (a preset id such as drop_d, or pitches by string) or capo (0 to 12; frets count from it). keep \"frets\" (default) keeps string and fret; keep \"pitches\" refingers notes, with their grace, trill and tapped frets, to sound the same and lists in unfit the notes it could not. Playback: sound \"clean\" or \"distorted\" (what the track starts with; set_mark with a sound mark changes it from a beat on), double_take (the part twice, left and right), volume 0 to 100 (80 by default), muted, solo."
    ),
    edit_tool!(
        "add_track",
        AddTrack,
        "Add a track with the song's bars, empty: name, and optionally instrument, tuning (default standard), capo (0 to 12) and at (its number; default last). The reply's track is its number. A song has at most 32 tracks."
    ),
    edit_tool!(
        "delete_track",
        DeleteTrack,
        "Delete a track and its notes; later tracks move up one number. A song keeps at least one."
    ),
    edit_tool!(
        "duplicate_track",
        DuplicateTrack,
        "Add a copy of a track with its notes, named \"name copy\", right after it. The reply's track is the copy's number."
    ),
    edit_tool!(
        "move_track",
        MoveTrack,
        "Give track the number to; the tracks between shift. The reply's track is its new number."
    ),
    edit_tool!(
        "set_voices_enabled",
        SetVoicesEnabled,
        "Turn voices 2 to 4 on or off for the song. They are off by default and writing to them needs them on. Turning them off fails with voices_in_use while they hold notes."
    ),
    edit_tool!(
        "make_tuplet",
        MakeTuplet,
        "Put the beats of one bar that start from pos to to_pos in a tuplet such as \"3:2\". Inside a tuplet they become a nested one. The beats stay together from the first one; freed time becomes rests, and beats that no longer fit cover later ones."
    ),
    edit_tool!(
        "remove_tuplet",
        RemoveTuplet,
        "Take the whole tuplet group of the beat at pos out of its innermost tuplet. Longer beats cover later ones."
    ),
    edit_tool!(
        "insert_time",
        InsertTime,
        "Insert rests of length (a fraction such as 1/4) before the beat at pos; later beats of that bar and voice move right, and those that pass the barline are dropped and listed in replaced."
    ),
    edit_tool!(
        "delete_time",
        DeleteTime,
        "Cut length out of the bar from the beat at pos; later beats of that bar and voice move left, so the bar gets short."
    ),
    edit_tool!(
        "set_technique",
        SetTechnique,
        "Put a technique on the note on string at pos: legato (hammer-on or pull-off to the next note on the string), slide_out (both may name the next note with to {bar, pos}), slide_in, vibrato, palm_mute, let_ring, ghost, staccato, accent, attack (tap, slap, pop), trill, harmonic, bend (points over the note in quarter tones), left_finger, right_finger or pick_scrape (direction down: falls, or up: the pick's edge along the winding for the length of the beat; the note must be muted, fret \"x\", on string 4, 5 or 6; it takes the place of slides, palm_mute and attack on the note and of the beat's strum, tremolo_picking, rasgueado, pick_stroke, rake and arpeggio). arpeggio (direction down starts at the lowest string, up at the highest; speed 1/16 slow, 1/32 default, 1/64 fast is the time between strings) rolls the chord from the beat on, clearly slower than a strum, the notes ringing on and the last string starting within the beat; it takes the place of strum, tremolo_picking, rasgueado, pick_stroke and rake, and takes to. whammy, grace (chained notes, before or on the beat), tremolo_picking, strum, rasgueado, pick_stroke, rake and arpeggio belong to the whole beat: leave string out. strum, tremolo_picking, pick_stroke, rake and arpeggio also take to. pick_stroke (direction down or up) is the bow sign over the tab, for a single note or a chord; playback plays an up stroke a little softer. It replaces rasgueado, rake and a strum of the other direction, and setting one of those removes it. For alternate picking set down on the beat and up between, one beat per step (batch). rake (direction down from the lower-sounding strings or up from the higher ones; strings 1 to 5, default 3) drags the pick across muted strings directly beside the beat's outermost note on that side and lands on the beat; with fewer strings there those are used, with none it fails with no_rake_string; with to, beats without a string there are passed over. Its time comes from the beat before, and play that starts on a raked beat (the start of the song, a cursor or selection, an export) starts that much earlier. rake replaces strum, rasgueado and grace on the beat, and setting one of those removes the rake. A rake whose note moved to where no string is beside it stays in the song, silent, and validate lists it as dangling_technique. palm_mute, let_ring, vibrato, staccato, accent and ghost also take to {bar, pos} for every beat up to it, on every string when string is left out. A muted note takes no harmonic, bend, trill, legato or vibrato."
    ),
    edit_tool!(
        "clear_technique",
        ClearTechnique,
        "Remove the technique of this type from the note on string at pos, or from a range with to."
    ),
    edit_tool!(
        "set_mark",
        SetMark,
        "Put a score mark on the beat at pos: dynamic (level ppp to fff), hairpin (direction crescendo or diminuendo; takes to {bar, pos}), barre (fret 1 to 24, half true for strings 1 to 3; drawn \"C VII\" over the tab; takes to; holds for every voice and playability counts its finger once), octave (shift 8va, 8vb, 15ma or 15mb: only the staff is written one or two octaves away, the tab, pitches and sound do not change; takes to; holds for every voice), fermata, chord_name (name), text, swell (shape \"in\": the guitar's volume knob rises from silence, so no pick attack is heard; \"out\": falls to silence, staying down until the next picked beat; \"both\": up then down; each beat set on its own swells by itself, and with to {bar, pos} the range is one swell (get_bars shows its later beats as joined); before the amp, so a distorted sound cleans up as the knob goes down), wah (pedal \"open\" (o), \"closed\" (+) or \"off\": the wah pedal from this beat until the next wah mark, one per track, before the amp; it glides to the next mark's position over at most a quarter note before it), or sound (sound \"clean\" or \"distorted\": the track plays this amp from this beat until the next sound mark, in every voice; before the first one the sound of set_track counts; a different sound mark of another voice at the same pos is removed. With to {bar, pos} the sound covers that range only: sound marks of every voice inside it go, and the first beat after it gets a mark that keeps its sound). Names and texts have 1 to 64 characters."
    ),
    edit_tool!(
        "clear_mark",
        ClearMark,
        "Remove the mark of this type from the beat at pos (a hairpin, barre, octave or swell also from a range with to; barre, octave, swell and wah from every voice; a sound mark from every voice at that pos). A sound with to {bar, pos} removes the sound marks inside that range, and the music after it keeps its sound."
    ),
    edit_tool!(
        "set_repeat",
        SetRepeat,
        "Repeat signs of bar: start true or false; end true, or false or null to remove; count (2 to 16) is how often the passage plays and also sets the end sign."
    ),
    edit_tool!(
        "set_ending",
        SetEnding,
        "Put ending numbers such as [1] over bars bar to last_bar (default bar); [] removes them."
    ),
    edit_tool!(
        "set_sign",
        SetSign,
        "Put a sign on bar. segno and coda stand at its start; to_coda, fine, dc, dc_al_fine, dc_al_coda, ds, ds_al_fine and ds_al_coda at its end. A bar takes one sign at each end. A jump is taken once; after it repeats are not taken again and the last ending plays. al_fine stops after the Fine bar; al_coda goes from To Coda to the Coda. validate reports jumps without a target."
    ),
    edit_tool!(
        "clear_sign",
        ClearSign,
        "Remove the signs of bar: at \"start\", \"end\" or, left out, both."
    ),
    ToolDef {
        name: "batch",
        description: "Run steps in order on a working copy and commit them as one undo step, all or nothing. Steps are edit tools plus get_bars and validate reads. dry_run checks without committing; require_complete rolls back when a touched bar is short or long. The reply's warnings include up to 20 playability warnings for the changed bars.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<BatchArgs>().expect("object schema"),
        run: Run::Call(batch_tool),
    },
    ToolDef {
        name: "undo",
        description: "Undo one of your own edits as a new history entry. revision names the edit; it fails with conflict when a later step changed the same bars. Never undoes user steps.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<HistoryArgs>().expect("object schema"),
        run: Run::Call(|open, args| history_tool(open, args, false)),
    },
    ToolDef {
        name: "redo",
        description: "Redo one of your undone edits as a new history entry; revision is the edit's revision, not the undo's.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<HistoryArgs>().expect("object schema"),
        run: Run::Call(|open, args| history_tool(open, args, true)),
    },
    ToolDef {
        name: "new_document",
        description: "Replace the open document with a new one (one track, standard tuning, 4/4, 120 bpm, C major, 4 empty bars). Fails with unsaved_changes; save first.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<Guard>().expect("object schema"),
        run: Run::Call(new_document_tool),
    },
    ToolDef {
        name: "open",
        description: "Open a .tabslinger file by absolute path. Fails with unsaved_changes; save first.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<OpenArgs>().expect("object schema"),
        run: Run::Call(open_tool),
    },
    ToolDef {
        name: "save",
        description: "Save to the document's file. Fails with no_path for a new document; use save_as.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<Guard>().expect("object schema"),
        run: Run::Call(save_tool),
    },
    ToolDef {
        name: "save_as",
        description: "Save to an absolute path ending in .tabslinger. An existing file is replaced only with overwrite true and only when it is a TabSlinger document.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<SaveAsArgs>().expect("object schema"),
        run: Run::Call(save_as_tool),
    },
    ToolDef {
        name: "play",
        description: "Play the song in the app so that the user hears it, from from_bar to to_bar. It goes on until the end or stop_playback.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<PlayArgs>().expect("object schema"),
        run: Run::Call(play_tool),
    },
    ToolDef {
        name: "stop_playback",
        description: "Stop the app's playback.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
        run: Run::Call(stop_playback_tool),
    },
    ToolDef {
        name: "get_playback",
        description: "Whether the app plays (stopped, paused, counting_in or playing), the sounding bar, speed and loop, listening (the user's switch: as_written, clean or distorted; it changes only what is heard), and the progress or outcome of the last audio export.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
        run: Run::Call(get_playback_tool),
    },
    ToolDef {
        name: "export_audio",
        description: "Write the song, or bars from_bar to to_bar, as a 16-bit stereo WAV at an absolute path ending in .wav, with the ring of the last notes, always in the written sounds. Replies when the file is written, or with export.state exporting for a long one; then poll get_playback. An existing file is replaced only with overwrite true and only when it is a WAV file.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<ExportArgs>().expect("object schema"),
        run: Run::Call(export_audio_tool),
    },
];

/// rmcp Tool values for tools/list.
pub fn mcp_tools() -> Vec<Tool> {
    TOOLS
        .iter()
        .map(|definition| {
            let is_read = definition.kind == ToolKind::Read;
            Tool::new(
                definition.name,
                definition.description,
                (definition.schema)(),
            )
            .with_annotations(
                ToolAnnotations::new()
                    .read_only(is_read)
                    .destructive(!is_read)
                    .idempotent(is_read)
                    .open_world(false),
            )
        })
        .collect()
}

pub fn tool(name: &str) -> Option<&'static ToolDef> {
    TOOLS.iter().find(|definition| definition.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_listed_in_order() {
        let names: Vec<&str> = TOOLS.iter().map(|definition| definition.name).collect();
        assert_eq!(
            names,
            vec![
                "get_outline",
                "get_bars",
                "get_cursor",
                "validate",
                "get_history",
                "write_beat",
                "set_note",
                "delete_note",
                "set_duration",
                "delete_beat",
                "set_tie",
                "insert_bars",
                "delete_bars",
                "clear_range",
                "set_song_info",
                "set_tempo",
                "set_key",
                "set_time_signature",
                "set_swing",
                "set_section",
                "set_track",
                "add_track",
                "delete_track",
                "duplicate_track",
                "move_track",
                "set_voices_enabled",
                "make_tuplet",
                "remove_tuplet",
                "insert_time",
                "delete_time",
                "set_technique",
                "clear_technique",
                "set_mark",
                "clear_mark",
                "set_repeat",
                "set_ending",
                "set_sign",
                "clear_sign",
                "batch",
                "undo",
                "redo",
                "new_document",
                "open",
                "save",
                "save_as",
                "play",
                "stop_playback",
                "get_playback",
                "export_audio",
            ]
        );
    }

    #[test]
    fn every_schema_root_is_an_object_and_write_beat_requires_its_fields() {
        for definition in TOOLS {
            let schema = (definition.schema)();
            assert_eq!(
                schema.get("type").and_then(|v| v.as_str()),
                Some("object"),
                "{}",
                definition.name
            );
        }
        let write_beat = (tool("write_beat").unwrap().schema)();
        assert_eq!(
            write_beat["required"],
            serde_json::json!(["document", "expected_revision", "bar", "pos", "length"])
        );
        assert_eq!(
            write_beat["properties"]["track"]["default"],
            serde_json::json!(1)
        );
        let outline = (tool("get_outline").unwrap().schema)();
        let required = outline
            .get("required")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len);
        assert_eq!(required, 0);
    }

    #[test]
    fn mcp_tools_mark_reads_read_only() {
        for tool_value in mcp_tools() {
            let definition = tool(&tool_value.name).unwrap();
            let annotations = tool_value.annotations.unwrap();
            assert_eq!(
                annotations.read_only_hint,
                Some(definition.kind == ToolKind::Read),
                "{}",
                definition.name
            );
        }
    }

    #[test]
    fn every_tool_dispatches() {
        let mut open = tabslinger_core::OpenDocument::new(tabslinger_core::sample_song());
        for definition in TOOLS {
            let reply = crate::call_tool(&mut open, true, definition.name, Default::default());
            assert_ne!(reply.result["code"], "unknown_tool", "{}", definition.name);
        }
    }
}
