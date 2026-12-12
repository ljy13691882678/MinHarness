//! Round-boundary editing keeps assistant tool calls paired with their results.
//! Rewind/delete affect conversation state only, never device-side effects.
use crate::events::{HarnessEvent, SessionStatus, TimestampedEvent};
use crate::trajectory::{ConversationState, SessionMeta, StepCheckpoint, TrajectoryStore};
use anyhow::{anyhow, ensure, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TurnRecord {
    turn: u32,
    task: String,
    start_event_count: usize,
    end_event_count: usize,
    before: ConversationState,
    after: Option<ConversationState>,
}

async fn atomic_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(value)?).await?;
    fs::rename(tmp, path).await?;
    Ok(())
}

async fn atomic_lines<T: Serialize>(path: &Path, values: &[T]) -> Result<()> {
    let mut bytes = Vec::new();
    for value in values {
        serde_json::to_writer(&mut bytes, value)?;
        bytes.push(b'\n');
    }
    let tmp = path.with_extension("jsonl.tmp");
    fs::write(&tmp, bytes).await?;
    fs::rename(tmp, path).await?;
    Ok(())
}

fn boundary_state(
    sid: &str,
    turns: u32,
    total_steps: u32,
    messages: Vec<mh_model::ChatMessage>,
    events: &[TimestampedEvent],
) -> ConversationState {
    let mut state = ConversationState {
        session_id: sid.into(),
        turns,
        total_steps,
        total_prompt_tokens: 0,
        total_cache_hit_tokens: 0,
        total_completion_tokens: 0,
        messages,
    };
    for ev in events.iter().rev() {
        if let HarnessEvent::SessionFinished {
            total_prompt_tokens,
            total_cache_hit_tokens,
            total_completion_tokens,
            ..
        } = &ev.event
        {
            state.total_prompt_tokens = *total_prompt_tokens;
            state.total_cache_hit_tokens = *total_cache_hit_tokens;
            state.total_completion_tokens = *total_completion_tokens;
            break;
        }
    }
    state
}

