use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub content: String,
    pub summary: String,
    pub timestamp: i64,
    pub session_id: Option<String>,
    pub commit_hash: Option<String>,
}
