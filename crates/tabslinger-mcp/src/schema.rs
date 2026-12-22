//! The input schemas of the tools, closed: an object takes the keys it names and no others.

use std::sync::Arc;

use rmcp::handler::server::tool::schema_for_input;
use rmcp::model::JsonObject;
use schemars::JsonSchema;
use serde_json::{Map, Value};

/// Keys whose values are schemas, or maps and lists of them.
const SCHEMA_KEYS: [&str; 6] = ["properties", "$defs", "items", "allOf", "anyOf", "oneOf"];

/// The input schema of `T` with `additionalProperties: false` on every object.
pub(crate) fn closed_schema<T: JsonSchema + 'static>() -> Arc<JsonObject> {
    let root = schema_for_input::<T>().expect("object schema");
    let empty = Map::new();
    let definitions = root
        .get("$defs")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    Arc::new(closed(&root, definitions))
}

/// The definition that `schema` refers to.
pub(crate) fn referred<'a>(
    schema: &JsonObject,
    definitions: &'a JsonObject,
) -> Option<&'a JsonObject> {
    let name = schema.get("$ref")?.as_str()?.strip_prefix("#/$defs/")?;
    definitions.get(name)?.as_object()
}

fn closed(schema: &JsonObject, definitions: &JsonObject) -> JsonObject {
    // A `$ref` beside own properties is one object in two parts, which `additionalProperties`
    // cannot close: each part would refuse the keys of the other.
    if schema.contains_key("properties")
        && let Some(definition) = referred(schema, definitions)
    {
        return closed(&joined(schema, definition), definitions);
    }
    let mut out: JsonObject = schema
        .iter()
        .map(|(key, value)| {
            let value = if SCHEMA_KEYS.contains(&key.as_str()) {
                closed_within(key, value, definitions)
            } else {
                value.clone()
            };
            (key.clone(), value)
        })
        .collect();
    if out.contains_key("properties") {
        out.insert("additionalProperties".into(), Value::Bool(false));
    }
    out
}

fn closed_within(key: &str, value: &Value, definitions: &JsonObject) -> Value {
    let close = |value: &Value| {
        value.as_object().map_or_else(
            || value.clone(),
            |schema| closed(schema, definitions).into(),
        )
    };
    match value {
        // Maps from a name to a schema.
        Value::Object(named) if key == "properties" || key == "$defs" => named
            .iter()
            .map(|(name, schema)| (name.clone(), close(schema)))
            .collect::<JsonObject>()
            .into(),
        Value::Array(schemas) => schemas.iter().map(close).collect(),
        _ => close(value),
    }
}

/// `schema` and the `definition` it refers to as one schema; each alternative of the definition
/// gets the keys of `schema`.
fn joined(schema: &JsonObject, definition: &JsonObject) -> JsonObject {
    let mut own = schema.clone();
    own.remove("$ref");
    if let Some(alternatives) = definition.get("oneOf").and_then(Value::as_array) {
        let alternatives: Vec<Value> = alternatives
            .iter()
            .filter_map(Value::as_object)
            .map(|alternative| joined(&own, alternative).into())
            .collect();
        let description = own.remove("description");
        return description
            .map(|text| ("description".to_string(), text))
            .into_iter()
            .chain([("oneOf".to_string(), alternatives.into())])
            .collect();
    }
    let mut out = definition.clone();
    for (key, value) in own {
        match (out.get_mut(&key), value) {
            (Some(Value::Object(theirs)), Value::Object(ours)) => theirs.extend(ours),
            (Some(Value::Array(theirs)), Value::Array(ours)) => theirs.extend(ours),
            (_, value) => {
                out.insert(key, value);
            }
        }
    }
    out
}
