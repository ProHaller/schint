use heck::ToPascalCase;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::HashMap;

/// Represents the inferred schema of a data structure
#[derive(Debug, Clone)]
pub enum Schema {
    Null,
    Bool,
    Integer,
    Float,
    String,
    Array {
        element_type: Box<Schema>,
        length: usize,
    },
    Object {
        fields: IndexMap<String, FieldSchema>,
    },
    Map {
        key_type: MapKeyType,
        value_type: Box<Schema>,
        sample_size: usize,
    },
    Union(Vec<Schema>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MapKeyType {
    Integer,
    String,
    Mixed,
}

#[derive(Debug, Clone)]
pub struct FieldSchema {
    pub schema: Schema,
    pub occurrences: usize,
    pub total_samples: usize,
}

impl FieldSchema {
    fn is_optional(&self) -> bool {
        self.occurrences < self.total_samples
    }
}

pub struct SchemaInferrer {
    sample_size: usize,
}

impl SchemaInferrer {
    pub fn new(sample_size: usize) -> Self {
        Self { sample_size }
    }

    pub fn infer(&self, value: &Value) -> Schema {
        self.infer_recursive(value, &mut HashMap::new())
    }

    fn infer_recursive(&self, value: &Value, path_tracker: &mut HashMap<String, usize>) -> Schema {
        match value {
            Value::Null => Schema::Null,
            Value::Bool(_) => Schema::Bool,
            Value::Number(n) => {
                if n.is_i64() || n.is_u64() {
                    Schema::Integer
                } else {
                    Schema::Float
                }
            }
            Value::String(_) => Schema::String,
            Value::Array(arr) => {
                if arr.is_empty() {
                    return Schema::Array {
                        element_type: Box::new(Schema::Null),
                        length: 0,
                    };
                }

                let sample_count = self.sample_size.min(arr.len());
                let mut schemas: Vec<Schema> = Vec::new();

                for i in 0..sample_count {
                    schemas.push(self.infer_recursive(&arr[i], path_tracker));
                }

                let merged = self.merge_schemas(schemas);

                Schema::Array {
                    element_type: Box::new(merged),
                    length: arr.len(),
                }
            }
            Value::Object(map) => {
                // Check if this looks like a map/dictionary rather than a struct
                if self.is_map_pattern(map) {
                    return self.infer_map_schema(map, path_tracker);
                }

                // Regular object/struct
                let mut fields = IndexMap::new();

                for (key, val) in map {
                    let field_schema = self.infer_recursive(val, path_tracker);
                    fields.insert(
                        key.clone(),
                        FieldSchema {
                            schema: field_schema,
                            occurrences: 1,
                            total_samples: 1,
                        },
                    );
                }

                Schema::Object { fields }
            }
        }
    }

    /// Detect if an object should be treated as a HashMap rather than a struct
    fn is_map_pattern(&self, map: &serde_json::Map<String, Value>) -> bool {
        if map.is_empty() {
            return false;
        }

        // Heuristic 1: All keys are numeric strings
        let all_numeric = map.keys().all(|k| k.parse::<u64>().is_ok());
        if all_numeric {
            return true;
        }

        // Heuristic 2: Large number of similar entries (>20 keys with same structure)
        if map.len() > 20 {
            // Sample values to check similarity
            let sample_values: Vec<_> = map.values().take(10).collect();
            if self.values_have_same_structure(&sample_values) {
                return true;
            }
        }

        // Heuristic 3: Keys look like IDs (mix of numeric and short strings)
        let looks_like_ids = map.keys().all(|k| {
            k.parse::<u64>().is_ok() || // Numeric
            k.len() < 10 // Short string (likely ID)
        });

        if looks_like_ids && map.len() > 10 {
            return true;
        }

        false
    }

    fn values_have_same_structure(&self, values: &[&Value]) -> bool {
        if values.is_empty() {
            return false;
        }

        // All values should be objects with similar fields
        let first_keys: Option<Vec<String>> = match values[0] {
            Value::Object(obj) => Some(obj.keys().cloned().collect()),
            _ => None,
        };

        if let Some(ref expected_keys) = first_keys {
            values.iter().all(|v| {
                if let Value::Object(obj) = v {
                    let keys: Vec<_> = obj.keys().cloned().collect();
                    // At least 70% of keys match
                    let common = keys.iter().filter(|k| expected_keys.contains(k)).count();
                    common as f64 / expected_keys.len() as f64 > 0.7
                } else {
                    false
                }
            })
        } else {
            false
        }
    }

    fn infer_map_schema(
        &self,
        map: &serde_json::Map<String, Value>,
        path_tracker: &mut HashMap<String, usize>,
    ) -> Schema {
        // Determine key type
        let all_numeric = map.keys().all(|k| k.parse::<u64>().is_ok());
        let all_string = map.keys().all(|k| k.parse::<u64>().is_err());

        let key_type = if all_numeric {
            MapKeyType::Integer
        } else if all_string {
            MapKeyType::String
        } else {
            MapKeyType::Mixed
        };

        // Sample values to infer value type
        let sample_count = self.sample_size.min(map.len());
        let value_schemas: Vec<Schema> = map
            .values()
            .take(sample_count)
            .map(|v| self.infer_recursive(v, path_tracker))
            .collect();

        let value_type = self.merge_schemas(value_schemas);

        Schema::Map {
            key_type,
            value_type: Box::new(value_type),
            sample_size: map.len(),
        }
    }

    fn merge_schemas(&self, schemas: Vec<Schema>) -> Schema {
        if schemas.is_empty() {
            return Schema::Null;
        }

        if schemas.len() == 1 {
            return schemas[0].clone();
        }

        let first = &schemas[0];
        let all_same = schemas.iter().all(|s| self.same_type(first, s));

        if all_same {
            match first {
                Schema::Object { .. } => {
                    let mut merged_fields: IndexMap<String, Vec<FieldSchema>> = IndexMap::new();

                    for schema in &schemas {
                        if let Schema::Object { fields } = schema {
                            for (key, field) in fields {
                                merged_fields
                                    .entry(key.clone())
                                    .or_insert_with(Vec::new)
                                    .push(field.clone());
                            }
                        }
                    }

                    let total_samples = schemas.len();
                    let mut final_fields = IndexMap::new();

                    for (key, field_schemas) in merged_fields {
                        let occurrences = field_schemas.len();
                        let merged_schema = self
                            .merge_schemas(field_schemas.into_iter().map(|f| f.schema).collect());

                        final_fields.insert(
                            key,
                            FieldSchema {
                                schema: merged_schema,
                                occurrences,
                                total_samples,
                            },
                        );
                    }

                    Schema::Object {
                        fields: final_fields,
                    }
                }
                Schema::Array { .. } => {
                    let mut element_schemas = Vec::new();
                    let mut max_length = 0;

                    for schema in &schemas {
                        if let Schema::Array {
                            element_type,
                            length,
                        } = schema
                        {
                            element_schemas.push((**element_type).clone());
                            max_length = max_length.max(*length);
                        }
                    }

                    Schema::Array {
                        element_type: Box::new(self.merge_schemas(element_schemas)),
                        length: max_length,
                    }
                }
                _ => first.clone(),
            }
        } else {
            Schema::Union(schemas)
        }
    }

    fn same_type(&self, a: &Schema, b: &Schema) -> bool {
        match (a, b) {
            (Schema::Null, Schema::Null) => true,
            (Schema::Bool, Schema::Bool) => true,
            (Schema::Integer, Schema::Integer) => true,
            (Schema::Float, Schema::Float) => true,
            (Schema::String, Schema::String) => true,
            (Schema::Array { .. }, Schema::Array { .. }) => true,
            (Schema::Object { .. }, Schema::Object { .. }) => true,
            (Schema::Map { .. }, Schema::Map { .. }) => true,
            _ => false,
        }
    }
}

/// Generate Rust struct code from schema
pub struct RustCodeGenerator {
    indent: String,
    generated_map_key: bool,
}

impl RustCodeGenerator {
    pub fn new() -> Self {
        Self {
            indent: "    ".to_string(),
            generated_map_key: false,
        }
    }

    pub fn generate(&mut self, schema: &Schema, struct_name: &str) -> String {
        let mut output = String::new();
        let mut struct_definitions = Vec::new();

        // Generate main struct
        let main_struct = self.generate_struct(schema, struct_name, &mut struct_definitions);

        // Add MapKey enum if needed (only once)
        if self.generated_map_key {
            output.push_str(&self.generate_map_key_enum());
            output.push_str("\n\n");
        }

        // Add all nested struct definitions
        for def in struct_definitions {
            output.push_str(&def);
            output.push_str("\n\n");
        }

        // Add main struct
        output.push_str(&main_struct);

        output
    }

    fn generate_map_key_enum(&self) -> String {
        r#"#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapKey {
    String(String),
    Integer(u64),
}

impl<'de> serde::Deserialize<'de> for MapKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        if let Ok(num) = s.parse::<u64>() {
            Ok(MapKey::Integer(num))
        } else {
            Ok(MapKey::String(s))
        }
    }
}

impl serde::Serialize for MapKey {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        match self {
            MapKey::String(s) => s.serialize(serializer),
            MapKey::Integer(n) => n.to_string().serialize(serializer),
        }
    }
}"#
        .to_string()
    }

    fn schema_to_rust_type(
        &mut self,
        schema: &Schema,
        type_name: &str,
        nested_structs: &mut Vec<String>,
    ) -> String {
        match schema {
            Schema::Null => "()".to_string(),
            Schema::Bool => "bool".to_string(),
            Schema::Integer => "i64".to_string(),
            Schema::Float => "f64".to_string(),
            Schema::String => "String".to_string(),
            Schema::Array { element_type, .. } => {
                let elem_type = self.schema_to_rust_type(
                    element_type,
                    &format!("{}Item", type_name),
                    nested_structs,
                );
                format!("Vec<{}>", elem_type)
            }
            Schema::Object { .. } => {
                let struct_def = self.generate_struct(schema, type_name, nested_structs);
                nested_structs.push(struct_def);
                type_name.to_string()
            }
            Schema::Map {
                key_type,
                value_type,
                ..
            } => {
                let key_rust_type = match key_type {
                    MapKeyType::Integer => "u64",
                    MapKeyType::String => "String",
                    MapKeyType::Mixed => {
                        self.generated_map_key = true;
                        "MapKey"
                    }
                };

                let value_rust_type = self.schema_to_rust_type(
                    value_type,
                    &format!("{}Value", type_name),
                    nested_structs,
                );

                format!(
                    "std::collections::HashMap<{}, {}>",
                    key_rust_type, value_rust_type
                )
            }
            Schema::Union(_) => "serde_json::Value".to_string(),
        }
    }

    fn generate_struct(
        &mut self,
        schema: &Schema,
        name: &str,
        nested_structs: &mut Vec<String>,
    ) -> String {
        match schema {
            Schema::Object { fields } => {
                let mut struct_def = String::new();
                struct_def
                    .push_str("#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]\n");
                struct_def.push_str(&format!("pub struct {} {{\n", name));

                for (field_name, field_schema) in fields {
                    let rust_field_name = self.to_snake_case(field_name);
                    let field_type = self.schema_to_rust_type(
                        &field_schema.schema,
                        &field_name.to_pascal_case(),
                        nested_structs,
                    );

                    let final_type = if field_schema.is_optional() {
                        format!("Option<{}>", field_type)
                    } else {
                        field_type
                    };

                    if rust_field_name != *field_name {
                        struct_def.push_str(&format!(
                            "{}#[serde(rename = \"{}\")]\n",
                            self.indent, field_name
                        ));
                    }

                    struct_def.push_str(&format!(
                        "{}pub {}: {},\n",
                        self.indent, rust_field_name, final_type
                    ));
                }

                struct_def.push_str("}");
                struct_def
            }
            _ => String::new(),
        }
    }

    fn to_snake_case(&self, s: &str) -> String {
        let mut result = String::new();
        let mut prev_is_upper = false;

        for (i, c) in s.chars().enumerate() {
            if c.is_uppercase() {
                if i > 0 && !prev_is_upper {
                    result.push('_');
                }
                result.push(c.to_lowercase().next().unwrap());
                prev_is_upper = true;
            } else {
                result.push(c);
                prev_is_upper = false;
            }
        }

        self.escape_keyword(&result)
    }

    fn escape_keyword(&self, s: &str) -> String {
        const KEYWORDS: &[&str] = &[
            "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn",
            "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
            "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
            "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become",
            "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual",
            "yield", "try", "union",
        ];

        if KEYWORDS.contains(&s) {
            format!("{}_", s)
        } else {
            s.to_string()
        }
    }
}
/// Generate tree visualization
pub struct TreeVisualizer;

