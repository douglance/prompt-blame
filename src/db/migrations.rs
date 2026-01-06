use anyhow::Result;
use rusqlite::Connection;

use super::schema;

pub fn run(conn: &Connection) -> Result<()> {
    conn.execute_batch(schema::INIT_SQL)?;
    Ok(())
}
