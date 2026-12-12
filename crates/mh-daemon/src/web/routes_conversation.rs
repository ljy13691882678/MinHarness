use super::state::WebState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Deserialize)]
pub(super) struct EditTurnReq {
    turn: u32,
    operation: String,
}

pub(super) async fn edit_turn_handler(
    State(st): State<Arc<WebState>>,
    Path(sid): Path<String>,
    Json(req): Json<EditTurnReq>,
) -> impl IntoResponse {
    if sid.is_empty()
        || sid.len() > 128
        || !sid
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false, "error": "invalid session id"
            })),
        );
    }
    // Hold the writer guard until the edit is committed, excluding task startup.
    let running = st.running_tasks.write().await;
    if running.contains_key(&sid) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "ok": false, "error": "请先停止当前会话任务，再操作消息"
            })),
        );
    }
    let result = match req.operation.as_str() {
        "recall" | "delete" => st.store.rewind_turn(&sid, req.turn).await.map(|task| {
            serde_json::json!({"ok": true, "session_id": sid,
                "recalled_text": if req.operation == "recall" { task } else { String::new() }})
        }),
        "fork" => st.store.fork_turn(&sid, req.turn).await.map(
            |meta| serde_json::json!({"ok": true, "session_id": meta.session_id, "session": meta}),
        ),
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({
                    "ok": false, "error": "unknown conversation operation"
                })),
            )
        }
    };
    drop(running);
    match result {
        Ok(value) => (StatusCode::OK, Json(value)),
        Err(err) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "ok": false, "error": err.to_string()
            })),
        ),
    }
}
