// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Per-VM helpers: the undo list and the health diagnosis.

use axum::extract::{Path, State};
use axum::Extension;
use axum::Json;
use uuid::Uuid;

use crate::api::tasks::TaskResponse;
use crate::api::ApiError;
use crate::auth::{require_operator, AuthUser};
use crate::engine::{vm_diagnose, vm_undo};
use crate::state::AppState;
use crate::tasks::enqueue::enqueue_task;

pub async fn list_undo(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(vm_id): Path<Uuid>,
) -> Result<Json<Vec<vm_undo::Entry>>, ApiError> {
    require_operator(&actor)?;
    Ok(Json(vm_undo::list(&state.pool, vm_id).await.map_err(|e| ApiError::internal(e.to_string()))?))
}

pub async fn undo(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path((vm_id, entry_id)): Path<(Uuid, Uuid)>,
) -> Result<Json<TaskResponse>, ApiError> {
    require_operator(&actor)?;
    let step = vm_undo::pending_step(&state.pool, vm_id, entry_id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    match step {
        None => return Err(ApiError::not_found("nothing to undo: the entry is gone or already used")),
        Some(vm_undo::Step::None { reason }) => return Err(ApiError::bad_request(reason)),
        Some(_) => {}
    }
    let host_id: Option<Uuid> = crate::db::query_scalar("SELECT host_id FROM vms WHERE id = ?")
        .bind(vm_id)
        .fetch_one(&state.pool)
        .await?;
    let task_id = enqueue_task(
        &state,
        "vm.undo",
        serde_json::json!({ "vm_id": vm_id.to_string(), "entry_id": entry_id.to_string() }),
        Some("vm"),
        Some(vm_id),
        host_id,
    )
    .await?;
    Ok(Json(TaskResponse { task_id: task_id.to_string(), status: "pending".into(), operation: "vm.undo".into() }))
}

pub async fn diagnose(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(vm_id): Path<Uuid>,
) -> Result<Json<vm_diagnose::Diagnosis>, ApiError> {
    require_operator(&actor)?;
    let evidence = vm_diagnose::gather(&state.pool, vm_id)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?
        .ok_or_else(|| ApiError::not_found("vm not found"))?;
    Ok(Json(vm_diagnose::diagnose(&evidence)))
}
