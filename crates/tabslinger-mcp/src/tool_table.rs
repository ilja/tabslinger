//! Tool names, descriptions, kinds and input schemas.

use std::sync::Arc;

use rmcp::handler::server::tool::schema_for_input;
use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use tabslinger_core::{
    ClearRange, DeleteBars, DeleteBeat, DeleteNote, InsertBars, SetDuration, SetNote, SetTie,
    WriteBeat,
};

use crate::args::{
    BatchArgs, EditArgs, GetBarsArgs, GetHistoryArgs, Guard, HistoryArgs, OpenArgs, ReadArgs,
    SaveAsArgs,
};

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
}

/// In this order.
pub static TOOLS: &[ToolDef] = &[
    ToolDef {
        name: "get_outline",
        description: "Document id, revision, path, dirty flag, title, tempo, key, tracks with tunings, time signatures and bar count. Call this first.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
    },
    ToolDef {
        name: "get_bars",
        description: "Read bars of one track. format text (default) prints one line per beat starting with its pos; copy positions from here instead of computing them. format json returns the same as objects.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<GetBarsArgs>().expect("object schema"),
    },
    ToolDef {
        name: "get_cursor",
        description: "The user's cursor: track, bar, voice, pos and string.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
    },
    ToolDef {
        name: "validate",
        description: "Bar-fill warnings for the whole song (bar_short, bar_long with delta = filled minus meter).",
        kind: ToolKind::Read,
        schema: || schema_for_input::<ReadArgs>().expect("object schema"),
    },
    ToolDef {
        name: "get_history",
        description: "Recent undo history, newest first: revision, author (user or agent), label, kind, touched bars.",
        kind: ToolKind::Read,
        schema: || schema_for_input::<GetHistoryArgs>().expect("object schema"),
    },
    ToolDef {
        name: "write_beat",
        description: "Write a beat at pos with length (1 to 1/128), optional dots and tuplet (\"3:2\") and notes [{string, fret}]; empty notes writes a rest. Replaces beats it overlaps; never moves later beats; a beat crossing the barline is split and tied into the next bar.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<WriteBeat>>().expect("object schema"),
    },
    ToolDef {
        name: "set_note",
        description: "Put fret on one string of the beat at pos (a rest becomes a note). Replaces a fret already there.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<SetNote>>().expect("object schema"),
    },
    ToolDef {
        name: "delete_note",
        description: "Remove the note on one string; the last note leaves a rest of the same length.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<DeleteNote>>().expect("object schema"),
    },
    ToolDef {
        name: "set_duration",
        description: "Change the length of the beat at pos, keeping its notes. Lengthening replaces overlapped beats; shortening leaves a rest.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<SetDuration>>().expect("object schema"),
    },
    ToolDef {
        name: "delete_beat",
        description: "Turn the beat at pos into a rest of the same length.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<DeleteBeat>>().expect("object schema"),
    },
    ToolDef {
        name: "set_tie",
        description: "Tie the note at pos and string from the previous note on that string (also across a barline), or untie it with tied false.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<SetTie>>().expect("object schema"),
    },
    ToolDef {
        name: "insert_bars",
        description: "Insert count empty bars before bar on every track; bar = bar count + 1 appends.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<InsertBars>>().expect("object schema"),
    },
    ToolDef {
        name: "delete_bars",
        description: "Delete count bars starting at bar on every track.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<DeleteBars>>().expect("object schema"),
    },
    ToolDef {
        name: "clear_range",
        description: "Empty one voice of one track in bars first_bar to last_bar.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<EditArgs<ClearRange>>().expect("object schema"),
    },
    ToolDef {
        name: "batch",
        description: "Run steps in order on a working copy and commit them as one undo step, all or nothing. Steps are edit tools plus get_bars and validate reads. dry_run checks without committing; require_complete rolls back when a touched bar is short or long.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<BatchArgs>().expect("object schema"),
    },
    ToolDef {
        name: "undo",
        description: "Undo one of your own edits as a new history entry. revision names the edit; it fails with conflict when a later step changed the same bars. Never undoes user steps.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<HistoryArgs>().expect("object schema"),
    },
    ToolDef {
        name: "redo",
        description: "Redo one of your undone edits as a new history entry; revision is the edit's revision, not the undo's.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<HistoryArgs>().expect("object schema"),
    },
    ToolDef {
        name: "new_document",
        description: "Replace the open document with a new one (one track, standard tuning, 4/4, 120 bpm, C major, 4 empty bars). Fails with unsaved_changes; save first.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<Guard>().expect("object schema"),
    },
    ToolDef {
        name: "open",
        description: "Open a .tabslinger file by absolute path. Fails with unsaved_changes; save first.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<OpenArgs>().expect("object schema"),
    },
    ToolDef {
        name: "save",
        description: "Save to the document's file. Fails with no_path for a new document; use save_as.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<Guard>().expect("object schema"),
    },
    ToolDef {
        name: "save_as",
        description: "Save to an absolute path ending in .tabslinger. An existing file is replaced only with overwrite true and only when it is a TabSlinger document.",
        kind: ToolKind::Write,
        schema: || schema_for_input::<SaveAsArgs>().expect("object schema"),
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
    fn tool_names_are_the_twenty_one_tools_in_order() {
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
                "batch",
                "undo",
                "redo",
                "new_document",
                "open",
                "save",
                "save_as",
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
}
