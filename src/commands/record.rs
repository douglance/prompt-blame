use anyhow::{bail, Context, Result};
use chrono::Utc;
use serde_json::Value;
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

use crate::config::Config;
use crate::db::{queries, Db};
use crate::models::line_mapping::LineMapping;
use crate::models::prompt::Prompt;
use crate::utils::{git, hash, parse};

#[derive(clap::Args, Debug)]
#[command(
    about = "Record a prompt and the lines it affected",
    long_about = "Stores a prompt and associates it with specific line numbers in one or more files.",
    after_help = "Examples:\n  prompt-blame record --prompt \"Add auth\" --file src/auth.rs --lines 10-25\n  echo '{\"prompt\":\"Add auth\",\"files\":{\"src/auth.rs\":[10,11,12]}}' | prompt-blame record --stdin"
)]
pub struct RecordArgs {
    #[arg(
        long,
        value_name = "TEXT",
        help = "Prompt text to record",
        required_unless_present = "stdin",
        conflicts_with = "stdin"
    )]
    pub prompt: Option<String>,
    #[arg(
        long,
        value_name = "FILE",
        help = "File containing the affected lines",
        required_unless_present = "stdin",
        conflicts_with = "stdin"
    )]
    pub file: Option<PathBuf>,
    #[arg(
        long,
        value_name = "SPEC",
        help = "Line numbers or ranges (e.g. 1-3,8)",
        required_unless_present = "stdin",
        conflicts_with = "stdin"
    )]
    pub lines: Option<String>,
    #[arg(long, value_name = "ID", help = "Optional session id for the prompt")]
    pub session: Option<String>,
    #[arg(
        long,
        value_name = "HASH",
        help = "Optional git commit hash (defaults to HEAD)"
    )]
    pub commit: Option<String>,
    #[arg(
        long,
        help = "Read a JSON payload from stdin",
        long_help = "Read prompt + file/line mappings from stdin JSON.\nExample:\n  echo '{\"prompt\":\"Add auth\",\"session\":\"abc\",\"files\":{\"src/auth.rs\":[10,11,12]}}' | prompt-blame record --stdin",
        conflicts_with_all = ["prompt", "file", "lines"]
    )]
    pub stdin: bool,
}

pub fn run(args: &RecordArgs) -> Result<()> {
    let db = Db::open()?;
    let config = Config::load(db.root())?;
    let input = if args.stdin {
        read_stdin_input()?
    } else {
        build_input_from_args(args)?
    };

    record_prompt(&db, &config, input)?;
    Ok(())
}

struct RecordInput {
    prompt: String,
    session_id: Option<String>,
    commit_hash: Option<String>,
    files: Vec<FileLines>,
}

struct FileLines {
    path: PathBuf,
    lines: Vec<i64>,
}

fn build_input_from_args(args: &RecordArgs) -> Result<RecordInput> {
    let prompt = args
        .prompt
        .as_ref()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("--prompt is required"))?;
    let file = args
        .file
        .as_ref()
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("--file is required"))?;
    let lines_spec = args
        .lines
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("--lines is required"))?;
    let lines = parse::parse_line_spec(lines_spec)?;

    Ok(RecordInput {
        prompt,
        session_id: args.session.clone(),
        commit_hash: args.commit.clone(),
        files: vec![FileLines { path: file, lines }],
    })
}

fn read_stdin_input() -> Result<RecordInput> {
    let mut buffer = String::new();
    std::io::stdin().read_to_string(&mut buffer)?;
    let value: Value = serde_json::from_str(&buffer)
        .with_context(|| "failed to parse stdin JSON for record")?;

    let prompt = value
        .get("prompt")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("stdin JSON missing prompt"))?
        .to_string();

    let session_id = value
        .get("session")
        .and_then(|v| v.as_str())
        .map(|v| v.to_string());

    let commit_hash = value
        .get("commit")
        .and_then(|v| v.as_str())
        .map(|v| v.to_string());

    let files_value = value
        .get("files")
        .and_then(|v| v.as_object())
        .ok_or_else(|| anyhow::anyhow!("stdin JSON missing files"))?;

    let mut files = Vec::new();
    for (path, lines_value) in files_value {
        let lines = parse_lines_value(lines_value)?;
        files.push(FileLines {
            path: PathBuf::from(path),
            lines,
        });
    }

    if files.is_empty() {
        bail!("stdin JSON files entry is empty");
    }

    Ok(RecordInput {
        prompt,
        session_id,
        commit_hash,
        files,
    })
}