impl TreeVisualizer {
    pub fn generate(schema: &Schema, name: &str) -> String {
        let mut output = String::new();
        output.push_str(&format!("{}\n", name));
        Self::generate_recursive(schema, &mut output, "", true);
        output
    }

    fn generate_recursive(schema: &Schema, output: &mut String, prefix: &str, is_last: bool) {
        let connector = if is_last { "└── " } else { "├── " };
        let extension = if is_last { "    " } else { "│   " };

        match schema {
            Schema::Null => output.push_str(&format!("{}{}null\n", prefix, connector)),
            Schema::Bool => output.push_str(&format!("{}{}bool\n", prefix, connector)),
            Schema::Integer => output.push_str(&format!("{}{}i64\n", prefix, connector)),
            Schema::Float => output.push_str(&format!("{}{}f64\n", prefix, connector)),
            Schema::String => output.push_str(&format!("{}{}String\n", prefix, connector)),
            Schema::Array {
                element_type,
                length,
            } => {
                output.push_str(&format!(
                    "{}{}Vec<_> (length: {})\n",
                    prefix, connector, length
                ));
                let new_prefix = format!("{}{}", prefix, extension);
                Self::generate_recursive(element_type, output, &new_prefix, true);
            }
            Schema::Map {
                key_type,
                value_type,
                sample_size,
            } => {
                let key_type_str = match key_type {
                    MapKeyType::Integer => "u64",
                    MapKeyType::String => "String",
                    MapKeyType::Mixed => "MapKey",
                };
                output.push_str(&format!(
                    "{}{}HashMap<{}, _> ({} entries)\n",
                    prefix, connector, key_type_str, sample_size
                ));
                let new_prefix = format!("{}{}", prefix, extension);
                Self::generate_recursive(value_type, output, &new_prefix, true);
            }
            Schema::Object { fields } => {
                output.push_str(&format!("{}{}Object {{\n", prefix, connector));
                let new_prefix = format!("{}{}", prefix, extension);
                let field_count = fields.len();

                for (i, (field_name, field_schema)) in fields.iter().enumerate() {
                    let is_last_field = i == field_count - 1;
                    let field_connector = if is_last_field {
                        "└── "
                    } else {
                        "├── "
                    };
                    let field_extension = if is_last_field { "    " } else { "│   " };

                    let optional_marker = if field_schema.is_optional() { "?" } else { "" };
                    output.push_str(&format!(
                        "{}{}{}{}: ",
                        new_prefix, field_connector, field_name, optional_marker
                    ));

                    // Inline simple types, recurse for complex ones
                    match &field_schema.schema {
                        Schema::Null => output.push_str("null\n"),
                        Schema::Bool => output.push_str("bool\n"),
                        Schema::Integer => output.push_str("i64\n"),
                        Schema::Float => output.push_str("f64\n"),
                        Schema::String => output.push_str("String\n"),
                        Schema::Array {
                            element_type,
                            length,
                        } => {
                            output.push_str(&format!("Vec<_> (length: {})\n", length));
                            let inner_prefix = format!("{}{}", new_prefix, field_extension);
                            Self::generate_recursive(element_type, output, &inner_prefix, true);
                        }
                        Schema::Map {
                            key_type,
                            value_type,
                            sample_size,
                        } => {
                            let key_type_str = match key_type {
                                MapKeyType::Integer => "u64",
                                MapKeyType::String => "String",
                                MapKeyType::Mixed => "MapKey",
                            };
                            output.push_str(&format!(
                                "HashMap<{}, _> ({} entries)\n",
                                key_type_str, sample_size
                            ));
                            let inner_prefix = format!("{}{}", new_prefix, field_extension);
                            Self::generate_recursive(value_type, output, &inner_prefix, true);
                        }
                        Schema::Object { .. } => {
                            output.push_str("\n");
                            let inner_prefix = format!("{}{}", new_prefix, field_extension);
                            Self::generate_recursive(
                                &field_schema.schema,
                                output,
                                &inner_prefix,
                                true,
                            );
                        }
                        Schema::Union(types) => {
                            output.push_str(&format!("Union of {} types\n", types.len()));
                        }
                    }
                }

                output.push_str(&format!(
                    "{}{}}}\n",
                    new_prefix,
                    if field_count > 0 { "" } else { "└── " }
                ));
            }
            Schema::Union(types) => {
                output.push_str(&format!("{}{}Union {{\n", prefix, connector));
                let new_prefix = format!("{}{}", prefix, extension);
                for (i, schema) in types.iter().enumerate() {
                    let is_last = i == types.len() - 1;
                    Self::generate_recursive(schema, output, &new_prefix, is_last);
                }
                output.push_str(&format!("{}{}}}\n", new_prefix, ""));
            }
        }
    }
}
