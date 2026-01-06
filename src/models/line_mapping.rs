use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineMapping {
    pub id: i64,
    pub prompt_id: String,
    pub file_path: String,
    pub line_number: i64,
    pub content_hash: String,
    pub original_content: String,
    pub created_at: i64,
}
