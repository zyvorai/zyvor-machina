// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! `/api/v1/ai/assistant/*`. Operator or admin; project rules are applied per request.

use axum::extract::{Path, State};
use axum::{Extension, Json};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::api::ApiError;
use crate::auth::{require_operator, AuthUser};
use crate::engine::ai::assistant::{self, Access};
use crate::state::AppState;

async fn access(state: &AppState, actor: &AuthUser) -> Result<Access, ApiError> {
    require_operator(actor)?;
    Access::load(state, actor, crate::project_rbac::mode()).await
}

pub async fn status(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
) -> Result<Json<Value>, ApiError> {
    require_operator(&actor)?;
    Ok(Json(
        json!({ "configured": assistant::configured(&state.pool).await }),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExplainBody {
    pub subject: assistant::Subject,
    pub id: Uuid,
}

pub async fn explain(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Json(body): Json<ExplainBody>,
) -> Result<Json<assistant::Explanation>, ApiError> {
    let access = access(&state, &actor).await?;
    assistant::explain(&state, &actor, &access, body.subject, body.id)
        .await
        .map(Json)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextBody {
    pub text: String,
}

pub async fn ask(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Json(body): Json<TextBody>,
) -> Result<Json<assistant::Answer>, ApiError> {
    let access = access(&state, &actor).await?;
    assistant::ask(&state, &actor, &access, &body.text)
        .await
        .map(Json)
}

pub async fn plan(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Json(body): Json<TextBody>,
) -> Result<Json<assistant::Plan>, ApiError> {
    let access = access(&state, &actor).await?;
    assistant::plan(&state, &actor, &access, &body.text)
        .await
        .map(Json)
}

pub async fn confirm(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<assistant::StepResult>>, ApiError> {
    let access = access(&state, &actor).await?;
    assistant::confirm(&state, &actor, &access, id)
        .await
        .map(Json)
}

pub async fn advice(
    State(state): State<AppState>,
    Extension(actor): Extension<AuthUser>,
) -> Result<Json<assistant::Advice>, ApiError> {
    let access = access(&state, &actor).await?;
    assistant::advice(&state.pool, &access)
        .await
        .map(Json)
        .map_err(|e| ApiError::internal(e.to_string()))
}
