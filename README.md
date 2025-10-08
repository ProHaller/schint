# Schint (Schema Inference Tool)

A simple and adaptable schema inference tool.
This little tool does one thing only: analyze structured data files and generates **Data structures definitions** from it (Currently Rust and Tree overview only) 2. **Simple Text Tree summary** (`.txt` file, similar to `cargo tree`)

## Supported Formats

- JSON (`.json`)
- YAML (`.yaml`, `.yml`)
- TOML (`.toml`)
- RON (`.ron`)
- Lua tables (`.lua` that starts with `return {...}`)

## Usage

```bash
schint -- <input_file> [struct_name] [sample_size]
```

```bash
# Examples:
schint -- example.json                    # Uses default name "Root", samples 5 elements by default
schint -- example.json MyData             # Custom struct name
schint -- example.json MyData 10          # Sample 10 array elements
schint -- example.lua GameData 20         # Lua table with custom name
```

## Output Files

For input `example.json`, generates:

- `example_json_schema.rs` - Rust schema
- `example_json_tree.txt` - Tree visualization

## How It Works

### 1. **Universal Parsing**

Right now, all formats are first converted to `serde_json::Value` as a common representation, however, I plan on eliminating JSON as a middle man:

- JSON → direct parsing
- YAML/TOML/RON → parse to native type, serialize to JSON
- Lua → execute script, extract table, serialize to JSON

### 2. **Schema Inference Algorithm Overview**

```rust
for each value in data:
    match value:
        Primitive (null, bool, number, string) → record type

        Array:
            - Sample first N elements (configurable)
            - Infer schema for each sample
            - Merge schemas (creates unions if types are heterogenous)
            - Track array length

        Object:
            - Collect all field names
            - Infer schema for each field value recursively
            - Track field occurrence count (for optional detection)
            - Merge fields from multiple samples
```

### 3. **Type Merging**

When sampling arrays or merging objects:

- **Same types** → single type
- **Different types** → Union type (fallback to `serde_json::Value`)
- **Objects** → merge field sets, mark fields as optional if they don't appear in all samples

### 4. **Rust Code Generation**

```
Schema → Rust Type Mapping:
├── Null        → ()
├── Bool        → bool
├── Integer     → i64
├── Float       → f64
├── String      → String
├── Array<T>    → Vec<T>
├── Object      → struct with fields
└── Union       → serde_json::Value
```

Features:

- Generates `#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]`
- Handles field renaming with `#[serde(rename = "...")]`
- Converts field names to `snake_case`
- Wraps optional fields in `Option<T>`
- Creates nested structs for complex types
- Creates enum and HashMap when needed

### 5. **Simple Text Tree Visualization**

Generates `cargo tree`-style output:

```
Root
└── Object {
    ├── users: Vec<_> (length: 2)
    │   └── Object {
    │       ├── id: i64
    │       ├── name: String
    │       ├── email: String
    │       ├── tags: Vec<_> (length: 2)
    │       │   └── String
    │       └── metadata:
    │           └── Object {
    │               ├── created: i64
    │               ├── lastLogin?: i64
    │               └── settings:
    │                   └── Object {
    │                       ├── theme: String
    │                       └── notifications: bool
    │                   }
    │           }
    │   }
    ├── config:
    │   └── Object {
    │       ├── version: String
    │       ├── enabled: bool
    │       └── maxUsers: i64
    │   }
    └── nodes: Vec<_> (length: 2)
        └── Object {
            ├── id: String
            ├── type: String
            └── children: Vec<_> (length: 2)
                └── String
        }
}
```

Legend:

- `?` after field name = optional field
- `Vec<_> (length: N)` = array with N elements (defaults to Vec, not slices)
- Indentation shows nesting depth

### Optional Field Detection

Fields that don't appear in all samples are marked as optional:

```rust
pub struct User {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,  // Not in all samples
}
```

### Nested Struct Generation

Complex nested objects become separate structs:

```rust
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Settings {
    pub theme: String,
    pub notifications: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Metadata {
    pub created: i64,
    pub settings: Settings,
}
```

### Array Sampling

For large arrays:

- Only samples first N elements (default 5, configurable)
- Merges schemas to find common structure
- Detects inconsistencies and tries to consolidate it as enums

### Performance

- Lua parsing is fast even for large files
- Schema inference is O(n) where n = sampled elements
- Memory usage scales with unique paths in data structure, not total size

## Example Output

### Input (example.json)

```json
{
  "users": [{ "id": 1, "name": "Alice" }],
  "config": { "enabled": true }
}
```

### Output (example_schema.rs)

```rust
#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Config {
    pub enabled: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct UsersItem {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Root {
    pub users: Vec<UsersItem>,
    pub config: Config,
}
```

### Output (example_tree.txt)

```
Root
└── Object {
    ├── users: Vec<_> (length: 1)
    │   └── Object {
    │       ├── id: i64
    │       └── name: String
    │   }
    └── config:
        └── Object {
            └── enabled: bool
        }
}
```

## Why?

### Universal Algorithm

I would like to have a simple tool that describes any foreign data file schema without converting to JSON of manually parsing it.

1. All are converted to a common representation (I am looking to use a semantic representation instead of `serde_json::Value`, help welcome.)
2. The traversal algorithm should be format-agnostic
3. Only the parser changes per format making it extensible and flexible

## Limitations

1. **Circular references** → Not yet detected
   - Object ID references are not yet supported

2. **Lua metatables** → Ignored during conversion
   - Only data is analyzed, not methods

3. **Type precision** → Numbers default to i64/f64
   - Could be enhanced with range analysis for u8, u16, etc.

## Future Enhancements

- [ ] Proper enums for heterogeneous types
- [ ] Support for objects references
- [ ] Eliminate JSON intermediary in favor of semantic tree (Tree-sitter)
- [ ] Interactive TUI for exploring schemas and Optional manual disambiguation
- [ ] Incremental validation against samples (check if schema fits all data)
