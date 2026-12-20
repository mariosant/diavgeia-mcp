//! JSON Schema helpers.
//!
//! `schemars` annotates Rust unsigned integers with formats such as `uint32`
//! or `uint64` (not standard JSON Schema formats), and represents `Option<T>`
//! as `"type": [T, "null"]` (legal, but rejected by single-type dialects such
//! as Gemini function declarations). The helpers below emit portable schemas:
//! plain numeric types without `format`, and `anyOf` branches for nullable
//! output fields. Optional tool *inputs* use plain types because callers omit
//! optional properties instead of sending `null`.

use rmcp::schemars::{self, SchemaGenerator};

/// Non-negative integer without a `format` annotation.
pub fn uint(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "integer",
        "minimum": 0
    })
}

/// Nullable non-negative integer as an `anyOf` of single-type branches.
pub fn opt_uint(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "anyOf": [
            { "type": "integer", "minimum": 0 },
            { "type": "null" }
        ]
    })
}

/// Number without a `format` annotation.
pub fn number(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "number"
    })
}

/// Nullable string as an `anyOf` of single-type branches.
pub fn opt_string(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "anyOf": [
            { "type": "string" },
            { "type": "null" }
        ]
    })
}

/// Nullable boolean as an `anyOf` of single-type branches.
pub fn opt_bool(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "anyOf": [
            { "type": "boolean" },
            { "type": "null" }
        ]
    })
}

/// A free-form JSON object (any properties).
pub fn free_object(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "type": "object",
        "additionalProperties": true
    })
}

/// A single string or an array of strings.
pub fn string_or_array(_generator: &mut SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({
        "oneOf": [
            { "type": "string" },
            { "type": "array", "items": { "type": "string" } }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(schema: schemars::Schema, generator: &mut SchemaGenerator) -> serde_json::Value {
        let _ = generator;
        serde_json::to_value(schema).expect("schema json")
    }

    #[test]
    fn schemas_omit_nonstandard_formats_and_type_arrays() {
        let mut generator = SchemaGenerator::default();
        for schema in [
            uint(&mut generator),
            opt_uint(&mut generator),
            number(&mut generator),
            opt_string(&mut generator),
            opt_bool(&mut generator),
        ] {
            let value = json(schema, &mut generator);
            assert!(value.get("format").is_none());
            assert!(!value["type"].is_array());
        }

        let nullable = json(opt_string(&mut generator), &mut generator);
        assert_eq!(nullable["anyOf"][0]["type"], "string");
        assert_eq!(nullable["anyOf"][1]["type"], "null");

        let union = json(string_or_array(&mut generator), &mut generator);
        assert!(union["oneOf"].is_array());
    }
}
