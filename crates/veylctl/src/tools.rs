//! The MCP tools, derived from the schema of [`Action`] so that they cannot drift.

use serde_json::{Map, Value, json};
use veyl_proto::Action;

/// `app.install` is offered as `app_install`; not every client accepts dots.
pub fn name(action_type: &str) -> String {
    action_type.replace('.', "_")
}

/// Every action type with the tool that requests it.
pub fn all() -> Vec<(String, Value)> {
    let schema = schemars::schema_for!(Action).to_value();
    let definitions = &schema["$defs"];
    let variants = schema["oneOf"].as_array().into_iter().flatten();
    variants
        .filter_map(|variant| {
            let action_type = variant["properties"]["type"]["const"].as_str()?;
            let input = object(inline(&variant["properties"]["args"], definitions));
            let tool = json!({
                "name": name(action_type),
                "description": variant["description"],
                "inputSchema": input,
            });
            Some((action_type.to_owned(), tool))
        })
        .collect()
}

/// Replaces every `$ref` by its definition. The action types are not recursive.
fn inline(schema: &Value, definitions: &Value) -> Value {
    match schema {
        Value::Object(map) => {
            let mut out = Map::new();
            if let Some(target) = map
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|r| r.strip_prefix("#/$defs/"))
                && let Value::Object(found) = inline(&definitions[target], definitions)
            {
                out = found;
            }
            // Keys beside the reference, such as a field description, win.
            for (key, value) in map.iter().filter(|(key, _)| *key != "$ref") {
                out.insert(key.clone(), inline(value, definitions));
            }
            Value::Object(out)
        }
        Value::Array(items) => items.iter().map(|i| inline(i, definitions)).collect(),
        other => other.clone(),
    }
}

/// Model APIs want a plain object at the top. `Setting` is a choice between
/// `{key, value}` pairs, so it is merged into one object. The exact pairing is
/// still checked when the call is parsed.
fn object(schema: Value) -> Value {
    let Some(choices) = schema["oneOf"].as_array() else {
        return schema;
    };
    let mut keys = Vec::new();
    let mut values: Vec<Value> = Vec::new();
    let mut pairs = Vec::new();
    for choice in choices {
        let key = &choice["properties"]["key"]["const"];
        let value = &choice["properties"]["value"];
        keys.push(key.clone());
        if !values.contains(value) {
            values.push(value.clone());
        }
        pairs.push(format!("{}: {value}", key.as_str().unwrap_or_default()));
    }
    json!({
        "type": "object",
        "properties": {
            "key": {"type": "string", "enum": keys},
            "value": {
                "anyOf": values,
                "description": format!("Depends on key. {}", pairs.join("; ")),
            },
        },
        "required": ["key", "value"],
        "additionalProperties": false,
    })
}
