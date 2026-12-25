//! Example values for the schemas of an OpenAPI file.

use serde_json::{Map, Value, json};

const MAX_DEPTH: usize = 8;
/// Schemas that refer to each other can grow without end.
const MAX_VALUES: usize = 2000;
const MAX_REFERENCES: usize = 16;

/// Follows `$ref` inside the file. A reference that leads nowhere gives `null`.
pub fn resolve<'v>(document: &'v Value, mut value: &'v Value) -> &'v Value {
    for _ in 0..MAX_REFERENCES {
        match value["$ref"].as_str() {
            Some(reference) => {
                value = reference
                    .strip_prefix('#')
                    .and_then(|path| document.pointer(path))
                    .unwrap_or(&Value::Null);
            }
            None => return value,
        }
    }
    &Value::Null
}

/// The example of a media type, or one made from its schema.
pub fn example_of(document: &Value, media: &Value) -> Value {
    let named = media["examples"].as_object().and_then(|examples| examples.values().next());
    let named = named.map(|example| &resolve(document, example)["value"]);
    if let Some(example) = media.get("example").or(named).filter(|example| !example.is_null()) {
        return example.clone();
    }
    Builder { document, values_left: MAX_VALUES }.build(&media["schema"], MAX_DEPTH)
}

struct Builder<'a> {
    document: &'a Value,
    values_left: usize,
}

impl Builder<'_> {
    fn build(&mut self, schema: &Value, depth_left: usize) -> Value {
        let schema = resolve(self.document, schema);
        let given = [&schema["example"], &schema["examples"][0], &schema["default"], &schema["enum"][0]];
        if let Some(given) = given.into_iter().find(|given| !given.is_null()) {
            return given.clone();
        }
        let (Some(depth_left), Some(values_left)) =
            (depth_left.checked_sub(1), self.values_left.checked_sub(1))
        else {
            return Value::Null;
        };
        self.values_left = values_left;

        if let Some(parts) = schema["allOf"].as_array() {
            let mut merged = Map::new();
            for part in parts {
                if let Value::Object(fields) = self.build(part, depth_left) {
                    merged.extend(fields);
                }
            }
            merged.extend(self.build_fields(schema, depth_left));
            return merged.into();
        }
        for choice in ["oneOf", "anyOf"] {
            if schema[choice][0].is_object() {
                return self.build(&schema[choice][0], depth_left);
            }
        }
        // Version 3.1 allows a list of types.
        let kind = schema["type"].as_str().or(schema["type"][0].as_str()).unwrap_or_default();
        match kind {
            "string" => string_example(schema["format"].as_str().unwrap_or_default()).into(),
            "integer" | "number" => 0.into(),
            "boolean" => true.into(),
            "array" => json!([self.build(&schema["items"], depth_left)]),
            _ => self.build_fields(schema, depth_left).into(),
        }
    }

    /// Fields that only the server sets are left out.
    fn build_fields(&mut self, schema: &Value, depth_left: usize) -> Map<String, Value> {
        let mut built = Map::new();
        for (name, field) in schema["properties"].as_object().into_iter().flatten() {
            if resolve(self.document, field)["readOnly"] != true {
                built.insert(name.clone(), self.build(field, depth_left));
            }
        }
        built
    }
}

fn string_example(format: &str) -> &'static str {
    match format {
        "date" => "2026-01-31",
        "date-time" => "2026-01-31T12:00:00Z",
        "email" => "ada@example.com",
        "uri" | "url" => "https://example.com",
        "uuid" => "00000000-0000-4000-8000-000000000000",
        _ => "text",
    }
}
