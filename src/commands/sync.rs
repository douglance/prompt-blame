use anyhow::{bail, Context, Result};
use rusqlite::params;
use std::collections::{HashMap, VecDeque};
use std::path::{Component, Path, PathBuf};

use crate::db::{queries, Db};
use crate::utils::hash;

#[derive(clap::Args, Debug)]
#[command(
    about = "Re-map tracked lines after file changes",
    long_about = "Matches stored line hashes against current file contents to update line numbers or remove stale mappings.",
    after_help = "Examples:\n  prompt-blame sync src/auth.rs\n  prompt-blame sync --all"
)]
pub struct SyncArgs {
    #[arg(value_name = "FILE", help = "File to sync (relative to repo root)")]
    pub file: Option<PathBuf>,
    #[arg(long, help = "Sync all tracked files", conflicts_with = "file")]
    pub all: bool,
}

pub fn run(args: &SyncArgs) -> Result<()> {
    let mut db = Db::open()?;
    let files = if args.all {
        queries::fetch_tracked_files(db.conn())?
    } else if let Some(file) = &args.file {
        vec![normalize_file_path(db.root(), file)]
    } else {
        bail!("sync requires a file path or --all");
    };

    if files.is_empty() {
        println!("No tracked files to sync");
        return Ok(());
    }

    for file in files {
        sync_file(&mut db, &file)?;
    }

    Ok(())
}

fn sync_file(db: &mut Db, file_path: &str) -> Result<()> {
    let mappings = queries::fetch_mappings_for_file(db.conn(), file_path)?;
    if mappings.is_empty() {
        println!("{}: no tracked lines", file_path);
        return Ok(());
    }

    let absolute_path = resolve_file_path(db.root(), file_path);
    if !absolute_path.exists() {
        println!("{}: file not found", file_path);
        return Ok(());
    }

    let contents = std::fs::read_to_string(&absolute_path)
        .with_context(|| format!("failed to read {}", absolute_path.display()))?;
    let lines: Vec<&str> = contents.lines().collect();
    let mut hash_map: HashMap<String, VecDeque<(i64, String)>> = HashMap::new();

    for (idx, line) in lines.iter().enumerate() {
        let line_number = (idx + 1) as i64;
        let content_hash = hash::hash_line(line);
        hash_map
            .entry(content_hash)
            .or_default()
            .push_back((line_number, (*line).to_string()));
    }

    let mut updates = Vec::new();
    let mut stale_ids = Vec::new();
    let mut unchanged = 0usize;

    for mapping in mappings {
        if let Some(queue) = hash_map.get_mut(&mapping.content_hash) {
            if let Some((new_line, new_content)) = queue.pop_front() {
                let line_changed = new_line != mapping.line_number;
                let content_changed = new_content != mapping.original_content;
                if line_changed || content_changed {
                    updates.push(Update {
                        id: mapping.id,
                        new_line,
                        new_content,
                        line_changed,
                    });
                } else {
                    unchanged += 1;
                }
            } else {
                stale_ids.push(mapping.id);
            }
        } else {
            stale_ids.push(mapping.id);
        }
    }

    let tx = db.conn_mut().transaction()?;
    for id in &stale_ids {
        tx.execute("DELETE FROM line_mappings WHERE id = ?1", params![id])?;
    }

    for update in updates.iter().filter(|u| u.line_changed) {
        tx.execute(
            "UPDATE line_mappings SET line_number = ?1 WHERE id = ?2",
            params![-update.id, update.id],
        )?;
    }

    for update in &updates {
        tx.execute(
            "UPDATE line_mappings SET line_number = ?1, original_content = ?2 WHERE id = ?3",
            params![update.new_line, update.new_content, update.id],
        )?;
    }

    tx.commit()?;

    println!(
        "{}: {} updated, {} unchanged, {} removed",
        file_path,
        updates.len(),
        unchanged,
        stale_ids.len()
    );
    Ok(())
}

fn resolve_file_path(root: &Path, file_path: &str) -> PathBuf {
    let path = Path::new(file_path);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    }
}

fn normalize_file_path(root: &Path, file: &Path) -> String {
    let cleaned = clean_path(file);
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

struct Update {
    id: i64,
    new_line: i64,
    new_content: String,
    line_changed: bool,
}