fn parse_lines_value(value: &Value) -> Result<Vec<i64>> {
    match value {
        Value::Array(items) => {
            let mut lines = Vec::new();
            for item in items {
                match item {
                    Value::Number(num) => {
                        let line = num
                            .as_i64()
                            .ok_or_else(|| anyhow::anyhow!("line numbers must be integers"))?;
                        if line <= 0 {
                            bail!("line numbers must be positive");
                        }
                        lines.push(line);
                    }
                    Value::String(spec) => {
                        lines.extend(parse::parse_line_spec(spec)?);
                    }
                    _ => bail!("unsupported line spec in stdin JSON"),
                }
            }
            Ok(lines)
        }
        Value::String(spec) => parse::parse_line_spec(spec),
        _ => bail!("stdin JSON file lines must be array or string"),
    }
}

fn record_prompt(db: &Db, config: &Config, input: RecordInput) -> Result<()> {
    let commit_hash = input.commit_hash.or_else(git::current_commit);
    let timestamp = Utc::now().timestamp_millis();
    let prompt_id = Uuid::new_v4().to_string();
    let summary = summarize_prompt(&input.prompt, config.prompt_summary_length);

    let prompt = Prompt {
        id: prompt_id.clone(),
        content: input.prompt,
        summary,
        timestamp,
        session_id: input.session_id,
        commit_hash,
    };

    queries::insert_prompt(db.conn(), &prompt)?;

    let mut total_lines = 0usize;
    for file in input.files {
        total_lines += record_file_lines(db, &prompt_id, timestamp, &file)?;
    }

    println!(
        "Recorded prompt {} for {} line(s)",
        prompt_id, total_lines
    );
    Ok(())
}

fn record_file_lines(
    db: &Db,
    prompt_id: &str,
    timestamp: i64,
    file: &FileLines,
) -> Result<usize> {
    let absolute_path = resolve_file_path(db.root(), &file.path);
    let absolute_path = absolute_path
        .with_context(|| format!("unable to resolve {}", file.path.display()))?;
    let contents = std::fs::read_to_string(&absolute_path)
        .with_context(|| format!("failed to read {}", absolute_path.display()))?;
    let lines: Vec<&str> = contents.lines().collect();

    let file_path = relative_path(db.root(), &absolute_path)?;
    let deduped_lines = dedupe_lines(&file.lines);

    for line_number in &deduped_lines {
        let index = (*line_number as usize).saturating_sub(1);
        if index >= lines.len() {
            bail!(
                "line {} out of range for {}",
                line_number,
                absolute_path.display()
            );
        }
        let line_content = lines[index];
        let content_hash = hash::hash_line(line_content);
        let mapping = LineMapping {
            id: 0,
            prompt_id: prompt_id.to_string(),
            file_path: file_path.clone(),
            line_number: *line_number,
            content_hash,
            original_content: line_content.to_string(),
            created_at: timestamp,
        };
        queries::upsert_line_mapping(db.conn(), &mapping)?;
    }

    Ok(deduped_lines.len())
}

fn resolve_file_path(root: &Path, path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        Ok(root.join(path))
    }
}

fn relative_path(root: &Path, path: &Path) -> Result<String> {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let cleaned = clean_path(relative);
    Ok(cleaned.to_string_lossy().to_string())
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

fn summarize_prompt(prompt: &str, max_len: usize) -> String {
    prompt.chars().take(max_len).collect()
}

fn dedupe_lines(lines: &[i64]) -> Vec<i64> {
    let mut set = BTreeSet::new();
    for line in lines {
        set.insert(*line);
    }
    set.into_iter().collect()
}
