// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use axum::extract::{Path, Query, State};
use axum::Extension;
use axum::Json;
use serde::Serialize;
use uuid::Uuid;

use crate::auth::{require_operator, AuthUser};

use crate::api::ApiError;
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct TaskResponse {
    pub task_id: String,
    pub status: String,
    pub operation: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TaskRow {
    pub id: Uuid,
    pub operation: String,
    pub status: String,
    pub progress: i16,
    pub message: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, serde::Deserialize)]
pub struct TaskQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub operation: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i64,
    /// Leave out successful timer upkeep, before the limit is applied.
    #[serde(default)]
    pub hide_routine: bool,
}

fn default_limit() -> i64 {
    200
}

/// Newest tasks first. An empty status or operation matches every task.
async fn fetch_tasks(
    pool: &crate::db::DbPool,
    q: &TaskQuery,
    limit: i64,
) -> Result<Vec<TaskRow>, sqlx::Error> {
    let status = q.status.as_deref().unwrap_or("");
    let operation = format!(
        "%{}%",
        super::audit::escape_like(q.operation.as_deref().unwrap_or(""))
    );
    crate::db::query_as::<_, TaskRow>(
        "SELECT id, operation, status, progress, message,
                strftime('%Y-%m-%dT%H:%M:%SZ', created_at) AS created_at
         FROM tasks
         WHERE (? = '' OR status = ?)
           AND operation LIKE ? ESCAPE '\\'
           AND (? = FALSE
                OR operation NOT IN ('host.inventory', 'kubevirt.inventory')
                OR status NOT IN ('completed', 'succeeded'))
         ORDER BY created_at DESC LIMIT ?",
    )
    .bind(status)
    .bind(status)
    .bind(operation)
    .bind(q.hide_routine)
    .bind(limit)
    .fetch_all(pool)
    .await
}

pub async fn list_tasks(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Query(q): Query<TaskQuery>,
) -> Result<Json<Vec<TaskRow>>, ApiError> {
    require_operator(&actor)?;
    let limit = q.limit.clamp(1, 500);
    let rows = fetch_tasks(&state.pool, &q, limit).await?;
    Ok(Json(rows))
}

