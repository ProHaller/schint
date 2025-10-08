use schint::{RustCodeGenerator, SchemaInferrer, TreeVisualizer};
use serde_json::Value;
use std::fs;
use std::path::Path;

enum FileFormat {
    Json,
    Yaml,
    Toml,
    Ron,
    Lua,
}

impl FileFormat {
    fn from_extension(path: &Path) -> Result<Self, String> {
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .ok_or("No file extension")?;

        match ext.to_lowercase().as_str() {
            "json" => Ok(FileFormat::Json),
            "yaml" | "yml" => Ok(FileFormat::Yaml),
            "toml" => Ok(FileFormat::Toml),
            "ron" => Ok(FileFormat::Ron),
            "lua" => Ok(FileFormat::Lua),
            _ => Err(format!("Unsupported file format: {}", ext)),
        }
    }
}

/// Parse different formats into a unified serde_json::Value
fn parse_file(path: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let content = fs::read_to_string(path)?;
    let format = FileFormat::from_extension(path)?;

    match format {
        FileFormat::Json => {
            let value: Value = serde_json::from_str(&content)?;
            Ok(value)
        }
        FileFormat::Yaml => {
            let value: serde_yaml::Value = serde_yaml::from_str(&content)?;
            // Convert yaml to json
            let json_str = serde_json::to_string(&value)?;
            let json_value: Value = serde_json::from_str(&json_str)?;
            Ok(json_value)
        }
        FileFormat::Toml => {
            let value: toml::Value = toml::from_str(&content)?;
            // Convert toml to json
            let json_str = serde_json::to_string(&value)?;
            let json_value: Value = serde_json::from_str(&json_str)?;
            Ok(json_value)
        }
        FileFormat::Ron => {
            let value: ron::Value = ron::from_str(&content)?;
            // Convert ron to json (via serialization)
            let json_str = serde_json::to_string(&value)?;
            let json_value: Value = serde_json::from_str(&json_str)?;
            Ok(json_value)
        }
        FileFormat::Lua => {
            // Parse Lua table
            let lua = mlua::Lua::new();

            // Helper function to convert Lua value to JSON, converting numeric keys to strings
            fn lua_to_json(
                lua: &mlua::Lua,
                value: mlua::Value,
            ) -> Result<Value, Box<dyn std::error::Error>> {
                match value {
                    mlua::Value::Nil => Ok(Value::Null),
                    mlua::Value::Boolean(b) => Ok(Value::Bool(b)),
                    mlua::Value::Integer(i) => Ok(serde_json::json!(i)),
                    mlua::Value::Number(n) => Ok(serde_json::json!(n)),
                    mlua::Value::String(s) => Ok(Value::String(s.to_str()?.to_string())),
                    mlua::Value::Table(table) => {
                        // Check if it's an array (sequential numeric keys starting from 1)
                        let len = table.len()?;
                        let is_array =
                            len > 0 && (1..=len).all(|i| table.contains_key(i).unwrap_or(false));

                        if is_array {
                            // It's an array
                            let mut arr = Vec::new();
                            for i in 1..=len {
                                let val = table.get(i)?;
                                arr.push(lua_to_json(lua, val)?);
                            }
                            Ok(Value::Array(arr))
                        } else {
                            // It's an object - convert all keys (including numeric) to strings
                            let mut map = serde_json::Map::new();
                            for pair in table.pairs::<mlua::Value, mlua::Value>() {
                                let (key, value) = pair?;
                                let key_str = match key {
                                    mlua::Value::String(s) => s.to_str()?.to_string(),
                                    mlua::Value::Integer(i) => i.to_string(),
                                    mlua::Value::Number(n) => n.to_string(),
                                    _ => continue, // Skip non-string/numeric keys
                                };
                                map.insert(key_str, lua_to_json(lua, value)?);
                            }
                            Ok(Value::Object(map))
                        }
                    }
                    _ => Ok(Value::Null), // Ignore functions, userdata, etc.
                }
            }

            // Try to load the file as a Lua script that returns a table
            let table_result: Result<mlua::Table, _> = lua.load(&content).eval();

            if let Ok(table) = table_result {
                let json_value = lua_to_json(&lua, mlua::Value::Table(table))?;
                Ok(json_value)
            } else {
                // Try loading as a statement that assigns to a variable
                lua.load(&content).exec()?;

                // Try common variable names
                for var_name in &["data", "config", "table", "root"] {
                    if let Ok(table) = lua.globals().get::<mlua::Table>(*var_name) {
                        let json_value = lua_to_json(&lua, mlua::Value::Table(table))?;
                        return Ok(json_value);
                    }
                }

                Err("Could not find Lua table in file. Try wrapping in 'return { ... }' or assigning to a variable.".into())
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 {
        eprintln!(
            "Usage: {} <input_file> [struct_name] [sample_size]",
            args[0]
        );
        eprintln!("\nSupported formats: .json, .yaml, .yml, .toml, .ron, .lua");
        eprintln!("\nExample: {} data.json MyData 10", args[0]);
        std::process::exit(1);
    }

    let input_path = Path::new(&args[1]);
    let struct_name = args.get(2).map(|s| s.as_str()).unwrap_or("Root");
    let sample_size: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);

    println!("📊 Analyzing: {}", input_path.display());
    println!("📦 Struct name: {}", struct_name);
    println!("🔬 Sample size: {}\n", sample_size);

    // Parse the file
    let data = parse_file(input_path)?;

    // Infer schema
    let inferrer = SchemaInferrer::new(sample_size);
    let schema = inferrer.infer(&data);

    // Generate Rust code
    let mut rust_gen = RustCodeGenerator::new();
    let rust_code = rust_gen.generate(&schema, struct_name);

    // Generate tree visualization
    let tree = TreeVisualizer::generate(&schema, struct_name);

    // Write outputs
    let base_name = input_path.file_stem().unwrap().to_str().unwrap();
    let parent_dir = input_path.parent().unwrap();
    let format = input_path.extension().unwrap();

    let rust_output = parent_dir.join(format!("{}_{}_schema.rs", base_name, format.display()));
    fs::write(&rust_output, &rust_code)?;
    println!("✅ Generated Rust schema: {}", rust_output.display());
    let tree_output = parent_dir.join(format!("{}_{}_tree.txt", base_name, format.display()));
    fs::write(&tree_output, &tree)?;
    println!("✅ Generated tree visualization: {}", tree_output.display());

    // Print tree to console
    println!("\n📋 Schema Tree:\n");
    println!("{}", tree);

    // Print sample of Rust code
    println!("📝 Rust Code Preview:\n");
    let lines: Vec<&str> = rust_code.lines().collect();
    for line in lines.iter().take(20) {
        println!("{}", line);
    }
    if lines.len() > 20 {
        println!(
            "... ({} more lines in {})",
            lines.len() - 20,
            rust_output.display()
        );
    }

    Ok(())
}
