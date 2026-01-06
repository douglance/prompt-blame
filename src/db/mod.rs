use anyhow::Result;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

use crate::utils::git;

pub mod migrations;
pub mod queries;
pub mod schema;

pub struct Db {
    conn: Connection,
    root: PathBuf,
    path: PathBuf,
}

impl Db {
    pub fn open() -> Result<Self> {
        let root = git::repo_root()?;
        Self::open_at(&root)
    }

    pub fn open_at(root: &Path) -> Result<Self> {
        let path = db_path(root);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&path)?;
        conn.pragma_update(None, "journal_mode", &"WAL")?;
        conn.execute("PRAGMA foreign_keys = ON", [])?;
        migrations::run(&conn)?;
        Ok(Self {
            conn,
            root: root.to_path_buf(),
            path,
        })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

pub fn db_path(root: &Path) -> PathBuf {
    root.join(".prompt-blame").join("prompts.db")
}
