
mod api_web {
    mod state {
        pub struct WebState {
            pub running_tasks: tokio::sync::RwLock<std::collections::HashMap<String, ()>>,
            pub store: crate::trajectory::TrajectoryStore,
        }
    }
    mod routes {
        include!("/tmp/routes_conversation.rs");
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use axum::{body::Body, http::{Request, StatusCode}, routing::post, Router};
        use std::sync::Arc;
        use tower::ServiceExt;
        async fn request(app: &Router, sid: &str, op: &str, turn: u32) -> (StatusCode, serde_json::Value) {
            let response = app.clone().oneshot(Request::builder().method("POST")
                .uri(format!("/api/sessions/{}/turns/edit", sid))
                .header("content-type", "application/json")
                .body(Body::from(serde_json::json!({"operation":op,"turn":turn}).to_string())).unwrap()).await.unwrap();
            let status = response.status();
            let body = axum::body::to_bytes(response.into_body(), 100000).await.unwrap();
            (status, serde_json::from_slice(&body).unwrap())
        }
        #[tokio::test]
        async fn actual_axum_endpoint_roundtrip_and_running_guard() {
            use crate::trajectory::{TrajectoryStore,SessionMeta,ConversationState};
            use crate::events::{HarnessEvent,SessionStatus};
            use crate::ChatMessage;
            let root = std::env::temp_dir().join(format!("mh-api-edit-{}", uuid::Uuid::new_v4()));
            let store = TrajectoryStore::new(&root);
            let now = chrono::Utc::now();
            store.init_session(&SessionMeta { session_id:"s".into(), task:"输入".into(), model:"mock".into(),
                status:SessionStatus::Completed,summary:"done".into(),created_at:now,updated_at:now,
                turns:1,total_steps:1,total_prompt_tokens:0,total_cache_hit_tokens:0,total_completion_tokens:0,
                profile:Default::default(),parent_session_id:None,forked_from_step:None,
                role_call_counts:Default::default(),model_call_counts:Default::default() }).await.unwrap();
            store.append_event(&TrajectoryStore::make_event("s",HarnessEvent::TurnStarted { turn_index:1,task:"输入".into() })).await.unwrap();
            let mut state = ConversationState {session_id:"s".into(), turns:0,total_steps:0,total_prompt_tokens:0,
                total_cache_hit_tokens:0,total_completion_tokens:0,messages:vec![ChatMessage::system("sys")]};
            store.record_turn_start("输入",state.clone()).await.unwrap();
            state.turns=1; state.total_steps=1; state.messages.push(ChatMessage::user("输入"));
            store.save_conversation_state(&state).await.unwrap();
            store.record_turn_end(&state).await.unwrap();
            let st=Arc::new(state::WebState {store:store.clone(),running_tasks:Default::default()});
            let app = Router::new().route("/api/sessions/:id/turns/edit",post(routes::edit_turn_handler)).with_state(st.clone());
            assert_eq!(request(&app,"s","unknown",1).await.0,StatusCode::BAD_REQUEST);
            assert_eq!(request(&app,"s.x","delete",1).await.0,StatusCode::BAD_REQUEST);
            st.running_tasks.write().await.insert("s".into(),());
            assert_eq!(request(&app,"s","recall",1).await.0,StatusCode::CONFLICT);
            assert_eq!(store.read_meta("s").await.unwrap().turns,1);
            st.running_tasks.write().await.clear();
            let (status,fork)=request(&app,"s","fork",1).await;
            assert_eq!(status,StatusCode::OK);
            let child=fork["session_id"].as_str().unwrap();
            assert_ne!(child,"s");
            assert_eq!(store.read_meta("s").await.unwrap().turns,1);
            let (status,result)=request(&app,"s","recall",1).await;
            assert_eq!(status,StatusCode::OK); assert_eq!(result["recalled_text"],"输入");
            assert_eq!(store.read_meta("s").await.unwrap().turns,0);
            assert_eq!(request(&app,child,"delete",1).await.0,StatusCode::OK);
            assert_eq!(store.read_meta(child).await.unwrap().turns,0);
            tokio::fs::remove_dir_all(root).await.unwrap();
        }
    }
}
