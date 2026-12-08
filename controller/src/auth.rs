// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Method, Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use axum::Json;
use base64::Engine;
use serde::{Deserialize, Serialize};

use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub username: String,
    pub role: String,
    /// Federated auth source from JWT claim (`oidc`, `saml`, `local`).
    pub auth_source: Option<String>,
}

pub fn require_admin(user: &AuthUser) -> Result<(), crate::api::ApiError> {
    if user.role == "admin" {
        Ok(())
    } else {
        Err(crate::api::ApiError::forbidden("admin role required")
            .with_remediation("Sign in with an administrator account to manage users."))
    }
}

pub fn require_operator(user: &AuthUser) -> Result<(), crate::api::ApiError> {
    if user.role == "admin" || user.role == "operator" {
        Ok(())
    } else {
        Err(crate::api::ApiError::forbidden("operator role required"))
    }
}

/// Set by the daemon's controller proxy, which authenticates with one service account on
/// behalf of everyone signed in to it. Honouring it can only narrow what that account may do,
/// so it is safe to read from any caller.
const CALLER_ROLE_HEADER: &str = "x-machina-caller-role";

fn rank(role: &str) -> u8 {
    match role {
        "admin" => 2,
        "operator" => 1,
        _ => 0,
    }
}

/// Reads that hand out control of a machine rather than information about it. The console
/// hub plan stays reachable by viewers, who get a read-only grant from it.
fn grants_console(path: &str) -> bool {
    path.starts_with("/api/v1/vms/") && path.contains("/console")
        || path.starts_with("/api/v1/consolehub/")
}

/// The role a request runs with: the account's own role, narrowed to the end user's.
/// A read-only caller may look at what an operator sees (most dashboard APIs ask for
/// operator) but is a viewer for every change and for console access.
fn effective_role(account: &str, caller: Option<&str>, method: &Method, path: &str) -> String {
    let cap = match caller {
        None | Some("admin") => return account.to_string(),
        Some("operator") => "operator",
        Some(_) if matches!(*method, Method::GET | Method::HEAD) && !grants_console(path) => "operator",
        Some(_) => "viewer",
    };
    if rank(account) <= rank(cap) {
        account.to_string()
    } else {
        cap.to_string()
    }
}

fn admit(req: &mut Request<Body>, mut user: AuthUser) {
    // A header that is not plain text is treated as the least privileged caller.
    let caller = req
        .headers()
        .get(CALLER_ROLE_HEADER)
        .map(|v| v.to_str().unwrap_or("readonly"));
    user.role = effective_role(&user.role, caller, req.method(), req.uri().path());
    req.extensions_mut().insert(user);
}

/// The role a signed token carries was true when it was issued. For accounts kept here,
/// use what the database says now, so removing or demoting someone takes effect at once.
/// `None` means the account is gone (or the database cannot say): refuse.
async fn current_user(pool: &crate::db::DbPool, claims: crate::jwt::Claims) -> Option<AuthUser> {
    let role = if claims.auth.as_deref() == Some("local") {
        crate::db::query_scalar::<_, String>("SELECT role FROM users WHERE username = ?")
            .bind(&claims.sub)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten()?
    } else {
        claims.role
    };
    Some(AuthUser {
        username: claims.sub,
        role,
        auth_source: claims.auth,
    })
}

// Fixed, valid bcrypt hash with no known corresponding plaintext used by this
// codebase. It exists purely to give `authenticate` something to hash against
// for unknown usernames — see the comment below.
const DUMMY_BCRYPT_HASH: &str = "$2a$10$N9qo8uLOickgx2ZMRZoMyeIjZAgcfl7p92ldGxad68LJZdL17lhWy";

pub async fn authenticate(
    pool: &crate::db::DbPool,
    username: &str,
    password: &str,
) -> anyhow::Result<Option<AuthUser>> {
    let row: Option<(String, String)> =
        crate::db::query_as("SELECT password_hash, role FROM users WHERE username = ?")
            .bind(username)
            .fetch_optional(pool)
            .await?;

    // Always run bcrypt::verify, even for an unknown username, against a fixed
    // dummy hash — bcrypt is deliberately expensive (~50-100ms), so returning
    // early for a nonexistent user would make login response time an oracle
    // for username enumeration. The dummy hash's plaintext is unknown to us,
    // but that's irrelevant: `role` is None in that branch, so a coincidental
    // match still falls through to `Ok(None)` below.
    let (hash, role) = match row {
        Some((hash, role)) => (hash, Some(role)),
        None => (DUMMY_BCRYPT_HASH.to_string(), None),
    };
    // bcrypt::verify is deliberately expensive (~50-100ms at default cost). Run it
    // on the blocking pool so it doesn't stall an async runtime worker thread —
    // otherwise a burst of Basic-auth requests could starve the executor.
    let password = password.to_string();
    let verified = tokio::task::spawn_blocking(move || bcrypt::verify(&password, &hash)).await??;
    match (verified, role) {
        (true, Some(role)) => Ok(Some(AuthUser {
            username: username.to_string(),
            role,
            auth_source: Some("local".into()),
        })),
        _ => Ok(None),
    }
}

