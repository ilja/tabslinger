//! Refusing arguments that a tool's input schema does not name, at any depth.

use rmcp::model::JsonObject;
use serde_json::{Map, Value};

use crate::schema::referred;
use crate::tool_table::ToolDef;

/// What a batch step says on its own tool's behalf.
const STEP_KEY: &str = "tool";
/// The batch's own arguments, which its steps do without.
const GUARD_KEYS: [&str; 2] = ["document", "expected_revision"];
/// Batch steps are checked one by one, each against its own tool.
const STEPS_KEY: &str = "steps";

/// The message for arguments of a tool call that `tool` does not have.
pub(crate) fn unknown_in_call(tool: &ToolDef, arguments: &Map<String, Value>) -> Option<String> {
    let mut arguments = arguments.clone();
    if tool.name == "batch" {
        arguments.remove(STEPS_KEY);
    }
    unknown(tool.name, &(tool.schema)(), &[], arguments)
}

/// The same for a batch step, which carries its tool name and no document.
pub(crate) fn unknown_in_step(tool: &ToolDef, step: &Map<String, Value>) -> Option<String> {
    let mut step = step.clone();
    step.remove(STEP_KEY);
    unknown(tool.name, &(tool.schema)(), &GUARD_KEYS, step)
}

/// The keys of one object that its schema does not name.
struct Unknown {
    /// Where the object is, such as "notes[0]"; empty for the arguments themselves.
    path: String,
    keys: Vec<String>,
    valid: Vec<String>,
}

fn unknown(
    tool_name: &str,
    schema: &JsonObject,
    not_here: &[&str],
    arguments: Map<String, Value>,
) -> Option<String> {
    let empty = Map::new();
    let definitions = schema
        .get("$defs")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let mut schema = schema.clone();
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        properties.retain(|name, _| !not_here.contains(&name.as_str()));
    }
    let Unknown { path, keys, valid } = find(&schema, definitions, &Value::Object(arguments), "")?;
    let valid = valid.join(", ");
    Some(if path.is_empty() {
        format!(
            "{tool_name} has no argument {}. Its arguments are {valid}.",
            keys.join(", ")
        )
    } else {
        let keys: Vec<String> = keys.iter().map(|key| format!("{path}.{key}")).collect();
        format!(
            "{tool_name} has no argument {}. The keys of {path} are {valid}.",
            keys.join(", ")
        )
    })
}

/// The first object in `value`, itself included, with keys its place in `schema` does not name.
/// A value of another shape than the schema's is left for parsing to refuse.
fn find(
    schema: &JsonObject,
    definitions: &JsonObject,
    value: &Value,
    path: &str,
) -> Option<Unknown> {
    match value {
        Value::Object(object) => {
            let schema = only_fitting(schema, definitions, object)?;
            let properties = schema.get("properties")?.as_object()?;
            let keys: Vec<String> = object
                .keys()
                .filter(|key| !properties.contains_key(*key))
                .cloned()
                .collect();
            if !keys.is_empty() {
                let mut valid: Vec<String> = properties.keys().cloned().collect();
                valid.sort();
                let path = path.to_string();
                return Some(Unknown { path, keys, valid });
            }
            object.iter().find_map(|(key, value)| {
                let at = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                find(properties.get(key)?.as_object()?, definitions, value, &at)
            })
        }
        Value::Array(values) => {
            let items = shapes(schema, definitions)
                .into_iter()
                .find_map(|shape| shape.get("items")?.as_object())?;
            values.iter().enumerate().find_map(|(index, value)| {
                find(items, definitions, value, &format!("{path}[{index}]"))
            })
        }
        _ => None,
    }
}

/// `schema` with its references followed and its alternatives taken apart.
fn shapes<'a>(schema: &'a JsonObject, definitions: &'a JsonObject) -> Vec<&'a JsonObject> {
    if let Some(definition) = referred(schema, definitions) {
        return shapes(definition, definitions);
    }
    let alternatives: Vec<&JsonObject> = ["allOf", "anyOf", "oneOf"]
        .into_iter()
        .filter_map(|key| schema.get(key)?.as_array())
        .flatten()
        .filter_map(Value::as_object)
        .collect();
    if alternatives.is_empty() {
        return vec![schema];
    }
    alternatives
        .into_iter()
        .flat_map(|alternative| shapes(alternative, definitions))
        .collect()
}

