// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! The assistant against a fake model server that records what it was sent.

use std::sync::{Arc, Mutex};

use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};
use uuid::Uuid;

use super::*;
use crate::engine::test_support::{seed_host, test_state};

#[derive(Clone)]
struct Fake {
    url: String,
    reply: Arc<Mutex<String>>,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Fake {
    fn says(&self, reply: impl Into<String>) {
        *self.reply.lock().unwrap() = reply.into();
    }
    fn sent(&self) -> String {
        self.seen.lock().unwrap().join("\n")
    }
}

/// Speaks both wire formats.
async fn fake_model() -> Fake {
    let reply = Arc::new(Mutex::new(String::new()));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let route = |anthropic: bool| {
        let (reply, seen) = (reply.clone(), seen.clone());
        post(move |Json(body): Json<Value>| async move {
            seen.lock().unwrap().push(body.to_string());
            let text = reply.lock().unwrap().clone();
            Json(if anthropic {
                json!({"content": [{"type": "text", "text": text}], "stop_reason": "end_turn"})
            } else {
                json!({"choices": [{"message": {"content": text}}]})
            })
        })
    };
    let app = Router::new()
        .route("/v1/chat/completions", route(false))
        .route("/v1/messages", route(true));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Fake { url, reply, seen }
}

fn admin() -> AuthUser {
    user("root", "admin")
}

fn user(name: &str, role: &str) -> AuthUser {
    AuthUser {
        username: name.into(),
        role: role.into(),
        auth_source: Some("local".into()),
    }
}

async fn exec(state: &AppState, sql: &str) {
    crate::db::query(sql).execute(&state.pool).await.unwrap();
}

async fn add_vm(state: &AppState, host: Uuid, name: &str, project: &str) -> Uuid {
    let cluster: Uuid = crate::db::query_scalar("SELECT id FROM clusters LIMIT 1")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let id = Uuid::new_v4();
    crate::db::query(
        "INSERT INTO vms (id, cluster_id, host_id, name, project, spec_json, observed_state, vcpus, memory_mib, last_error)
         VALUES (?, ?, ?, ?, ?, ?, 'running', 2, 2048, ?)",
    )
    .bind(id)
    .bind(cluster)
    .bind(host)
    .bind(name)
    .bind(project)
    .bind(json!({"spec": {"cloud_init": {"password": "SPEC-SECRET", "user_data": "#cloud-config SPEC-DATA"}}}).to_string())
    .bind("disk is full\nguest password=ERR-SECRET")
    .execute(&state.pool)
    .await
    .unwrap();
    id
}

async fn setup(
    provider: Option<(&str, &str)>,
) -> (
    AppState,
    Fake,
    Uuid,
    tokio::sync::mpsc::UnboundedReceiver<crate::tasks::TaskMessage>,
) {
    let (state, rx) = test_state().await;
    let fake = fake_model().await;
    crate::db::query("INSERT INTO clusters (id, name) VALUES (?, 'c')")
        .bind(Uuid::new_v4())
        .execute(&state.pool)
        .await
        .unwrap();
    let host = seed_host(&state.pool, Uuid::new_v4()).await;
    if let Some((kind, key)) = provider {
        exec(&state, "UPDATE clusters SET ai_enabled = 1").await;
        crate::engine::ai::providers::create_provider(
            &state.pool,
            &serde_json::from_value(json!({
                "name": "p", "kind": kind, "base_url": fake.url, "api_key": key, "is_default": true
            }))
            .unwrap(),
        )
        .await
        .unwrap();
    }
    (state, fake, host, rx)
}

fn open() -> Access {
    Access {
        role: "admin".into(),
        projects: None,
    }
}

fn member(role: &str, projects: &[(&str, &str)]) -> Access {
    Access {
        role: role.into(),
        projects: Some(
            projects
                .iter()
                .map(|(p, r)| (p.to_string(), r.to_string()))
                .collect(),
        ),
    }
}

#[test]
fn secret_lines_are_dropped() {
    let text = "boot failed\npassword: hunter2\nkey sk-abcdef123456\nfetch http://u:pw@host/x\ndisk-1 task-run ok\n-----BEGIN PRIVATE KEY-----\nMIIabc";
    let out = redact(text);
    for secret in ["hunter2", "sk-abcdef", "u:pw", "MIIabc"] {
        assert!(!out.contains(secret), "{secret}");
    }
    assert!(out.contains("boot failed") && out.contains("disk-1 task-run ok"));
}

#[test]
fn only_trouble_is_kept_from_a_qemu_log() {
    let log = "/usr/bin/qemu-system-x86_64 \\\n-object secret,data=abc,error \\\n2027 qemu: could not open disk\nall fine";
    assert_eq!(
        diagnostic_lines(log, 10),
        vec!["2027 qemu: could not open disk"]
    );
}

#[test]
fn events_about_a_similarly_named_machine_are_not_picked_up() {
    assert!(mentions("Set db memory to 1 MiB", "db"));
    assert!(!mentions("Set db-2 memory to 1 MiB", "db"));
}

#[test]
fn unknown_actions_and_fields_do_not_parse() {
    for bad in [
        json!({"type": "delete_vm", "vm": "a"}),
        json!({"type": "start_vm", "vm": "a", "host": "b"}),
        json!({"type": "create_vm", "name": "a", "template": "t", "vcpus": 1, "memory_mib": 512, "user_data": "x"}),
    ] {
        assert!(serde_json::from_value::<Action>(bad).is_err());
    }
}

#[tokio::test]
async fn off_until_configured() {
    let (state, fake, host, _rx) = setup(None).await;
    let vm = add_vm(&state, host, "web", "default").await;
    for code in [
        ask(&state, &admin(), &open(), "how many?")
            .await
            .unwrap_err()
            .error_code,
        plan(&state, &admin(), &open(), "start web")
            .await
            .unwrap_err()
            .error_code,
        explain(&state, &admin(), &open(), Subject::Vm, vm)
            .await
            .unwrap_err()
            .error_code,
    ] {
        assert_eq!(code.as_deref(), Some("ai_not_configured"));
    }
    assert!(fake.sent().is_empty());
}

#[tokio::test]
async fn an_anthropic_provider_from_the_providers_page_is_enough() {
    let (state, fake, _, _rx) = setup(Some(("anthropic", "KEY-SECRET"))).await;
    fake.says("None.");
    let a = ask(&state, &admin(), &open(), "how many?").await.unwrap();
    assert_eq!(a.answer, "None.");
    assert!(!fake.sent().contains("KEY-SECRET"));
}

#[tokio::test]
async fn explanations_and_answers_carry_no_secrets() {
    let (state, fake, host, _rx) = setup(Some(("openai_compatible", ""))).await;
    let vm = add_vm(&state, host, "web", "default").await;
    let task = Uuid::new_v4();
    crate::db::query(
        "INSERT INTO tasks (id, operation, status, resource_type, resource_id, payload, message)
         VALUES (?, 'vm.power', 'failed', 'vm', ?, '{\"password\":\"PAYLOAD-SECRET\"}', 'no space left on device')",
    )
    .bind(task)
    .bind(vm)
    .execute(&state.pool)
    .await
    .unwrap();
    let alert = Uuid::new_v4();
    crate::db::query(
        "INSERT INTO notification_outbox (id, kind, payload) VALUES (?, 'alert.warning', ?)",
    )
    .bind(alert)
    .bind(json!({"rule": "cpu", "violations": [{"vm": "web", "value": 99}]}).to_string())
    .execute(&state.pool)
    .await
    .unwrap();
    fake.says("The disk is full.");
    for (subject, id) in [
        (Subject::Vm, vm),
        (Subject::Task, task),
        (Subject::Alert, alert),
    ] {
        let e = explain(&state, &admin(), &open(), subject, id)
            .await
            .unwrap();
        assert_eq!(e.explanation, "The disk is full.");
    }
    ask(&state, &admin(), &open(), "which machines are full?")
        .await
        .unwrap();
    let sent = fake.sent();
    assert!(sent.contains("no space left on device") && sent.contains("disk is full"));
    for secret in ["SPEC-SECRET", "SPEC-DATA", "ERR-SECRET", "PAYLOAD-SECRET"] {
        assert!(!sent.contains(secret), "{secret}");
    }
}

#[tokio::test]
async fn a_project_member_sees_only_their_project() {
    let (state, fake, host, _rx) = setup(Some(("openai_compatible", ""))).await;
    let mine = add_vm(&state, host, "mine-vm", "lab").await;
    let other = add_vm(&state, host, "other-vm", "prod").await;
    let access = member("operator", &[("lab", "viewer")]);
    fake.says("ok");
    ask(&state, &user("sam", "operator"), &access, "list")
        .await
        .unwrap();
    assert!(fake.sent().contains("mine-vm") && !fake.sent().contains("other-vm"));
    let err = explain(
        &state,
        &user("sam", "operator"),
        &access,
        Subject::Vm,
        other,
    )
    .await;
    assert!(err.is_err());
    // A project viewer may read but not change.
    fake.says(
        json!({"actions": [{"type": "stop_vm", "vm": mine.to_string()},
                                 {"type": "stop_vm", "vm": other.to_string()}]})
        .to_string(),
    );
    let p = plan(&state, &user("sam", "operator"), &access, "stop both")
        .await
        .unwrap();
    assert!(p.plan_id.is_none() && p.steps.is_empty());
    assert_eq!(p.rejected.len(), 2);
}

#[tokio::test]
async fn project_access_follows_the_rbac_mode() {
    let (state, _, _, _rx) = setup(None).await;
    crate::db::query("INSERT INTO users (id, username, password_hash, role) VALUES (?, 'sam', 'x', 'operator')")
        .bind(Uuid::new_v4())
        .execute(&state.pool)
        .await
        .unwrap();
    let sam = user("sam", "operator");
    let enforced = Access::load(&state, &sam, Mode::Enforce).await.unwrap();
    assert!(!enforced.can_read("default") && !enforced.can_change("default"));
    let off = Access::load(&state, &sam, Mode::Off).await.unwrap();
    assert!(off.can_change("default"));
    assert!(!member("viewer", &[("lab", "operator")]).can_change("lab"));
}

#[tokio::test]
async fn nothing_runs_until_the_requester_confirms_once() {
    let (state, fake, host, mut rx) = setup(Some(("openai_compatible", ""))).await;
    add_vm(&state, host, "web", "default").await;
    fake.says(format!(
        "```json\n{}\n```",
        json!({"reply": "Here.", "actions": [
            {"type": "stop_vm", "vm": "web"},
            {"type": "resize_vm", "vm": "web", "vcpus": 4},
            {"type": "delete_vm", "vm": "web"},
            {"type": "start_vm", "vm": "missing"}
        ]})
    ));
    let p = plan(&state, &admin(), &open(), "stop web, make it 4 cpus")
        .await
        .unwrap();
    assert_eq!(p.steps.len(), 2, "{:?}", p.rejected);
    assert_eq!(p.rejected.len(), 2);
    assert!(rx.try_recv().is_err(), "planning must not queue work");
    let id = p.plan_id.unwrap();

    assert!(confirm(&state, &user("eve", "admin"), &open(), id)
        .await
        .is_err());
    let done = confirm(&state, &admin(), &open(), id).await.unwrap();
    assert!(done.iter().all(|r| r.ok), "{done:?}");
    assert!(rx.try_recv().is_ok());
    assert!(
        confirm(&state, &admin(), &open(), id).await.is_err(),
        "only once"
    );
}

#[tokio::test]
async fn confirming_rechecks_access_and_expiry() {
    let (state, fake, host, mut rx) = setup(Some(("openai_compatible", ""))).await;
    add_vm(&state, host, "web", "lab").await;
    let sam = user("sam", "operator");
    fake.says(json!({"actions": [{"type": "stop_vm", "vm": "web"}]}).to_string());
    let may = member("operator", &[("lab", "operator")]);

    let id = plan(&state, &sam, &may, "stop web")
        .await
        .unwrap()
        .plan_id
        .unwrap();
    let done = confirm(&state, &sam, &member("operator", &[]), id)
        .await
        .unwrap();
    assert!(!done[0].ok);

    let id = plan(&state, &sam, &may, "stop web")
        .await
        .unwrap()
        .plan_id
        .unwrap();
    exec(&state, "UPDATE assistant_plans SET expires_at = 0").await;
    assert!(confirm(&state, &sam, &may, id).await.is_err());
    assert!(rx.try_recv().is_err());
}

#[tokio::test]
async fn a_confirmed_create_goes_through_the_normal_create() {
    let (state, fake, _, mut rx) = setup(Some(("openai_compatible", ""))).await;
    // Placement refuses a host that has reported no memory.
    exec(&state, "UPDATE hosts SET memory_total_mib = 65536").await;
    crate::db::query("INSERT INTO templates (id, name, version, source_disk) VALUES (?, 'ubuntu', '1', '/x.qcow2')")
        .bind(Uuid::new_v4())
        .execute(&state.pool)
        .await
        .unwrap();
    fake.says(
        json!({"actions": [{"type": "create_vm", "name": "new1", "template": "ubuntu",
        "vcpus": 2, "memory_mib": 2048, "disk_gib": 20}]})
        .to_string(),
    );
    let p = plan(&state, &admin(), &open(), "make new1").await.unwrap();
    let done = confirm(&state, &admin(), &open(), p.plan_id.unwrap())
        .await
        .unwrap();
    assert!(done[0].ok, "{done:?}");
    assert!(rx.try_recv().is_ok());
    let size: (i32, i64) =
        crate::db::query_as("SELECT vcpus, memory_mib FROM vms WHERE name = 'new1'")
            .fetch_one(&state.pool)
            .await
            .unwrap();
    assert_eq!(size, (2, 2048));
}

#[tokio::test]
async fn advice_needs_measurements_and_respects_projects() {
    let (state, _, host, _rx) = setup(None).await;
    add_vm(&state, host, "quiet", "prod").await;
    let none = advice(&state.pool, &open()).await.unwrap();
    assert!(none.idle.is_empty() && none.rightsizing.is_empty());
    let hidden = advice(&state.pool, &member("operator", &[])).await.unwrap();
    assert!(hidden.idle.is_empty() && hidden.rightsizing.is_empty());
}