fn parse_basic_auth(value: &str) -> Option<(String, String)> {
    let encoded = value.strip_prefix("Basic ")?;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .ok()?;
    let decoded = String::from_utf8(decoded).ok()?;
    let (user, pass) = decoded.split_once(':')?;
    Some((user.to_string(), pass.to_string()))
}

pub async fn auth_middleware(
    State(state): State<AppState>,
    mut req: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    if std::env::var("MACHINA_SKIP_AUTH").ok().as_deref() == Some("1") {
        admit(
            &mut req,
            AuthUser {
                username: "dev".into(),
                role: "admin".into(),
                auth_source: Some("local".into()),
            },
        );
        return Ok(next.run(req).await);
    }

    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);

    if let Some(value) = auth_header.as_deref() {
        if let Some((user, pass)) = parse_basic_auth(value) {
            if let Ok(Some(user)) = authenticate(&state.pool, &user, &pass).await {
                admit(&mut req, user);
                return Ok(next.run(req).await);
            }
        }
        if let Some(token) = value.strip_prefix("Bearer ") {
            let token = token.trim();
            if let Ok(Some(user)) =
                crate::api::apikeys::authenticate_api_key(&state.pool, token).await
            {
                admit(&mut req, user);
                return Ok(next.run(req).await);
            }
            if let Ok(claims) = crate::jwt::verify_token(&state.config.jwt_secret, token) {
                if let Some(user) = current_user(&state.pool, claims).await {
                    admit(&mut req, user);
                    return Ok(next.run(req).await);
                }
            }
        }
    }

    Err(StatusCode::UNAUTHORIZED)
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub username: String,
    pub role: String,
}

/// Token-exchange login: trades a one-time username/password for a JWT, so a
/// caller (e.g. the web UI's "direct controller" mode) never needs to persist
/// the raw password anywhere — only the resulting short-lived token. Public
/// route (no auth_middleware), rate-limited alongside hosts::join_host.
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, crate::api::ApiError> {
    let user = authenticate(&state.pool, &req.username, &req.password)
        .await
        .map_err(|e| crate::api::ApiError::internal(e.to_string()))?
        .ok_or_else(|| crate::api::ApiError {
            status: StatusCode::UNAUTHORIZED,
            message: "invalid username or password".into(),
            error_code: Some("unauthorized".into()),
            remediation: None,
            object_ref: None,
        })?;
    let token = crate::jwt::issue_token(
        &state.config.jwt_secret,
        &user.username,
        &user.role,
        86400,
        Some("local"),
    )
    .map_err(|e| crate::api::ApiError::internal(e.to_string()))?;
    Ok(Json(LoginResponse {
        token,
        username: user.username,
        role: user.role,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VM: &str = "/api/v1/vms/6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    #[test]
    fn the_caller_role_narrows_the_service_account_and_never_widens_it() {
        let role = |account, caller, method: Method, path: &str| effective_role(account, caller, &method, path);
        assert_eq!(role("admin", None, Method::DELETE, VM), "admin");
        assert_eq!(role("admin", Some("admin"), Method::POST, "/api/v1/users"), "admin");
        assert_eq!(role("admin", Some("operator"), Method::GET, "/api/v1/users"), "operator");
        assert_eq!(role("admin", Some("readonly"), Method::GET, "/api/v1/hosts"), "operator");
        assert_eq!(role("admin", Some("readonly"), Method::POST, VM), "viewer");
        assert_eq!(role("admin", Some("nonsense"), Method::DELETE, VM), "viewer");
        assert_eq!(role("viewer", Some("admin"), Method::GET, "/api/v1/users"), "viewer");
        assert_eq!(role("viewer", Some("operator"), Method::GET, "/api/v1/hosts"), "viewer");
    }

    #[test]
    fn a_read_only_caller_gets_no_console_control() {
        for path in [
            format!("{VM}/console"),
            format!("{VM}/consolehub/plan"),
            "/api/v1/consolehub/sessions/x/replay".to_string(),
        ] {
            assert_eq!(effective_role("admin", Some("readonly"), &Method::GET, &path), "viewer", "{path}");
        }
        assert_eq!(effective_role("admin", Some("readonly"), &Method::GET, "/api/v1/fleet/console"), "operator");
    }

    #[tokio::test]
    async fn a_local_token_follows_the_account_as_it_is_now() {
        let pool = crate::db::testing::pool().await;
        let claims = |auth: &str| crate::jwt::Claims {
            sub: "kim".into(),
            role: "admin".into(),
            exp: 0,
            iat: 0,
            iss: String::new(),
            auth: Some(auth.into()),
        };
        assert!(current_user(&pool, claims("local")).await.is_none(), "no such account");
        crate::db::query("INSERT INTO users (id, username, password_hash, role) VALUES (?, 'kim', 'x', 'viewer')")
            .bind(uuid::Uuid::new_v4())
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(current_user(&pool, claims("local")).await.unwrap().role, "viewer");
        assert_eq!(current_user(&pool, claims("oidc")).await.unwrap().role, "admin");
    }
}