/// The one object shape `object` is meant to have, told apart by its constant keys such as
/// "type".
fn only_fitting<'a>(
    schema: &'a JsonObject,
    definitions: &'a JsonObject,
    object: &Map<String, Value>,
) -> Option<&'a JsonObject> {
    let mut fitting = shapes(schema, definitions).into_iter().filter(|shape| {
        let properties = shape.get("properties").and_then(Value::as_object);
        properties.is_some_and(|properties| {
            properties.iter().all(|(key, property)| {
                property
                    .get("const")
                    .is_none_or(|constant| object.get(key) == Some(constant))
            })
        })
    });
    let shape = fitting.next()?;
    fitting.next().is_none().then_some(shape)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};
    use tabslinger_core::{OpenDocument, sample_song};

    use super::*;
    use crate::call_tool::call_tool;
    use crate::tool_table::{TOOLS, tool};

    fn call(open: &mut OpenDocument, name: &str, arguments: Value) -> Value {
        let Value::Object(arguments) = arguments else {
            panic!("arguments are an object");
        };
        call_tool(open, true, name, arguments).result
    }

    /// Calls with a key that has no place, as `(tool, arguments, message)`.
    fn misplaced() -> Vec<(&'static str, Value, &'static str)> {
        let at = json!({"bar": 1, "pos": "0"});
        let with = |more: Value| {
            let mut arguments = at.clone();
            let more = more.as_object().expect("an object").clone();
            arguments.as_object_mut().expect("an object").extend(more);
            arguments
        };
        vec![
            (
                "write_beat",
                with(json!({"length": "1/4",
                    "notes": [{"string": 1, "fret": 5, "tied": true, "vibrato": "wide"}]})),
                "write_beat has no argument notes[0].tied, notes[0].vibrato. The keys of notes[0] are fret, string.",
            ),
            (
                "set_mark",
                with(json!({"mark": {"type": "swell", "shape": "in", "too": "2"}})),
                "set_mark has no argument mark.too. The keys of mark are shape, type.",
            ),
            (
                "set_mark",
                with(
                    json!({"mark": {"type": "fermata"}, "to": {"bar": 2, "pos": "0", "voice": 2}}),
                ),
                "set_mark has no argument to.voice. The keys of to are bar, pos.",
            ),
            (
                "set_technique",
                with(
                    json!({"string": 1, "technique": {"type": "harmonic", "kind": "natural", "fret": 12}}),
                ),
                "set_technique has no argument technique.fret. The keys of technique are kind, type.",
            ),
            (
                "set_technique",
                with(json!({"technique": {"type": "grace",
                    "notes": [{"string": 1, "fret": 3}, {"string": 1, "fret": 5, "slide": true}]}})),
                "set_technique has no argument technique.notes[1].slide. The keys of technique.notes[1] are fret, length, string, transition.",
            ),
            (
                "set_technique",
                with(json!({"string": 1, "technique": {"type": "bend",
                    "points": [{"time": 0, "quarter_tones": 0, "curve": 1}, {"time": 12, "quarter_tones": 4}]}})),
                "set_technique has no argument technique.points[0].curve. The keys of technique.points[0] are quarter_tones, time.",
            ),
        ]
    }

    #[test]
    fn a_misplaced_nested_key_is_refused_with_its_path_alone_and_in_a_batch() {
        let mut open = OpenDocument::new(sample_song());
        for (name, arguments, message) in misplaced() {
            let mut single = arguments.clone();
            single["document"] = json!("d1");
            single["expected_revision"] = json!(0);
            let reply = call(&mut open, name, single);
            assert_eq!(reply["code"], "invalid_arguments", "{reply}");
            assert_eq!(reply["message"], message);

            let mut step = arguments;
            step["tool"] = json!(name);
            let reply = call(
                &mut open,
                "batch",
                json!({"document": "d1", "expected_revision": 0,
                    "steps": [{"tool": "set_tempo", "bpm": 80}, step]}),
            );
            assert_eq!(reply["failed_step"], 2, "{reply}");
            assert_eq!(reply["message"], message);
        }
        assert_eq!(open.document().revision(), 0);
    }

    #[test]
    fn steps_sent_to_a_tool_other_than_batch_are_refused() {
        let mut open = OpenDocument::new(sample_song());
        let reply = call(
            &mut open,
            "set_tempo",
            json!({"document": "d1", "expected_revision": 0, "bar": 1, "bpm": 90,
                "steps": [{"tool": "set_tempo", "bar": 3, "bpm": 140}]}),
        );
        assert_eq!(reply["code"], "invalid_arguments", "{reply}");
        let message = reply["message"].as_str().expect("a message");
        assert!(
            message.starts_with("set_tempo has no argument steps."),
            "{message}"
        );
        assert_eq!(open.document().revision(), 0);
    }

    #[test]
    fn every_shape_of_a_nested_argument_is_still_taken() {
        let techniques = [
            json!({"type": "legato"}),
            json!({"type": "vibrato"}),
            json!({"type": "accent", "strength": "heavy"}),
            json!({"type": "trill", "fret": 12, "speed": "1/64"}),
            json!({"type": "harmonic", "kind": "natural"}),
            json!({"type": "harmonic", "kind": "artificial"}),
            json!({"type": "harmonic", "kind": "artificial", "touch": 7}),
            json!({"type": "harmonic", "kind": "tapped", "fret": 14}),
            json!({"type": "grace", "on_beat": true,
                "notes": [{"string": 1, "fret": "x", "length": "1/16", "transition": null}]}),
            json!({"type": "bend", "points": [{"time": 0, "quarter_tones": 0}, {"time": 12, "quarter_tones": 4}]}),
            json!({"type": "rake", "direction": "up", "strings": 2}),
            json!({"type": "arpeggio", "direction": "down", "speed": "1/16"}),
        ];
        let set_technique = tool("set_technique").expect("a tool");
        for technique in techniques {
            let step = json!({"tool": "set_technique", "bar": 1, "pos": "0", "string": null,
                "to": null, "technique": technique});
            let step = step.as_object().expect("an object");
            assert_eq!(unknown_in_step(set_technique, step), None);
        }
        let set_track = tool("set_track").expect("a tool");
        let tuning = json!({"1": "E4", "2": "B3", "3": "G3", "4": "D3", "5": "A2", "6": "D2"});
        let call = json!({"tuning": tuning, "volume": 50, "muted": true});
        let call = call.as_object().expect("an object");
        assert_eq!(unknown_in_call(set_track, call), None);
    }

    /// Every object schema inside `schema`.
    fn objects<'a>(schema: &'a Value, found: &mut Vec<&'a JsonObject>) {
        match schema {
            Value::Object(object) => {
                if object.contains_key("properties") {
                    found.push(object);
                }
                object.values().for_each(|value| objects(value, found));
            }
            Value::Array(values) => values.iter().for_each(|value| objects(value, found)),
            _ => {}
        }
    }

    #[test]
    fn every_input_schema_allows_no_additional_properties() {
        for definition in TOOLS {
            let schema = Value::Object((*(definition.schema)()).clone());
            let mut found = Vec::new();
            objects(&schema, &mut found);
            for object in found {
                assert_eq!(
                    object["additionalProperties"],
                    json!(false),
                    "{}: {object:?}",
                    definition.name
                );
                // Closed in one part, an object would refuse the keys of its other part.
                let composed = ["$ref", "allOf", "anyOf", "oneOf"];
                assert!(
                    composed.iter().all(|key| !object.contains_key(*key)),
                    "{}: {object:?}",
                    definition.name
                );
            }
        }
    }
}