impl TrajectoryStore {
    async fn read_turn_record(&self, sid: &str, turn: u32) -> Result<TurnRecord> {
        ensure!(turn > 0, "turn must be positive");
        let path = self
            .session_dir(sid)
            .join("turns")
            .join(format!("{:08}.json", turn));
        match fs::read(path).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                self.reconstruct_legacy_turn(sid, turn).await
            }
            Err(err) => Err(err.into()),
        }
    }

    // Upgrade old histories lazily using exact persisted step snapshots, never text heuristics.
    async fn reconstruct_legacy_turn(&self, sid: &str, turn: u32) -> Result<TurnRecord> {
        let meta = self.read_meta(sid).await?;
        ensure!(turn <= meta.turns, "turn not found");
        let events = self.load_events(sid).await?;
        let start = events.iter().position(|ev| matches!(&ev.event,
            HarnessEvent::SessionStarted { .. } if turn == 1)
            || matches!(&ev.event, HarnessEvent::TurnStarted { turn_index, .. } if *turn_index == turn))
            .ok_or_else(|| anyhow!("历史回合缺少起始事件，请从其他回合开分支"))?;
        let end = events
            .iter()
            .enumerate()
            .skip(start + 1)
            .find(|(_, ev)| {
                matches!(
                    ev.event,
                    HarnessEvent::SessionStarted { .. } | HarnessEvent::TurnStarted { .. }
                )
            })
            .map(|(i, _)| i)
            .unwrap_or(events.len());
        let task = match &events[start].event {
            HarnessEvent::SessionStarted { task, .. } | HarnessEvent::TurnStarted { task, .. } => {
                task.clone()
            }
            _ => unreachable!(),
        };
        let cps = self.load_step_checkpoints(sid).await?;
        let latest = self.load_conversation_state(sid).await?;
        let before = if turn == 1 {
            let system = latest
                .messages
                .first()
                .filter(|m| m.role == "system")
                .ok_or_else(|| anyhow!("history is missing the system message"))?
                .clone();
            boundary_state(sid, 0, 0, vec![system], &[])
        } else {
            let cp = cps
                .iter()
                .rev()
                .find(|cp| cp.turn == turn - 1)
                .ok_or_else(|| anyhow!("历史回合缺少上一轮检查点，保留原记录"))?;
            boundary_state(
                sid,
                turn - 1,
                cp.step,
                cp.messages.clone(),
                &events[..start],
            )
        };
        let after = if turn == meta.turns {
            Some(latest)
        } else {
            cps.iter()
                .rev()
                .find(|cp| cp.turn == turn)
                .map(|cp| boundary_state(sid, turn, cp.step, cp.messages.clone(), &events[..end]))
        };
        Ok(TurnRecord {
            turn,
            task,
            start_event_count: start,
            end_event_count: end,
            before,
            after,
        })
    }

    pub async fn record_turn_start(&self, task: &str, before: ConversationState) -> Result<()> {
        let turn = before.turns + 1;
        let events = self.load_events(&before.session_id).await?;
        let start_event_count = events
            .iter()
            .rposition(|ev| match &ev.event {
                HarnessEvent::SessionStarted { .. } => turn == 1,
                HarnessEvent::TurnStarted { turn_index, .. } => *turn_index == turn,
                _ => false,
            })
            .unwrap_or(events.len());
        let dir = self.session_dir(&before.session_id).join("turns");
        fs::create_dir_all(&dir).await?;
        atomic_json(
            &dir.join(format!("{:08}.json", turn)),
            &TurnRecord {
                turn,
                task: task.to_string(),
                start_event_count,
                end_event_count: 0,
                before,
                after: None,
            },
        )
        .await
    }

    pub async fn record_turn_end(&self, after: &ConversationState) -> Result<()> {
        let mut record = self
            .read_turn_record(&after.session_id, after.turns)
            .await?;
        record.end_event_count = self.load_events(&after.session_id).await?.len();
        record.after = Some(after.clone());
        atomic_json(
            &self
                .session_dir(&after.session_id)
                .join("turns")
                .join(format!("{:08}.json", after.turns)),
            &record,
        )
        .await
    }

    /// Remove the selected round and every later round; return its user input for recall.
    /// Callers must exclude a running task for this session while this method executes.
    pub async fn rewind_turn(&self, sid: &str, turn: u32) -> Result<String> {
        let record = self.read_turn_record(sid, turn).await?;
        let mut meta = self.read_meta(sid).await?;
        let old_state = self.load_conversation_state(sid).await?;
        ensure!(turn <= meta.turns, "turn not found");
        let old_events = self.load_events(sid).await?;
        ensure!(
            record.start_event_count <= old_events.len(),
            "invalid turn event boundary"
        );
        let old_cps = self.load_step_checkpoints(sid).await?;
        let retained_events = &old_events[..record.start_event_count];
        let retained_cps: Vec<StepCheckpoint> = old_cps
            .iter()
            .filter(|cp| cp.turn < turn)
            .cloned()
            .collect();
        let old_meta = meta.clone();
        let before = record.before;
        meta.turns = before.turns;
        if before.turns == 0 {
            meta.task.clear();
        }
        meta.total_steps = before.total_steps;
        meta.total_prompt_tokens = before.total_prompt_tokens;
        meta.total_cache_hit_tokens = before.total_cache_hit_tokens;
        meta.total_completion_tokens = before.total_completion_tokens;
        meta.status = SessionStatus::Completed;
        meta.summary.clear();
        meta.role_call_counts.clear();
        meta.model_call_counts.clear();
        for ev in retained_events {
            match &ev.event {
                HarnessEvent::SessionFinished {
                    status, summary, ..
                } => {
                    meta.status = *status;
                    meta.summary = summary.clone();
                }
                HarnessEvent::ModelResponded {
                    model, model_role, ..
                } => {
                    if let Some(model) = model {
                        *meta.model_call_counts.entry(model.clone()).or_insert(0) += 1;
                    }
                    if let Some(role) = model_role {
                        *meta
                            .role_call_counts
                            .entry(role.as_str().into())
                            .or_insert(0) += 1;
                    }
                }
                _ => {}
            }
        }
        meta.updated_at = Utc::now();
        let dir = self.session_dir(sid);
        // Prepare/read everything first. On an I/O failure restore the previous files.
        let result: Result<()> = async {
            self.save_conversation_state(&before).await?;
            atomic_lines(&dir.join("events.jsonl"), retained_events).await?;
            atomic_lines(&dir.join("checkpoints.jsonl"), &retained_cps).await?;
            self.write_meta(&meta).await?;
            Ok(())
        }
        .await;
        if let Err(err) = result {
            let _ = self.save_conversation_state(&old_state).await;
            let _ = atomic_lines(&dir.join("events.jsonl"), &old_events).await;
            let _ = atomic_lines(&dir.join("checkpoints.jsonl"), &old_cps).await;
            let _ = self.write_meta(&old_meta).await;
            return Err(err);
        }
        // Legacy sessions may not have a turns directory yet.
        fs::create_dir_all(dir.join("turns")).await?;
        let mut entries = fs::read_dir(dir.join("turns")).await?;
        while let Some(entry) = entries.next_entry().await? {
            if entry
                .file_name()
                .to_string_lossy()
                .trim_end_matches(".json")
                .parse::<u32>()
                .is_ok_and(|t| t >= turn)
            {
                fs::remove_file(entry.path()).await?;
            }
        }
        Ok(record.task)
    }

    /// Branch after a completed round, preserving the source and visible history.
    pub async fn fork_turn(&self, sid: &str, turn: u32) -> Result<SessionMeta> {
        ensure!(turn <= self.read_meta(sid).await?.turns, "turn not found");
        let record = self.read_turn_record(sid, turn).await?;
        let mut after = record
            .after
            .ok_or_else(|| anyhow!("selected round is not finished"))?;
        let source_events = self.load_events(sid).await?;
        ensure!(
            record.end_event_count <= source_events.len(),
            "invalid turn event boundary"
        );
        let fork = self.fork_session(sid, None).await?;
        let new_sid = fork.session_id.clone();
        let result: Result<SessionMeta> = async {
            let mut meta = fork;
            meta.turns = turn;
            meta.task = format!("{} [fork@turn {}]", self.read_meta(sid).await?.task, turn);
            meta.summary = format!("Forked from {} after turn {}", sid, turn);
            meta.total_steps = after.total_steps;
            meta.total_prompt_tokens = after.total_prompt_tokens;
            meta.total_cache_hit_tokens = after.total_cache_hit_tokens;
            meta.total_completion_tokens = after.total_completion_tokens;
            meta.forked_from_step = Some(after.total_steps);
            after.session_id = new_sid.clone();
            self.save_conversation_state(&after).await?;
            let mut events: Vec<TimestampedEvent> =
                source_events[..record.end_event_count].to_vec();
            for ev in &mut events {
                ev.session_id = new_sid.clone();
            }
            events.push(Self::make_event(
                &new_sid,
                HarnessEvent::SessionForked {
                    parent_session_id: sid.to_string(),
                    forked_from_step: after.total_steps,
                },
            ));
            atomic_lines(&self.session_dir(&new_sid).join("events.jsonl"), &events).await?;
            let cps: Vec<StepCheckpoint> = self
                .load_step_checkpoints(sid)
                .await?
                .into_iter()
                .filter(|cp| cp.turn <= turn)
                .collect();
            atomic_lines(&self.session_dir(&new_sid).join("checkpoints.jsonl"), &cps).await?;
            let dest = self.session_dir(&new_sid).join("turns");
            fs::create_dir_all(&dest).await?;
            for t in 1..=turn {
                if let Ok(mut r) = self.read_turn_record(sid, t).await {
                    r.before.session_id = new_sid.clone();
                    if let Some(ref mut state) = r.after {
                        state.session_id = new_sid.clone();
                    }
                    atomic_json(&dest.join(format!("{:08}.json", t)), &r).await?;
                }
            }
            // Replayed screenshot events keep their assets; spill files are copied by fork_session.
            let mut entries = fs::read_dir(self.session_dir(sid)).await?;
            while let Some(entry) = entries.next_entry().await? {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if entry.file_type().await?.is_file()
                    && (name_str.ends_with(".png") || name_str.ends_with(".jpg"))
                {
                    fs::copy(entry.path(), self.session_dir(&new_sid).join(&name)).await?;
                }
            }
            let attachments = self.session_dir(sid).join("attachments");
            if let Ok(mut rd) = fs::read_dir(&attachments).await {
                let dest = self.session_dir(&new_sid).join("attachments");
                fs::create_dir_all(&dest).await?;
                while let Some(entry) = rd.next_entry().await? {
                    if entry.file_type().await?.is_file() {
                        fs::copy(entry.path(), dest.join(entry.file_name())).await?;
                    }
                }
            }
            self.write_meta(&meta).await?;
            Ok(meta)
        }
        .await;
        if result.is_err() {
            let _ = self.delete_session(&new_sid).await;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mh_model::ChatMessage;
    use std::collections::BTreeMap;
    fn state(sid: &str, turns: u32, messages: Vec<ChatMessage>) -> ConversationState {
        ConversationState {
            session_id: sid.into(),
            turns,
            total_steps: turns,
            total_prompt_tokens: turns as u64 * 10,
            total_cache_hit_tokens: 0,
            total_completion_tokens: turns as u64,
            messages,
        }
    }
    #[tokio::test]
    async fn rewind_and_branch_keep_state_and_events_consistent() {
        let root = std::env::temp_dir().join(format!("mh-edit-{}", uuid::Uuid::new_v4()));
        let store = TrajectoryStore::new(&root);
        let now = Utc::now();
        let mut meta = SessionMeta {
            session_id: "s".into(),
            task: "first".into(),
            model: "mock".into(),
            status: SessionStatus::Completed,
            summary: "done".into(),
            created_at: now,
            updated_at: now,
            turns: 0,
            total_steps: 0,
            total_prompt_tokens: 0,
            total_cache_hit_tokens: 0,
            total_completion_tokens: 0,
            profile: Default::default(),
            parent_session_id: None,
            forked_from_step: None,
            role_call_counts: BTreeMap::new(),
            model_call_counts: BTreeMap::new(),
        };
        store.init_session(&meta).await.unwrap();
        let mut messages = vec![ChatMessage::system("immutable")];
        for turn in 1..=2 {
            store
                .append_event(&TrajectoryStore::make_event(
                    "s",
                    HarnessEvent::TurnStarted {
                        turn_index: turn,
                        task: format!("task{}", turn),
                    },
                ))
                .await
                .unwrap();
            store
                .record_turn_start(
                    &format!("task{}", turn),
                    state("s", turn - 1, messages.clone()),
                )
                .await
                .unwrap();
            messages.push(ChatMessage::user(format!("task{}", turn)));
            messages.push(ChatMessage::user(format!("result{}", turn)));
            let after = state("s", turn, messages.clone());
            store.save_conversation_state(&after).await.unwrap();
            meta.turns = turn;
            meta.total_steps = turn;
            store.write_meta(&meta).await.unwrap();
            store
                .append_step_checkpoint(
                    "s",
                    &StepCheckpoint {
                        step: turn,
                        turn,
                        saved_at: now,
                        messages: messages.clone(),
                    },
                )
                .await
                .unwrap();
            store.record_turn_end(&after).await.unwrap();
        }
        let fork = store.fork_turn("s", 1).await.unwrap();
        assert_eq!(fork.turns, 1);
        assert_eq!(
            store
                .load_conversation_state(&fork.session_id)
                .await
                .unwrap()
                .messages
                .len(),
            3
        );
        assert_eq!(
            store
                .load_conversation_state("s")
                .await
                .unwrap()
                .messages
                .len(),
            5
        );
        // Missing per-round snapshots on old versions are reconstructed from exact checkpoints.
        fs::remove_dir_all(store.session_dir(&fork.session_id).join("turns"))
            .await
            .unwrap();
        store.rewind_turn(&fork.session_id, 1).await.unwrap();
        assert_eq!(store.read_meta(&fork.session_id).await.unwrap().turns, 0);
        assert_eq!(store.rewind_turn("s", 2).await.unwrap(), "task2");
        assert_eq!(store.read_meta("s").await.unwrap().turns, 1);
        assert_eq!(store.load_events("s").await.unwrap().len(), 1);
        assert_eq!(store.list_checkpoint_steps("s").await.unwrap(), vec![1]);
        store.rewind_turn("s", 1).await.unwrap();
        assert_eq!(
            store.load_conversation_state("s").await.unwrap().messages[0].role,
            "system"
        );
        assert_eq!(store.load_events("s").await.unwrap().len(), 0);
        assert_eq!(store.read_meta("s").await.unwrap().task, "");
        assert!(store.fork_turn("s", 1).await.is_err());
        fs::remove_dir_all(root).await.unwrap();
    }
}
