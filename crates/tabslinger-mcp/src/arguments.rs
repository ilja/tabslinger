//! Refusing arguments that a tool's input schema does not name.

use std::collections::BTreeSet;

use rmcp::model::JsonObject;
use serde_json::{Map, Value};

use crate::tool_table::ToolDef;

/// What a batch step says on its own tool's behalf.
const STEP_KEY: &str = "tool";
/// The batch's own arguments, which its steps do without.
const GUARD_KEYS: [&str; 2] = ["document", "expected_revision"];

/// The message for arguments of a tool call that `tool` does not have.
pub(crate) fn unknown_in_call(tool: &ToolDef, arguments: &Map<String, Value>) -> Option<String> {
    unknown(tool.name, &names(tool), arguments.keys())
}

/// The same for a batch step, which carries its tool name and no document.
pub(crate) fn unknown_in_step(tool: &ToolDef, step: &Map<String, Value>) -> Option<String> {
    let mut valid = names(tool);
    for key in GUARD_KEYS {
        valid.remove(key);
    }
    let given = step.keys().filter(|key| *key != STEP_KEY);
    unknown(tool.name, &valid, given)
}

fn unknown<'a>(
    tool_name: &str,
    valid: &BTreeSet<String>,
    given: impl Iterator<Item = &'a String>,
) -> Option<String> {
    let unknown: Vec<&str> = given
        .filter(|name| !valid.contains(*name))
        .map(String::as_str)
        .collect();
    if unknown.is_empty() {
        return None;
    }
    let valid: Vec<&str> = valid.iter().map(String::as_str).collect();
    Some(format!(
        "{tool_name} has no argument {}. Its arguments are {}.",
        unknown.join(", "),
        valid.join(", ")
    ))
}

/// Every top-level argument name of the tool's schema, its alternatives included.
fn names(tool: &ToolDef) -> BTreeSet<String> {
    let schema = (tool.schema)();
    let mut names = BTreeSet::new();
    collect(&schema, &schema, &mut names);
    names
}

fn collect(root: &JsonObject, schema: &JsonObject, names: &mut BTreeSet<String>) {
    if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
        names.extend(properties.keys().cloned());
    }
    let definition = schema
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|path| path.strip_prefix("#/$defs/"))
        .and_then(|name| root.get("$defs")?.get(name)?.as_object());
    if let Some(definition) = definition {
        collect(root, definition, names);
    }
    let alternatives = ["allOf", "anyOf", "oneOf"]
        .into_iter()
        .filter_map(|key| schema.get(key)?.as_array())
        .flatten()
        .filter_map(Value::as_object);
    for alternative in alternatives {
        collect(root, alternative, names);
    }
}
