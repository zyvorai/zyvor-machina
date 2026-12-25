// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! KubeVirt VM actions and guest-agent data. Uses `kubectl` only, so `virtctl` is not needed.

use std::process::Stdio;
use std::time::Duration;

use axum::extract::{Path, Query};
use axum::{Extension, Json};
use machina_core::LibvirtError;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use super::k8s::{ensure_k8s_context_name, ensure_safe_name, sanitize_kubectl_stderr};
use crate::auth::{require_browser_session_for_host_insight, RequestActor};
use crate::error::AppError;

const TIMEOUT_SECS: u64 = 30;
const SUB: &str = "/apis/subresources.kubevirt.io/v1/namespaces";

/// Run kubectl, optionally feeding `stdin`; returns stdout or the (trimmed) reason it failed.
pub(crate) async fn kubectl(args: &[&str], stdin: Option<&str>, context: Option<&str>) -> Result<String, LibvirtError> {
    let choice = crate::k8s_kubeconfig::kubectl_kubeconfig_choice().await;
    let mut full = choice.prefix.clone();
    if let Some(c) = context.map(str::trim).filter(|c| !c.is_empty()) {
        ensure_k8s_context_name(c)?;
        full.push("--context".into());
        full.push(c.to_string());
    }
    full.extend(args.iter().map(|a| a.to_string()));
    let (program, leading) = machina_core::kubectl::program();
    let mut cmd = Command::new(program);
    cmd.args(leading)
        .args(&full)
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let fail = |e: std::io::Error| LibvirtError::Operation(format!("failed to run kubectl: {e}"));
    let mut child = cmd.spawn().map_err(fail)?;
    if let (Some(body), Some(mut pipe)) = (stdin, child.stdin.take()) {
        pipe.write_all(body.as_bytes()).await.map_err(fail)?;
    }
    let out = tokio::time::timeout(Duration::from_secs(TIMEOUT_SECS), child.wait_with_output())
        .await
        .map_err(|_| LibvirtError::Operation("kubectl command timed out".into()))?
        .map_err(fail)?;
    if !out.status.success() {
        return Err(LibvirtError::Operation(sanitize_kubectl_stderr(&String::from_utf8_lossy(&out.stderr))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `PUT` on a KubeVirt subresource (start, stop, pause, freeze, …).
pub(crate) async fn subresource(kind: &str, ns: &str, name: &str, verb: &str, context: Option<&str>) -> Result<(), LibvirtError> {
    let path = format!("{SUB}/{ns}/{kind}/{name}/{verb}");
    // Freeze is refused without a timeout; KubeVirt thaws the disks by itself after it.
    let body = if verb == "freeze" { r#"{"unfreezeTimeout":"5m"}"# } else { "{}" };
    kubectl(&["replace", "--raw", &path, "-f", "-"], Some(body), context).await.map(drop)
}

async fn create(manifest: Value, context: Option<&str>) -> Result<(), LibvirtError> {
    kubectl(&["create", "-f", "-"], Some(&manifest.to_string()), context).await.map(drop)
}

pub(crate) fn guard(actor: &RequestActor, ns: &str, name: &str) -> Result<(), AppError> {
    require_browser_session_for_host_insight(actor)?;
    ensure_safe_name(ns, "namespace")?;
    ensure_safe_name(name, "name")?;
    Ok(())
}

#[derive(Debug, Deserialize)]
pub(crate) struct ActionBody {
    action: String,
    /// Snapshot name (restore, delete) or the new VM's name (clone).
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    context: Option<String>,
}

/// A name that is unique enough for a CR created by a button press.
pub(super) fn stamped(prefix: &str) -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let mut p: String = prefix.chars().take(40).collect();
    p = p.trim_end_matches(['-', '.']).to_string();
    format!("{p}-{secs}")
}

pub(crate) async fn kubevirt_vm_action(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Json(body): Json<ActionBody>,
) -> Result<Json<Value>, AppError> {
    guard(&actor, &ns, &name)?;
    if !actor.role.can_write() {
        return Err(LibvirtError::Forbidden("Changing a KubeVirt VM requires the operator or admin role.".into()).into());
    }
    let ctx = body.context.as_deref();
    let target = body.target.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let need = |what: &str| -> Result<&str, AppError> {
        let t = target.ok_or_else(|| LibvirtError::Invalid(format!("{what} is required")))?;
        ensure_safe_name(t, what)?;
        Ok(t)
    };
    let vm_ref = |n: &str| json!({"apiGroup": "kubevirt.io", "kind": "VirtualMachine", "name": n});
    match body.action.as_str() {
        v @ ("pause" | "unpause" | "softreboot" | "freeze" | "unfreeze") => {
            subresource("virtualmachineinstances", &ns, &name, v, ctx).await?
        }
        "migrate" => {
            create(json!({"apiVersion": "kubevirt.io/v1", "kind": "VirtualMachineInstanceMigration",
                "metadata": {"name": stamped(&format!("{name}-move")), "namespace": ns},
                "spec": {"vmiName": name}}), ctx).await?
        }
        "snapshot" => {
            create(json!({"apiVersion": "snapshot.kubevirt.io/v1beta1", "kind": "VirtualMachineSnapshot",
                "metadata": {"name": stamped(&name), "namespace": ns},
                "spec": {"source": vm_ref(&name)}}), ctx).await?
        }
        "restore" => {
            let snap = need("snapshot")?;
            create(json!({"apiVersion": "snapshot.kubevirt.io/v1beta1", "kind": "VirtualMachineRestore",
                "metadata": {"name": stamped(&format!("{name}-restore")), "namespace": ns},
                "spec": {"target": vm_ref(&name), "virtualMachineSnapshotName": snap}}), ctx).await?
        }
        "delete_snapshot" => {
            let snap = need("snapshot")?;
            kubectl(&["delete", "virtualmachinesnapshots.snapshot.kubevirt.io", snap, "-n", &ns, "--wait=false"], None, ctx).await?;
        }
        "clone" => {
            let new = need("new VM name")?;
            create(json!({"apiVersion": "clone.kubevirt.io/v1beta1", "kind": "VirtualMachineClone",
                "metadata": {"name": stamped(&format!("{name}-clone")), "namespace": ns},
                "spec": {"source": vm_ref(&name), "target": vm_ref(new)}}), ctx).await?
        }
        other => return Err(LibvirtError::Invalid(format!("unknown action \"{other}\"")).into()),
    }
    Ok(Json(json!({"ok": true, "action": body.action, "namespace": ns, "name": name})))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ContextQuery {
    #[serde(default)]
    pub(crate) context: Option<String>,
}

/// Guest-agent data and snapshots for one VM. Parts that cannot be read come back empty.
pub(crate) async fn kubevirt_vm_guest(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<ContextQuery>,
) -> Result<Json<Value>, AppError> {
    guard(&actor, &ns, &name)?;
    let ctx = q.context.as_deref();
    let read = |what: &'static str| {
        let path = format!("{SUB}/{ns}/virtualmachineinstances/{name}/{what}");
        async move { kubectl(&["get", "--raw", &path], None, ctx).await.ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) }
    };
    let snaps = async {
        kubectl(&["get", "virtualmachinesnapshots.snapshot.kubevirt.io", "-n", &ns, "-o", "json"], None, ctx)
            .await
            .map(|s| snapshots_of(&s, &name))
    };
    let (info, users, filesystems, snapshots) = tokio::join!(read("guestosinfo"), read("userlist"), read("filesystemlist"), snaps);
    Ok(Json(json!({
        "info": info,
        "users": users.map(|u| u["items"].clone()).unwrap_or_else(|| json!([])),
        "filesystems": filesystems.map(|f| f["items"].clone()).unwrap_or_else(|| json!([])),
        "snapshots": snapshots.unwrap_or_default(),
    })))
}

/// The snapshots that belong to `vm`, newest first.
fn snapshots_of(list_json: &str, vm: &str) -> Vec<Value> {
    let list: Value = serde_json::from_str(list_json).unwrap_or_default();
    let mut out: Vec<Value> = list["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["spec"]["source"]["name"] == vm)
        .map(|s| json!({
            "name": s["metadata"]["name"],
            "created": s["metadata"]["creationTimestamp"],
            "ready": s["status"]["readyToUse"].as_bool().unwrap_or(false),
        }))
        .collect();
    out.sort_by(|a, b| b["created"].as_str().cmp(&a["created"].as_str()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_are_filtered_by_vm_and_newest_first() {
        let j = r#"{"items":[
            {"metadata":{"name":"a","creationTimestamp":"2026-01-01T00:00:00Z"},"spec":{"source":{"name":"web"}},"status":{"readyToUse":true}},
            {"metadata":{"name":"b","creationTimestamp":"2026-02-01T00:00:00Z"},"spec":{"source":{"name":"web"}}},
            {"metadata":{"name":"c"},"spec":{"source":{"name":"db"}}}]}"#;
        let s = snapshots_of(j, "web");
        assert_eq!(s.iter().map(|v| v["name"].as_str().unwrap()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(s[1]["ready"], true);
    }

    #[test]
    fn generated_names_stay_valid() {
        let n = stamped(&"x-".repeat(60));
        assert!(n.len() <= 60 && !n.contains("--"));
    }
}
