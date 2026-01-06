use prompt_blame::db::{queries, Db};
use prompt_blame::models::line_mapping::LineMapping;
use prompt_blame::models::prompt::Prompt;
use uuid::Uuid;

#[test]
fn db_round_trip_prompt_and_mapping() {
    let root = temp_root();
    let db = Db::open_at(&root).expect("db open");

    let prompt_id = Uuid::new_v4().to_string();
    let timestamp = chrono::Utc::now().timestamp_millis();
    let prompt = Prompt {
        id: prompt_id.clone(),
        content: "Add auth".to_string(),
        summary: "Add auth".to_string(),
        timestamp,
        session_id: Some("session-1".to_string()),
        commit_hash: None,
    };

    queries::insert_prompt(db.conn(), &prompt).expect("insert prompt");

    let mapping = LineMapping {
        id: 0,
        prompt_id: prompt_id.clone(),
        file_path: "src/auth.rs".to_string(),
        line_number: 10,
        content_hash: "hash".to_string(),
        original_content: "let token = 1;".to_string(),
        created_at: timestamp,
    };

    queries::upsert_line_mapping(db.conn(), &mapping).expect("insert mapping");

    let fetched_mapping = queries::fetch_mapping(db.conn(), "src/auth.rs", 10)
        .expect("fetch mapping")
        .expect("mapping missing");
    assert_eq!(fetched_mapping.prompt_id, prompt_id);

    let fetched_prompt = queries::fetch_prompt(db.conn(), &prompt_id)
        .expect("fetch prompt")
        .expect("prompt missing");
    assert_eq!(fetched_prompt.content, "Add auth");

    let _ = std::fs::remove_dir_all(root);
}

fn temp_root() -> std::path::PathBuf {
    let mut root = std::env::temp_dir();
    root.push(format!("prompt_blame_test_{}", Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create temp dir");
    root
}
