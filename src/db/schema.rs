pub const INIT_SQL: &str = r#"
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS prompts (
    id TEXT PRIMARY KEY,
    content TEXT NOT NULL,
    summary TEXT NOT NULL,
    timestamp INTEGER NOT NULL,
    session_id TEXT,
    commit_hash TEXT
);

CREATE TABLE IF NOT EXISTS line_mappings (
    id INTEGER PRIMARY KEY,
    prompt_id TEXT NOT NULL REFERENCES prompts(id),
    file_path TEXT NOT NULL,
    line_number INTEGER NOT NULL,
    content_hash TEXT NOT NULL,
    original_content TEXT NOT NULL,
    created_at INTEGER NOT NULL,

    UNIQUE(file_path, line_number)
);

CREATE INDEX IF NOT EXISTS idx_mappings_file ON line_mappings(file_path);
CREATE INDEX IF NOT EXISTS idx_mappings_hash ON line_mappings(content_hash);
CREATE INDEX IF NOT EXISTS idx_prompts_session ON prompts(session_id);
"#;
