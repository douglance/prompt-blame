use anyhow::{bail, Context, Result};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::DEFAULT_CONFIG_RON;
use crate::db::Db;

#[derive(clap::Args, Debug)]
#[command(
    about = "Initialize prompt-blame for the current repo",
    long_about = "Creates the .prompt-blame/ database directory, runs migrations, and ensures .prompt-blame/ is globally gitignored.",
    after_help = "Example:\n  prompt-blame init"
)]
pub struct InitArgs {}

pub fn run(_args: &InitArgs) -> Result<()> {
    let db = Db::open()?;
    ensure_global_gitignore()?;
    ensure_config_file(db.root())?;
    println!("Initialized prompt-blame at {}", db.path().display());
    Ok(())
}

fn ensure_global_gitignore() -> Result<()> {
    let path = resolve_excludes_file()?;
    ensure_gitignore_entry(&path, ".prompt-blame/")?;
    Ok(())
}

fn ensure_config_file(root: &Path) -> Result<()> {
    let path = crate::config::Config::path(root);
    if path.exists() {
        return Ok(());
    }
    fs::write(&path, DEFAULT_CONFIG_RON)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

fn resolve_excludes_file() -> Result<PathBuf> {
    let git_output = Command::new("git")
        .args(["config", "--global", "core.excludesfile"])
        .output();

    if let Ok(output) = git_output {
        if output.status.success() {
            let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !raw.is_empty() {
                let home = home_dir()?;
                return Ok(expand_tilde(&raw, &home));
            }
        }
    }

    let home = home_dir()?;
    let path = home.join(".gitignore_global");
    let _ = Command::new("git")
        .args([
            "config",
            "--global",
            "core.excludesfile",
            path.to_string_lossy().as_ref(),
        ])
        .output();
    Ok(path)
}

fn ensure_gitignore_entry(path: &Path, entry: &str) -> Result<()> {
    let mut existing = String::new();
    if path.exists() {
        existing = fs::read_to_string(path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        if existing.lines().any(|line| line.trim() == entry) {
            return Ok(());
        }
    }

    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .with_context(|| format!("failed to open {}", path.display()))?;

    if !existing.is_empty() && !existing.ends_with('\n') {
        file.write_all(b"\n")?;
    }
    file.write_all(entry.as_bytes())?;
    file.write_all(b"\n")?;
    Ok(())
}

fn expand_tilde(path: &str, home: &Path) -> PathBuf {
    if path == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return home.join(rest);
    }
    PathBuf::from(path)
}

fn home_dir() -> Result<PathBuf> {
    if let Ok(home) = std::env::var("HOME") {
        return Ok(PathBuf::from(home));
    }
    if let Ok(home) = std::env::var("USERPROFILE") {
        return Ok(PathBuf::from(home));
    }
    bail!("unable to determine home directory")
}
