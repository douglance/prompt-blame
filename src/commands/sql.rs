use anyhow::{bail, Result};
use rusqlite::types::ValueRef;
use serde_json::{json, Value};

use crate::db::Db;

#[derive(clap::Args, Debug)]
#[command(
    about = "Run raw SQL against the prompt database",
    long_about = "Executes raw SQL against the prompt-blame SQLite database. SELECT/PRAGMA/WITH queries return rows; other statements run as a batch.",
    after_help = "Examples:\n  prompt-blame sql \"SELECT * FROM prompts\"\n  prompt-blame sql --format json \"SELECT file_path, COUNT(*) as lines FROM line_mappings GROUP BY file_path\"\n  prompt-blame sql \"DELETE FROM line_mappings WHERE file_path LIKE 'test/%'\""
)]
pub struct SqlArgs {
    #[arg(value_name = "SQL", help = "SQL statement to execute")]
    pub query: String,
    #[arg(
        long,
        default_value = "text",
        value_parser = ["text", "json"],
        help = "Output format for query results"
    )]
    pub format: String,
}

pub fn run(args: &SqlArgs) -> Result<()> {
    let db = Db::open()?;
    let query = args.query.trim();
    if query.is_empty() {
        bail!("SQL query is empty");
    }

    if is_query_sql(query) {
        let mut stmt = db.conn().prepare(query)?;
        let column_names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
        let mut rows = stmt.query([])?;

        if args.format == "json" {
            let mut results = Vec::new();
            while let Some(row) = rows.next()? {
                let mut obj = serde_json::Map::new();
                for (idx, name) in column_names.iter().enumerate() {
                    let value = row.get_ref(idx)?;
                    obj.insert(name.clone(), value_ref_to_json(value));
                }
                results.push(Value::Object(obj));
            }
            println!("{}", serde_json::to_string_pretty(&results)?);
        } else {
            if !column_names.is_empty() {
                println!("{}", column_names.join("\t"));
            }
            while let Some(row) = rows.next()? {
                let mut values = Vec::new();
                for idx in 0..column_names.len() {
                    let value = row.get_ref(idx)?;
                    values.push(value_ref_to_string(value));
                }
                println!("{}", values.join("\t"));
            }
        }
    } else {
        db.conn().execute_batch(query)?;
        println!("OK");
    }

    Ok(())
}

fn is_query_sql(query: &str) -> bool {
    let lowered = query.trim_start().to_ascii_lowercase();
    lowered.starts_with("select")
        || lowered.starts_with("with")
        || lowered.starts_with("pragma")
        || lowered.starts_with("explain")
}

fn value_ref_to_string(value: ValueRef<'_>) -> String {
    match value {
        ValueRef::Null => "NULL".to_string(),
        ValueRef::Integer(i) => i.to_string(),
        ValueRef::Real(f) => f.to_string(),
        ValueRef::Text(t) => String::from_utf8_lossy(t).to_string(),
        ValueRef::Blob(b) => format!("0x{}", bytes_to_hex(b)),
    }
}

fn value_ref_to_json(value: ValueRef<'_>) -> Value {
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => json!(i),
        ValueRef::Real(f) => json!(f),
        ValueRef::Text(t) => Value::String(String::from_utf8_lossy(t).to_string()),
        ValueRef::Blob(b) => Value::String(format!("0x{}", bytes_to_hex(b))),
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}
