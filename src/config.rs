use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CONFIG_FILE_NAME: &str = "prompt-blame.ron";
pub const DEFAULT_CONFIG_RON: &str = "(\n    prompt_summary_length: 100,\n    query_single_line_preview_length: 1000,\n    query_multi_line_preview_length: 100,\n)\n";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Config {
    pub prompt_summary_length: usize,
    pub query_single_line_preview_length: usize,
    pub query_multi_line_preview_length: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            prompt_summary_length: 100,
            query_single_line_preview_length: 1000,
            query_multi_line_preview_length: 100,
        }
    }
}

impl Config {
    pub fn load(root: &Path) -> Result<Self> {
        let path = config_path(root);
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let config = ron::from_str(&contents)
            .with_context(|| format!("failed to parse {}", path.display()))?;
        Ok(config)
    }

    pub fn path(root: &Path) -> PathBuf {
        config_path(root)
    }
}

fn config_path(root: &Path) -> PathBuf {
    root.join(CONFIG_FILE_NAME)
}
