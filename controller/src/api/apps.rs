// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! `/api/v1/apps`: containers kept running across hosts. The work is in `engine::apps`.

use axum::extract::{Path, State};
use axum::http::Method;
use axum::Extension;
use axum::Json;
use machina_spec::AppSpec;
use serde::Serialize;
use uuid::Uuid;

use crate::api::ApiError;
use crate::auth::{require_operator, AuthUser};
use crate::engine::apps::{AppRow, CopyRow, APP_SELECT, COPY_SELECT};
use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct CopyView {
    pub id: Uuid,
    pub host: String,
    pub image: String,
    pub state: String,
    pub attempts: i64,
    pub error: String,
}

/// Environment values are left out: they can hold passwords, and anyone who can sign in can list apps.
#[derive(Debug, Serialize)]
pub struct AppView {
    pub project: String,
    pub name: String,
    pub image: String,
    pub replicas: i64,
    pub running: usize,
    pub generation: i64,
    pub status: String,
    pub copies: Vec<CopyView>,
}

async fn view(state: &AppState, app: AppRow) -> Result<AppView, ApiError> {
    let rows: Vec<CopyRow> = crate::db::query_as(&format!(
        "{COPY_SELECT} WHERE app_id = ? ORDER BY created_at, id"
    ))
    .bind(app.id)
    .fetch_all(&state.pool)
    .await?;
    let mut copies = Vec::with_capacity(rows.len());
    for c in rows {
        let host: Option<String> =
            crate::db::query_scalar("SELECT hostname FROM hosts WHERE id = ?")
                .bind(c.host_id)
                .fetch_optional(&state.pool)
                .await?;
        copies.push(CopyView {
            id: c.id,
            host: host.unwrap_or_default(),
            image: serde_json::from_str::<AppSpec>(&c.spec_json)
                .map(|s| s.image)
                .unwrap_or_default(),
            state: c.state,
            attempts: c.attempts,
            error: c.last_error,
        });
    }
    let spec: AppSpec =
        serde_json::from_str(&app.spec_json).map_err(|e| ApiError::internal(e.to_string()))?;
    Ok(AppView {
        project: app.project,
        name: app.name,
        image: spec.image,
        replicas: app.replicas,
        running: copies.iter().filter(|c| c.state == "running").count(),
        generation: app.generation,
        status: app.status_message,
        copies,
    })
}

pub async fn list_apps(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
) -> Result<Json<Vec<AppView>>, ApiError> {
    let rows: Vec<AppRow> = crate::db::query_as(&format!("{APP_SELECT} ORDER BY project, name"))
        .fetch_all(&state.pool)
        .await?;
    let mut out = Vec::new();
    for app in rows {
        if crate::project_rbac::require_project(&state, &actor, &app.project, &Method::GET)
            .await
            .is_ok()
        {
            out.push(view(&state, app).await?);
        }
    }
    Ok(Json(out))
}

pub async fn get_app(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path((project, name)): Path<(String, String)>,
) -> Result<Json<AppView>, ApiError> {
    crate::project_rbac::require_project(&state, &actor, &project, &Method::GET).await?;
    let app: AppRow = crate::db::query_as(&format!("{APP_SELECT} WHERE project = ? AND name = ?"))
        .bind(&project)
        .bind(&name)
        .fetch_one(&state.pool)
        .await?;
    Ok(Json(view(&state, app).await?))
}

#[derive(Debug, Serialize)]
pub struct Applied {
    pub project: String,
    pub name: String,
    pub replicas: u32,
    pub generation: i64,
}

/// The body is the app file, YAML or JSON.
pub async fn apply_app(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    body: String,
) -> Result<Json<Applied>, ApiError> {
    require_operator(&actor)?;
    let spec = AppSpec::parse(&body).map_err(ApiError::bad_request)?;
    crate::project_rbac::require_project(&state, &actor, &spec.project, &Method::POST).await?;
    let (id, generation) = crate::engine::apps::upsert(&state.pool, &spec)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    crate::tasks::enqueue::write_audit(
        &state,
        &actor.username,
        "app.apply",
        "app",
        Some(id),
        serde_json::json!({ "project": spec.project, "name": spec.app, "image": spec.image, "replicas": spec.replicas }),
    )
    .await?;
    Ok(Json(Applied {
        project: spec.project,
        name: spec.app,
        replicas: spec.replicas,
        generation,
    }))
}

pub async fn delete_app(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path((project, name)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_operator(&actor)?;
    crate::project_rbac::require_project(&state, &actor, &project, &Method::DELETE).await?;
    let deleted = crate::engine::apps::delete(&state.pool, &project, &name)
        .await
        .map_err(|e| ApiError::internal(e.to_string()))?;
    if !deleted {
        return Err(ApiError::not_found("app not found"));
    }
    crate::tasks::enqueue::write_audit(
        &state,
        &actor.username,
        "app.delete",
        "app",
        None,
        serde_json::json!({ "project": project, "name": name }),
    )
    .await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}
