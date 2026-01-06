use anyhow::Result;
use chrono::{Local, TimeZone};
use rusqlite::params;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

use crate::config::Config;
use crate::db::Db;
use crate::utils::parse;

#[derive(clap::Args, Debug)]
#[command(
    about = "Look up the prompt(s) responsible for a line",
    long_about = "Queries stored prompt mappings for one or more lines in a file.",
    after_help = "Examples:\n  prompt-blame query src/auth.rs:42\n  prompt-blame query src/auth.rs:40-50\n  prompt-blame query --verbose src/auth.rs:42\n  prompt-blame query --format json src/auth.rs:40-50"
)]
pub struct QueryArgs {
    #[arg(
        value_name = "FILE:LINE",
        help = "File path plus line or range (e.g. src/lib.rs:10 or src/lib.rs:10-12)"
    )]
    pub target: String,
    #[arg(
        long,
        default_value = "text",
        value_parser = ["text", "json"],
        help = "Output format"
    )]
    pub format: String,
    #[arg(
        long,
        help = "Show the full prompt content (no truncation)"
    )]
    pub verbose: bool,
}

pub fn run(args: &QueryArgs) -> Result<()> {
    let db = Db::open()?;
    let config = Config::load(db.root())?;
    let (file_raw, lines) = split_target(&args.target)?;
    let file_path = normalize_query_path(db.root(), &file_raw);
    let preview_len = if args.verbose {
        None
    } else if lines.len() == 1 {
        Some(config.query_single_line_preview_length)
    } else {
        Some(config.query_multi_line_preview_length)
    };

    let mut results = Vec::new();
    for line_number in lines {
        let mut prompt = fetch_prompt_for_line(db.conn(), &file_path, line_number)?;
        if let Some(info) = prompt.as_mut() {
            apply_preview(info, preview_len);
        }
        results.push(QueryResult {
            file_path: file_path.clone(),
            line_number,
            prompt,
        });
    }

    match args.format.as_str() {
        "json" => {
            println!("{}", serde_json::to_string_pretty(&results)?);
        }
        _ => {
            for result in results {
                print_text_result(&result);
            }
        }
    }

    Ok(())
}

#[derive(Serialize)]
struct QueryResult {
    file_path: String,
    line_number: i64,
    prompt: Option<PromptInfo>,
}

#[derive(Serialize)]
struct PromptInfo {
    id: String,
    summary: String,
    content: String,
    timestamp: i64,
    session_id: Option<String>,
    commit_hash: Option<String>,
}

fn fetch_prompt_for_line(
    conn: &rusqlite::Connection,
    file_path: &str,
    line_number: i64,
) -> Result<Option<PromptInfo>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.content, p.summary, p.timestamp, p.session_id, p.commit_hash
         FROM line_mappings lm
         JOIN prompts p ON lm.prompt_id = p.id
         WHERE lm.file_path = ?1 AND lm.line_number = ?2",
    )?;
    let mut rows = stmt.query(params![file_path, line_number])?;
    if let Some(row) = rows.next()? {
        Ok(Some(PromptInfo {
            id: row.get(0)?,
            content: row.get(1)?,
            summary: row.get(2)?,
            timestamp: row.get(3)?,
            session_id: row.get(4)?,
            commit_hash: row.get(5)?,
        }))
    } else {
        Ok(None)
    }
}

fn split_target(target: &str) -> Result<(String, Vec<i64>)> {
    let mut parts = target.rsplitn(2, ':');
    let line_spec = parts.next().unwrap_or("");
    let file = parts.next().ok_or_else(|| anyhow::anyhow!("target must be file:line"))?;
    let lines = parse::parse_line_spec(line_spec)?;
    Ok((file.to_string(), lines))
}

fn normalize_query_path(root: &Path, raw: &str) -> String {
    let path = Path::new(raw);
    let cleaned = clean_path(path);
    if cleaned.is_absolute() {
        if let Ok(rel) = cleaned.strip_prefix(root) {
            return rel.to_string_lossy().to_string();
        }
        return cleaned.to_string_lossy().to_string();
    }
    cleaned.to_string_lossy().to_string()
}

fn clean_path(path: &Path) -> PathBuf {
    let mut cleaned = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            other => cleaned.push(other.as_os_str()),
        }
    }
    cleaned
}

fn print_text_result(result: &QueryResult) {
    match &result.prompt {
        Some(prompt) => {
            let timestamp = format_timestamp(prompt.timestamp);
            println!(
                "{}:{} -> ({}) [id {}]",
                result.file_path, result.line_number, timestamp, prompt.id
            );
            if let Some(session) = &prompt.session_id {
                println!("session: {}", session);
            }
            if let Some(commit) = &prompt.commit_hash {
                println!("commit: {}", commit);
            }
            println!("prompt: {}", prompt.content);
        }
        None => {
            println!(
                "{}:{} -> <no prompt>",
                result.file_path, result.line_number
            );
        }
    }
}

fn format_timestamp(timestamp: i64) -> String {
    if let Some(dt) = Local.timestamp_millis_opt(timestamp).single() {
        dt.format("%Y-%m-%d %H:%M").to_string()
    } else {
        timestamp.to_string()
    }
}

fn apply_preview(prompt: &mut PromptInfo, preview_len: Option<usize>) {
    if let Some(limit) = preview_len {
        prompt.content = truncate_chars(&prompt.content, limit);
    }
}

fn truncate_chars(value: &str, limit: usize) -> String {
    if limit == 0 {
        return String::new();
    }
    let mut out = String::new();
    for ch in value.chars().take(limit) {
        out.push(ch);
    }
    out
}
