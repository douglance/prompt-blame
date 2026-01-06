use anyhow::Result;
use rusqlite::{params, Connection, Row};

use crate::models::line_mapping::LineMapping;
use crate::models::prompt::Prompt;

pub fn insert_prompt(conn: &Connection, prompt: &Prompt) -> Result<()> {
    conn.execute(
        "INSERT INTO prompts (id, content, summary, timestamp, session_id, commit_hash) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            prompt.id,
            prompt.content,
            prompt.summary,
            prompt.timestamp,
            prompt.session_id,
            prompt.commit_hash,
        ],
    )?;
    Ok(())
}

pub fn upsert_line_mapping(conn: &Connection, mapping: &LineMapping) -> Result<()> {
    conn.execute(
        "INSERT INTO line_mappings (prompt_id, file_path, line_number, content_hash, original_content, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(file_path, line_number) DO UPDATE SET
            prompt_id = excluded.prompt_id,
            content_hash = excluded.content_hash,
            original_content = excluded.original_content,
            created_at = excluded.created_at",
        params![
            mapping.prompt_id,
            mapping.file_path,
            mapping.line_number,
            mapping.content_hash,
            mapping.original_content,
            mapping.created_at,
        ],
    )?;
    Ok(())
}

pub fn fetch_mapping(
    conn: &Connection,
    file_path: &str,
    line_number: i64,
) -> Result<Option<LineMapping>> {
    let mut stmt = conn.prepare(
        "SELECT id, prompt_id, file_path, line_number, content_hash, original_content, created_at
         FROM line_mappings WHERE file_path = ?1 AND line_number = ?2",
    )?;
    let mut rows = stmt.query(params![file_path, line_number])?;
    if let Some(row) = rows.next()? {
        Ok(Some(line_mapping_from_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn fetch_prompt(conn: &Connection, prompt_id: &str) -> Result<Option<Prompt>> {
    let mut stmt = conn.prepare(
        "SELECT id, content, summary, timestamp, session_id, commit_hash
         FROM prompts WHERE id = ?1",
    )?;
    let mut rows = stmt.query(params![prompt_id])?;
    if let Some(row) = rows.next()? {
        Ok(Some(prompt_from_row(row)?))
    } else {
        Ok(None)
    }
}

pub fn fetch_mappings_for_file(conn: &Connection, file_path: &str) -> Result<Vec<LineMapping>> {
    let mut stmt = conn.prepare(
        "SELECT id, prompt_id, file_path, line_number, content_hash, original_content, created_at
         FROM line_mappings WHERE file_path = ?1 ORDER BY line_number",
    )?;
    let rows = stmt.query_map(params![file_path], |row| line_mapping_from_row(row))?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row?);
    }
    Ok(results)
}

pub fn fetch_tracked_files(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT DISTINCT file_path FROM line_mappings ORDER BY file_path")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut results = Vec::new();
    for row in rows {
        results.push(row?);
    }
    Ok(results)
}

fn line_mapping_from_row(row: &Row<'_>) -> Result<LineMapping, rusqlite::Error> {
    Ok(LineMapping {
        id: row.get(0)?,
        prompt_id: row.get(1)?,
        file_path: row.get(2)?,
        line_number: row.get(3)?,
        content_hash: row.get(4)?,
        original_content: row.get(5)?,
        created_at: row.get(6)?,
    })
}

fn prompt_from_row(row: &Row<'_>) -> Result<Prompt, rusqlite::Error> {
    Ok(Prompt {
        id: row.get(0)?,
        content: row.get(1)?,
        summary: row.get(2)?,
        timestamp: row.get(3)?,
        session_id: row.get(4)?,
        commit_hash: row.get(5)?,
    })
}