pub async fn get_task(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> Result<Json<TaskRow>, ApiError> {
    require_operator(&actor)?;
    let row = crate::db::query_as::<_, TaskRow>(
        "SELECT id, operation, status, progress, message,
                strftime('%Y-%m-%dT%H:%M:%SZ', created_at) AS created_at
         FROM tasks WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(row))
}

pub async fn cancel_task(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> Result<Json<TaskRow>, ApiError> {
    require_operator(&actor)?;
    // Fetch operation/payload before the cancel so an ha.recover task can be
    // compensated below: recover_vms (engine/ha.rs) writes the VM's host_id to
    // the recovery destination and bumps ha_recovery_count *before* the task
    // row is even created, so a still-'pending' ha.recover task has already
    // taken that side effect. A bare status write here — same class of bug as
    // the worker/enqueue/reap terminal-failure paths fixed elsewhere — would
    // leave the VM silently pointing at a host it was never created on.
    let row: Option<(String, serde_json::Value)> =
        crate::db::query_as("SELECT operation, payload FROM tasks WHERE id = ? AND status = 'pending'")
            .bind(id)
            .fetch_optional(&state.pool)
            .await?;
    let Some((operation, payload)) = row else {
        return Err(ApiError::bad_request("task not pending or not found"));
    };
    let updated = crate::db::query(
        "UPDATE tasks SET status = 'cancelled', message = 'cancelled by operator', updated_at = datetime('now')
         WHERE id = ? AND status = 'pending'",
    )
    .bind(id)
    .execute(&state.pool)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(ApiError::bad_request("task not pending or not found"));
    }
    if operation == "ha.recover" {
        let msg = crate::tasks::TaskMessage {
            task_id: id,
            operation,
            payload,
        };
        if let Err(e) = crate::tasks::worker::revert_failed_ha_recovery(&state.pool, &msg).await {
            tracing::error!(task_id = %id, "ha.recover: compensation after operator cancel failed: {e:#}");
        }
    }
    get_task(State(state), Extension(actor), Path(id)).await
}

pub async fn retry_task(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> Result<Json<TaskResponse>, ApiError> {
    require_operator(&actor)?;
    let row: (
        String,
        serde_json::Value,
        Option<String>,
        Option<Uuid>,
        Option<Uuid>,
        String,
    ) = crate::db::query_as(
        "SELECT operation, payload, resource_type, resource_id, host_id, status FROM tasks WHERE id = ?",
    )
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    // Only a task that actually finished (failed/cancelled) is safe to retry —
    // retrying a still-pending/running task would race a duplicate execution
    // against the original, and retrying an already-completed one would
    // re-enqueue with stale payload data.
    if row.5 != "failed" && row.5 != "cancelled" {
        return Err(ApiError::bad_request(format!(
            "task is '{}', not failed/cancelled — nothing to retry",
            row.5
        )));
    }
    // ha.recover carries side effects (host_id write + ha_recovery_count bump)
    // that engine/ha.rs::recover_vms applies *before* creating the task row —
    // see cancel_task's compensation above. Blindly re-enqueuing this stale
    // payload here would skip that bookkeeping, and if the manual retry later
    // fails, finalize_terminal_task_failure's revert_failed_ha_recovery would
    // match on host_id and could revert a VM that a *later, unrelated*
    // successful recovery already moved on — stranding it on the original
    // failed host. The HA scanner already re-attempts recovery on its own
    // (recover_vms re-scans any VM whose host_id still points at an offline
    // host), so there is no safe manual re-entry point here; refuse it.
    if row.0 == "ha.recover" {
        return Err(ApiError::bad_request(
            "ha.recover tasks cannot be manually retried — the HA scanner automatically \
             re-attempts recovery for any VM still pointing at an offline host",
        ));
    }

    let new_id =
        crate::tasks::enqueue::enqueue_task(&state, &row.0, row.1, row.2.as_deref(), row.3, row.4)
            .await?;

    Ok(Json(TaskResponse {
        task_id: new_id.to_string(),
        status: "pending".into(),
        operation: row.0,
    }))
}

#[cfg(test)]
mod list_tests {
    use super::*;

    #[tokio::test]
    async fn routine_upkeep_does_not_crowd_out_older_tasks() {
        let pool = crate::db::testing::pool().await;
        for (operation, status, at) in [
            ("vm.create", "completed", "2026-01-01 00:00:00"),
            ("host.inventory", "failed", "2026-01-02 00:00:00"),
            ("host.inventory", "completed", "2026-01-03 00:00:00"),
            ("kubevirt.inventory", "completed", "2026-01-04 00:00:00"),
        ] {
            crate::db::query(
                "INSERT INTO tasks (id, operation, status, created_at) VALUES (?, ?, ?, ?)",
            )
            .bind(Uuid::new_v4())
            .bind(operation)
            .bind(status)
            .bind(at)
            .execute(&pool)
            .await
            .unwrap();
        }
        let mut q = TaskQuery {
            status: None,
            operation: None,
            limit: 2,
            hide_routine: true,
        };
        let names = |rows: Vec<TaskRow>| rows.into_iter().map(|t| t.operation).collect::<Vec<_>>();
        let rows = fetch_tasks(&pool, &q, 2).await.unwrap();
        assert_eq!(names(rows), ["host.inventory", "vm.create"]);
        q.hide_routine = false;
        let rows = fetch_tasks(&pool, &q, 2).await.unwrap();
        assert_eq!(names(rows), ["kubevirt.inventory", "host.inventory"]);
        q.status = Some("completed".into());
        q.operation = Some("vm.".into());
        let rows = fetch_tasks(&pool, &q, 2).await.unwrap();
        assert_eq!(names(rows), ["vm.create"]);
    }

    #[tokio::test]
    async fn operation_filter_matches_wildcard_characters_literally() {
        let pool = crate::db::testing::pool().await;
        for operation in ["vm.snapshot", "vmXsnapshot", "vm.create"] {
            crate::db::query("INSERT INTO tasks (id, operation, status) VALUES (?, ?, 'completed')")
                .bind(Uuid::new_v4())
                .bind(operation)
                .execute(&pool)
                .await
                .unwrap();
        }
        let count = |op: &str| {
            let q = TaskQuery {
                status: None,
                operation: Some(op.into()),
                limit: 50,
                hide_routine: false,
            };
            let pool = pool.clone();
            async move { fetch_tasks(&pool, &q, 50).await.unwrap().len() }
        };
        assert_eq!(count("").await, 3);
        assert_eq!(count("vm.snap").await, 1);
        assert_eq!(count("vm_snapshot").await, 0, "_ is not a wildcard");
        assert_eq!(count("%").await, 0, "% is not a wildcard");
        assert_eq!(count("vm\\").await, 0);
    }
}
