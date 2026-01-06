# prompt-blame: Rust CLI Plan

## Overview

A performant Rust CLI tool that tracks which Claude Code prompts created/modified each line of code. Claude runs it automatically - users never need to invoke it directly.

## Core Design

### Storage
- SQLite database at `.prompt-blame/prompts.db`
- Globally gitignored via `~/.gitignore_global`
- One database per project

### Data Model

```sql
CREATE TABLE prompts (
    id TEXT PRIMARY KEY,              -- UUID
    content TEXT NOT NULL,            -- Full prompt text
    summary TEXT NOT NULL,            -- First 100 chars for quick display
    timestamp INTEGER NOT NULL,       -- Unix epoch ms
    session_id TEXT,                  -- Claude Code session
    commit_hash TEXT                  -- Git commit (nullable)
);

CREATE TABLE line_mappings (
    id INTEGER PRIMARY KEY,
    prompt_id TEXT NOT NULL REFERENCES prompts(id),
    file_path TEXT NOT NULL,          -- Relative to repo root
    line_number INTEGER NOT NULL,     -- 1-indexed
    content_hash TEXT NOT NULL,       -- SHA256 of normalized line content
    original_content TEXT NOT NULL,   -- The actual line text
    created_at INTEGER NOT NULL,      -- When this mapping was created

    UNIQUE(file_path, line_number)    -- One prompt per line (latest wins)
);

CREATE INDEX idx_mappings_file ON line_mappings(file_path);
CREATE INDEX idx_mappings_hash ON line_mappings(content_hash);
CREATE INDEX idx_prompts_session ON prompts(session_id);
```

## CLI Interface

### Record a prompt and its line changes
```bash
prompt-blame record \
  --prompt "Add JWT authentication" \
  --file src/auth.ts \
  --lines 10-25 \
  --session abc123
```

### Query: What prompt created this line?
```bash
prompt-blame query src/auth.ts:42
# → Prompt: "Add JWT authentication" (2024-01-15 14:32)

prompt-blame query src/auth.ts:40-50 --format json
# → JSON array of line → prompt mappings
```

### SQL interface for bulk operations
```bash
prompt-blame sql "SELECT * FROM prompts WHERE content LIKE '%auth%'"

prompt-blame sql "
  SELECT lm.file_path, lm.line_number, p.summary
  FROM line_mappings lm
  JOIN prompts p ON lm.prompt_id = p.id
  WHERE lm.file_path = 'src/auth.ts'
"

prompt-blame sql "DELETE FROM line_mappings WHERE file_path LIKE 'test/%'"
```

### Batch record from JSON (for Claude to pipe data)
```bash
echo '{"prompt":"Add auth","files":{"src/auth.ts":[10,11,12]}}' | prompt-blame record --stdin
```

### Sync: Update line numbers after file changes
```bash
prompt-blame sync src/auth.ts  # Re-maps based on content hashes
prompt-blame sync --all        # All tracked files
```

### Init
```bash
prompt-blame init  # Creates .prompt-blame/, adds to global gitignore
```

## Project Structure

```
prompt-blame/
├── Cargo.toml
├── src/
│   ├── main.rs              # CLI entry (clap)
│   ├── lib.rs               # Library exports
│   ├── db/
│   │   ├── mod.rs
│   │   ├── schema.rs        # Table definitions
│   │   ├── migrations.rs    # Schema migrations
│   │   └── queries.rs       # Prepared statements
│   ├── commands/
│   │   ├── mod.rs
│   │   ├── init.rs
│   │   ├── record.rs
│   │   ├── query.rs
│   │   ├── sql.rs
│   │   └── sync.rs
│   ├── models/
│   │   ├── mod.rs
│   │   ├── prompt.rs
│   │   └── line_mapping.rs
│   └── utils/
│       ├── mod.rs
│       ├── hash.rs          # Content hashing
│       └── git.rs           # Git operations
└── tests/
    └── integration.rs
```

## Dependencies

```toml
[dependencies]
clap = { version = "4", features = ["derive"] }
rusqlite = { version = "0.31", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
uuid = { version = "1", features = ["v4"] }
sha2 = "0.10"
chrono = "0.4"
anyhow = "1"
thiserror = "1"
```

## Implementation Steps

### Phase 1: Core Infrastructure
1. Project setup with Cargo
2. SQLite database module with migrations
3. Data models (Prompt, LineMapping)
4. Basic CRUD operations

### Phase 2: CLI Commands
5. `init` command - create .prompt-blame/, global gitignore
6. `record` command - store prompt + line mappings
7. `query` command - lookup by file:line
8. `sql` command - raw SQL interface

### Phase 3: Robustness
9. `sync` command - re-map lines using content hashes
10. Batch operations via stdin JSON
11. Error handling and edge cases

### Phase 4: Polish
12. Performance optimization (prepared statements, indexes)
13. Output formats (text, json, table)
14. Tests

## How Claude Uses It

When I modify code, I'll run:
```bash
prompt-blame record --prompt "USER_PROMPT_HERE" --file path/to/file.ts --lines 10-25
```

When user asks "what prompt created this?", I'll run:
```bash
prompt-blame query src/auth.ts:42
```

For bulk analysis:
```bash
prompt-blame sql "SELECT file_path, COUNT(*) as ai_lines FROM line_mappings GROUP BY file_path"
```

## Performance Considerations

- SQLite with WAL mode for concurrent reads
- Prepared statements cached
- Batch inserts for multi-line records
- Content hash index for O(1) lookups
- Lazy line sync (only when queried)
