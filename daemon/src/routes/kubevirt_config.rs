// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Guest access (SSH keys, passwords), placement, run strategy, guest interfaces and VM pools
//! for KubeVirt. Secrets only ever reach kubectl on stdin and live in Kubernetes Secrets.

use std::collections::BTreeMap;

use axum::extract::{Path, Query};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use base64::Engine;
use machina_core::{LibvirtError, LibvirtManager};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use super::k8s::ensure_safe_name;
use super::kubevirt_ops::{guard, kubectl, ContextQuery};
use crate::auth::RequestActor;
use crate::error::AppError;

const VM: &str = "virtualmachines.kubevirt.io";
const VMI: &str = "virtualmachineinstances.kubevirt.io";
const POOL: &str = "virtualmachinepools.pool.kubevirt.io";
/// Marks Secrets this module wrote; nothing else is ever overwritten.
const OWNER_LABEL: &str = "machina.zyvor.dev/vm-access";
const POOL_LABEL: &str = "machina.zyvor.dev/pool";
const MAX_REPLICAS: u32 = 50;

pub(super) fn routes() -> Router<LibvirtManager> {
    Router::new()
        .route("/k8s/kubevirt/virtualmachines/{namespace}/{name}/config", get(get_config).post(set_config))
        .route("/k8s/kubevirt/virtualmachines/{namespace}/{name}/credentials", post(set_credentials))
        .route("/k8s/kubevirt/pools/{namespace}", get(list_pools).post(create_pool))
        .route("/k8s/kubevirt/pools/{namespace}/{name}", post(scale_pool).delete(delete_pool))
}

fn invalid(msg: impl Into<String>) -> LibvirtError {
    LibvirtError::Invalid(msg.into())
}

fn writer(actor: &RequestActor, ns: &str, name: &str) -> Result<(), AppError> {
    guard(actor, ns, name)?;
    if !actor.role.can_write() {
        return Err(LibvirtError::Forbidden("Changing a KubeVirt VM requires the operator or admin role.".into()).into());
    }
    Ok(())
}

async fn get_object(kind: &str, ns: &str, name: &str, ctx: Option<&str>) -> Result<Value, LibvirtError> {
    let out = kubectl(&["get", kind, name, "-n", ns, "-o", "json"], None, ctx).await?;
    serde_json::from_str(&out).map_err(|e| LibvirtError::Operation(format!("kubectl JSON: {e}")))
}

async fn merge_patch(kind: &str, ns: &str, name: &str, patch: &Value, ctx: Option<&str>) -> Result<(), LibvirtError> {
    kubectl(&["patch", kind, name, "-n", ns, "--type=merge", "-p", &patch.to_string()], None, ctx).await.map(drop)
}

// ---------------------------------------------------------------- settings

/// `spec.runStrategy`, or what the older `spec.running` flag means.
fn run_strategy_of(vm: &Value) -> String {
    match vm["spec"]["runStrategy"].as_str() {
        Some(s) => s.to_string(),
        None if vm["spec"]["running"] == true => "Always".into(),
        None => "Halted".into(),
    }
}

fn interfaces_of(vmi: &Value) -> Vec<Value> {
    vmi["status"]["interfaces"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            let ips = match i["ipAddresses"].as_array() {
                Some(a) => Value::Array(a.clone()),
                None => i["ipAddress"].as_str().map(|a| json!([a])).unwrap_or_else(|| json!([])),
            };
            json!({
                "network": i["name"], "name": i["interfaceName"], "mac": i["mac"], "ips": ips,
                "fromAgent": i["infoSource"].as_str().is_some_and(|s| s.contains("guest-agent")),
            })
        })
        .collect()
}

fn cloud_init_volume(vm: &Value) -> Option<(usize, &'static str)> {
    let volumes = vm["spec"]["template"]["spec"]["volumes"].as_array()?;
    volumes.iter().enumerate().find_map(|(i, v)| {
        ["cloudInitNoCloud", "cloudInitConfigDrive"].into_iter().find(|k| v.get(*k).is_some()).map(|k| (i, k))
    })
}

async fn get_config(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<ContextQuery>,
) -> Result<Json<Value>, AppError> {
    guard(&actor, &ns, &name)?;
    let ctx = q.context.as_deref();
    let (vm, vmi, nodes) = tokio::join!(
        get_object(VM, &ns, &name, ctx),
        get_object(VMI, &ns, &name, ctx),
        // Listing nodes may be forbidden; the selector can still be typed.
        kubectl(&["get", "nodes", "-o", "json"], None, ctx),
    );
    let vm = vm?;
    let vmi = vmi.unwrap_or_default();
    let nodes: Vec<Value> = nodes
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["items"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|n| n["metadata"]["name"].clone())
        .collect();
    let condition = |of: &Value, kind: &str| {
        of["status"]["conditions"].as_array().into_iter().flatten().any(|c| c["type"] == kind && c["status"] == "True")
    };
    let spec = &vm["spec"]["template"]["spec"];
    Ok(Json(json!({
        "runStrategy": run_strategy_of(&vm),
        "evictionStrategy": spec["evictionStrategy"],
        "nodeSelector": spec.get("nodeSelector").cloned().unwrap_or_else(|| json!({})),
        "nodes": nodes,
        "node": vmi["status"]["nodeName"],
        "agentConnected": condition(&vmi, "AgentConnected"),
        "restartRequired": condition(&vm, "RestartRequired"),
        "cloudInit": cloud_init_volume(&vm).is_some(),
        "interfaces": interfaces_of(&vmi),
    })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigBody {
    #[serde(default)]
    run_strategy: Option<String>,
    /// Empty string returns to the cluster default.
    #[serde(default)]
    eviction_strategy: Option<String>,
    /// Replaces the whole selector; an empty map removes it.
    #[serde(default)]
    node_selector: Option<BTreeMap<String, String>>,
    #[serde(default)]
    context: Option<String>,
}

fn label_part(s: &str) -> bool {
    let edge = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
    s.len() <= 63
        && edge(s.chars().next())
        && edge(s.chars().last())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn valid_label(key: &str, value: &str) -> bool {
    let key_ok = match key.split_once('/') {
        Some((prefix, rest)) => prefix.len() <= 253 && ensure_safe_name(prefix, "prefix").is_ok() && label_part(rest),
        None => label_part(key),
    };
    key_ok && (value.is_empty() || label_part(value))
}

fn config_patch(vm: &Value, body: &ConfigBody) -> Result<Value, LibvirtError> {
    let mut spec = Map::new();
    let mut template = Map::new();
    if let Some(s) = body.run_strategy.as_deref() {
        if !["Always", "Halted", "Manual", "RerunOnFailure"].contains(&s) {
            return Err(invalid(format!("unknown run strategy \"{s}\"")).into());
        }
        spec.insert("runStrategy".into(), json!(s));
        spec.insert("running".into(), Value::Null);
    }
    if let Some(e) = body.eviction_strategy.as_deref() {
        if !["", "None", "LiveMigrate", "LiveMigrateIfPossible", "External"].contains(&e) {
            return Err(invalid(format!("unknown eviction strategy \"{e}\"")).into());
        }
        template.insert("evictionStrategy".into(), if e.is_empty() { Value::Null } else { json!(e) });
    }
    if let Some(sel) = &body.node_selector {
        if let Some((k, v)) = sel.iter().find(|(k, v)| !valid_label(k, v)) {
            return Err(invalid(format!("\"{k}={v}\" is not a valid node label")).into());
        }
        // A merge patch merges maps, so keys that are going away must be nulled.
        let mut next: Map<String, Value> = vm["spec"]["template"]["spec"]["nodeSelector"]
            .as_object()
            .map(|old| old.keys().map(|k| (k.clone(), Value::Null)).collect())
            .unwrap_or_default();
        next.extend(sel.iter().map(|(k, v)| (k.clone(), json!(v))));
        template.insert("nodeSelector".into(), if sel.is_empty() { Value::Null } else { Value::Object(next) });
    }
    if !template.is_empty() {
        spec.insert("template".into(), json!({"spec": template}));
    }
    if spec.is_empty() {
        return Err(invalid("nothing to change").into());
    }
    Ok(json!({"spec": spec}))
}

async fn set_config(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Json(body): Json<ConfigBody>,
) -> Result<Json<Value>, AppError> {
    writer(&actor, &ns, &name)?;
    let ctx = body.context.as_deref();
    let vm = get_object(VM, &ns, &name, ctx).await?;
    merge_patch(VM, &ns, &name, &config_patch(&vm, &body)?, ctx).await?;
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------- guest access

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CredentialsBody {
    /// `agent` (running guest, qemu-guest-agent) or `cloudinit` (applied at first boot).
    method: String,
    user: String,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    ssh_keys: Vec<String>,
    #[serde(default)]
    context: Option<String>,
}

fn valid_user(u: &str) -> bool {
    u.len() <= 32
        && u.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && u.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

fn valid_ssh_key(k: &str) -> bool {
    let mut parts = k.split_whitespace();
    let kind = parts.next().unwrap_or("");
    k.len() <= 8192
        && !k.chars().any(char::is_control)
        && (kind.starts_with("ssh-") || kind.starts_with("ecdsa-sha2-") || kind.starts_with("sk-"))
        && parts.next().is_some()
}

/// Short Secret name. KubeVirt derives a volume name from it, which is capped at 63 characters.
fn secret_name(vm: &str, what: &str) -> String {
    let clean: String = vm.to_ascii_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(30).collect();
    format!("{}-{what}", clean.trim_matches('-'))
}

fn short_hash(s: &str) -> String {
    Sha256::digest(s.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// The Secret, if it exists and was written here for this VM.
async fn own_secret(ns: &str, name: &str, vm: &str, ctx: Option<&str>) -> Result<Option<Value>, LibvirtError> {
    let out = kubectl(&["get", "secret", name, "-n", ns, "-o", "json", "--ignore-not-found"], None, ctx).await?;
    if out.trim().is_empty() {
        return Ok(None);
    }
    let s: Value = serde_json::from_str(&out).map_err(|e| LibvirtError::Operation(format!("kubectl JSON: {e}")))?;
    if s["metadata"]["annotations"][OWNER_LABEL] != vm {
        return Err(LibvirtError::Invalid(format!("Secret {name} already exists and belongs to something else")));
    }
    Ok(Some(s))
}

/// Create or replace a Secret owned by the VM (deleted with it). `apply` is avoided because it
/// would copy the values into an annotation.
async fn write_secret(vm: &Value, name: &str, data: Map<String, Value>, old: Option<&Value>, ctx: Option<&str>) -> Result<(), LibvirtError> {
    let meta = &vm["metadata"];
    let ns = meta["namespace"].as_str().unwrap_or_default();
    let owner = json!({"apiVersion": "kubevirt.io/v1", "kind": "VirtualMachine", "name": meta["name"], "uid": meta["uid"]});
    // Keep owners added since (a pool made from this VM).
    let mut owners = old.and_then(|o| o["metadata"]["ownerReferences"].as_array().cloned()).unwrap_or_default();
    if !owners.iter().any(|o| o["uid"] == meta["uid"]) {
        owners.push(owner);
    }
    let body = json!({"apiVersion": "v1", "kind": "Secret", "type": "Opaque", "data": data,
        "metadata": {"name": name, "namespace": ns, "labels": {OWNER_LABEL: "true"},
            "annotations": {OWNER_LABEL: meta["name"]}, "ownerReferences": owners}});
    let verb = if old.is_some() { "replace" } else { "create" };
    kubectl(&[verb, "-f", "-"], Some(&body.to_string()), ctx)
        .await
        .map(drop)
        // The API server may quote the object back; never pass that on.
        .map_err(|e| {
            let text = e.to_string();
            let leaked = body["data"].as_object().into_iter().flatten().any(|(_, v)| v.as_str().is_some_and(|v| !v.is_empty() && text.contains(v)));
            if leaked { LibvirtError::Operation(format!("could not {verb} Secret {name}")) } else { e }
        })
}

fn b64(s: &str) -> Value {
    json!(base64::engine::general_purpose::STANDARD.encode(s))
}

fn unb64(s: &str) -> Option<String> {
    base64::engine::general_purpose::STANDARD.decode(s.trim()).ok().and_then(|b| String::from_utf8(b).ok())
}

/// The VM's `accessCredentials` with `entry` added or replacing the one for the same Secret.
fn with_credential(vm: &Value, kind: &str, secret: &str, entry: Value) -> Vec<Value> {
    let mut list = vm["spec"]["template"]["spec"]["accessCredentials"].as_array().cloned().unwrap_or_default();
    match list.iter().position(|c| c[kind]["source"]["secret"]["secretName"] == secret) {
        Some(i) => list[i] = entry,
        None => list.push(entry),
    }
    list
}

async fn put_credential(vm: &Value, kind: &str, secret: &str, propagation: Value, ctx: Option<&str>) -> Result<bool, LibvirtError> {
    let entry = json!({kind: {"source": {"secret": {"secretName": secret}}, "propagationMethod": propagation}});
    let next = with_credential(vm, kind, secret, entry);
    if vm["spec"]["template"]["spec"]["accessCredentials"].as_array() == Some(&next) {
        return Ok(false);
    }
    let meta = &vm["metadata"];
    // resourceVersion makes a concurrent edit fail instead of being overwritten.
    let patch = json!({"metadata": {"resourceVersion": meta["resourceVersion"]},
        "spec": {"template": {"spec": {"accessCredentials": next}}}});
    merge_patch(VM, meta["namespace"].as_str().unwrap_or_default(), meta["name"].as_str().unwrap_or_default(), &patch, ctx).await?;
    Ok(true)
}

/// Cloud-config with the password set, keeping what was there. No YAML parser: our two keys are
/// appended as single top-level lines, and anything that could clash is refused.
fn cloud_config_with_password(old: Option<&str>, user: &str, password: &str) -> Result<String, LibvirtError> {
    let old = old.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("#cloud-config");
    if !old.starts_with("#cloud-config") {
        return Err(invalid("This VM's cloud-init data is not a cloud-config file, so a password cannot be added to it.").into());
    }
    let mut lines: Vec<&str> = old
        .lines()
        .filter(|l| *l != "ssh_pwauth: true" && !l.starts_with("chpasswd: {\""))
        .collect();
    let clash = lines.iter().any(|l| ["chpasswd:", "ssh_pwauth:", "{"].iter().any(|k| l.starts_with(k)));
    if clash {
        return Err(invalid("This VM's cloud-init data already sets passwords. Edit it there.").into());
    }
    let chpasswd = json!({"expire": false, "users": [{"name": user, "password": password, "type": "text"}]});
    let chpasswd = format!("chpasswd: {chpasswd}");
    lines.push("ssh_pwauth: true");
    lines.push(&chpasswd);
    Ok(lines.join("\n") + "\n")
}

/// Move the VM's cloud-init user data into a Secret with the password added.
async fn cloud_init_password(vm: &Value, user: &str, password: &str, ctx: Option<&str>) -> Result<(), AppError> {
    let ns = vm["metadata"]["namespace"].as_str().unwrap_or_default();
    let name = vm["metadata"]["name"].as_str().unwrap_or_default();
    let (index, kind) = cloud_init_volume(vm)
        .ok_or_else(|| invalid("This VM has no cloud-init disk. Use the guest agent method instead."))?;
    let mut volumes = vm["spec"]["template"]["spec"]["volumes"].as_array().cloned().unwrap_or_default();
    let mut source = volumes[index][kind].as_object().cloned().unwrap_or_default();

    let ours = secret_name(name, "cloudinit");
    let referenced = source.get("secretRef").or_else(|| source.get("userDataSecretRef")).and_then(|r| r["name"].as_str()).map(str::to_string);
    let current = match &referenced {
        Some(r) => {
            let s = get_object("secret", ns, r, ctx).await?;
            s["data"]["userdata"].as_str().or_else(|| s["data"]["userData"].as_str()).and_then(unb64)
        }
        None => source
            .get("userData")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| source.get("userDataBase64").and_then(Value::as_str).and_then(unb64)),
    };
    let next = cloud_config_with_password(current.as_deref(), user, password)?;
    let old = own_secret(ns, &ours, name, ctx).await?;
    let data = Map::from_iter([("userdata".to_string(), b64(&next))]);
    write_secret(vm, &ours, data, old.as_ref(), ctx).await?;

    if referenced.as_deref() != Some(ours.as_str()) {
        for key in ["userData", "userDataBase64", "userDataSecretRef"] {
            source.remove(key);
        }
        source.insert("secretRef".into(), json!({"name": ours}));
        volumes[index][kind] = Value::Object(source);
        let patch = json!({"metadata": {"resourceVersion": vm["metadata"]["resourceVersion"]},
            "spec": {"template": {"spec": {"volumes": volumes}}}});
        merge_patch(VM, ns, name, &patch, ctx).await?;
    }
    Ok(())
}

async fn set_credentials(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Json(body): Json<CredentialsBody>,
) -> Result<Json<Value>, AppError> {
    writer(&actor, &ns, &name)?;
    let ctx = body.context.as_deref();
    let user = body.user.trim();
    if !valid_user(user) {
        return Err(invalid("The user name must be a Linux user name (lowercase letters, digits, - and _).").into());
    }
    let password = body.password.as_deref().filter(|p| !p.is_empty());
    if password.is_some_and(|p| p.len() > 256 || p.chars().any(char::is_control)) {
        return Err(invalid("The password must be at most 256 characters on one line.").into());
    }
    let keys: Vec<&str> = body.ssh_keys.iter().map(|k| k.trim()).filter(|k| !k.is_empty()).collect();
    if keys.len() > 20 || !keys.iter().all(|k| valid_ssh_key(k)) {
        return Err(invalid("Each SSH key must be one public key line, such as \"ssh-ed25519 AAAA…\" (20 at most).").into());
    }
    if password.is_none() && keys.is_empty() {
        return Err(invalid("Give a password or an SSH public key.").into());
    }
    let cloudinit = match body.method.as_str() {
        "agent" => false,
        "cloudinit" => true,
        other => return Err(invalid(format!("unknown method \"{other}\"")).into()),
    };
    let vm = get_object(VM, &ns, &name, ctx).await?;

    if !keys.is_empty() {
        let propagation = if cloudinit {
            match cloud_init_volume(&vm) {
                Some((_, "cloudInitConfigDrive")) => json!({"configDrive": {}}),
                Some(_) => json!({"noCloud": {}}),
                None => return Err(invalid("This VM has no cloud-init disk. Use the guest agent method instead.").into()),
            }
        } else {
            json!({"qemuGuestAgent": {"users": [user]}})
        };
        let secret = secret_name(&name, &format!("keys-{}", short_hash(user)));
        let old = own_secret(&ns, &secret, &name, ctx).await?;
        let data = keys.iter().enumerate().map(|(i, k)| (format!("key{i}"), b64(&format!("{k}\n")))).collect();
        write_secret(&vm, &secret, data, old.as_ref(), ctx).await?;
        put_credential(&vm, "sshPublicKey", &secret, propagation, ctx).await?;
    }
    if let Some(p) = password {
        // The key step above may have changed the VM.
        let vm = get_object(VM, &ns, &name, ctx).await?;
        if cloudinit {
            cloud_init_password(&vm, user, p, ctx).await?;
        } else {
            let secret = secret_name(&name, "passwords");
            let old = own_secret(&ns, &secret, &name, ctx).await?;
            let mut data = old.as_ref().and_then(|o| o["data"].as_object().cloned()).unwrap_or_default();
            data.insert(user.to_string(), b64(p));
            write_secret(&vm, &secret, data, old.as_ref(), ctx).await?;
            put_credential(&vm, "userPassword", &secret, json!({"qemuGuestAgent": {}}), ctx).await?;
        }
    }
    Ok(Json(json!({"ok": true})))
}

// ---------------------------------------------------------------- pools

fn pool_row(p: &Value) -> Value {
    json!({
        "name": p["metadata"]["name"],
        "replicas": p["spec"]["replicas"].as_u64().unwrap_or(1),
        "ready": p["status"]["readyReplicas"].as_u64().unwrap_or(0),
    })
}

async fn list_pools(
    Extension(actor): Extension<RequestActor>,
    Path(ns): Path<String>,
    Query(q): Query<ContextQuery>,
) -> Result<Json<Value>, AppError> {
    guard(&actor, &ns, &ns)?;
    let out = kubectl(&["get", POOL, "-n", &ns, "-o", "json"], None, q.context.as_deref()).await?;
    let list: Value = serde_json::from_str(&out).map_err(|e| LibvirtError::Operation(format!("kubectl JSON: {e}")))?;
    Ok(Json(Value::Array(list["items"].as_array().into_iter().flatten().map(pool_row).collect())))
}

/// A pool of copies of `vm`. Disks must be per-VM, so shared claims are refused.
fn pool_from_vm(vm: &Value, pool: &str, replicas: u32) -> Result<Value, LibvirtError> {
    let ns = &vm["metadata"]["namespace"];
    let mut spec = vm["spec"].clone();
    let templates: Vec<String> = spec["dataVolumeTemplates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["metadata"]["name"].as_str().map(str::to_string))
        .collect();
    let shared = spec["template"]["spec"]["volumes"].as_array().into_iter().flatten().any(|v| {
        v.get("persistentVolumeClaim").is_some()
            || v["dataVolume"]["name"].as_str().is_some_and(|n| !templates.iter().any(|t| t == n))
    });
    if shared {
        return Err(invalid("This VM uses an existing disk that every copy would share. A pool needs container disks or disk templates.").into());
    }
    if let Some(o) = spec.as_object_mut() {
        o.remove("running");
    }
    // Halted or Manual would leave the copies switched off.
    if spec["runStrategy"] != "RerunOnFailure" {
        spec["runStrategy"] = json!("Always");
    }
    // Identifiers that must differ per VM.
    let domain = &mut spec["template"]["spec"]["domain"];
    if let Some(f) = domain["firmware"].as_object_mut() {
        f.remove("uuid");
        f.remove("serial");
    }
    if let Some(nics) = domain["devices"]["interfaces"].as_array_mut() {
        for n in nics {
            if let Some(n) = n.as_object_mut() {
                n.remove("macAddress");
            }
        }
    }
    let mut labels = spec["template"]["metadata"]["labels"].as_object().cloned().unwrap_or_default();
    labels.insert(POOL_LABEL.into(), json!(pool));
    spec["template"]["metadata"]["labels"] = Value::Object(labels.clone());
    if let Some(m) = spec["template"]["metadata"].as_object_mut() {
        m.remove("creationTimestamp");
    }
    Ok(json!({"apiVersion": "pool.kubevirt.io/v1beta1", "kind": "VirtualMachinePool",
        "metadata": {"name": pool, "namespace": ns},
        "spec": {"replicas": replicas, "selector": {"matchLabels": {POOL_LABEL: pool}},
            "virtualMachineTemplate": {"metadata": {"labels": labels}, "spec": spec}}}))
}

/// Secrets written for the source VM that the copies will also need.
fn referenced_secrets(vm: &Value) -> Vec<String> {
    let spec = &vm["spec"]["template"]["spec"];
    let creds = spec["accessCredentials"].as_array().into_iter().flatten().filter_map(|c| {
        c["sshPublicKey"]["source"]["secret"]["secretName"].as_str().or_else(|| c["userPassword"]["source"]["secret"]["secretName"].as_str())
    });
    let volumes = spec["volumes"].as_array().into_iter().flatten().filter_map(|v| {
        v["cloudInitNoCloud"]["secretRef"]["name"].as_str().or_else(|| v["cloudInitConfigDrive"]["secretRef"]["name"].as_str())
    });
    creds.chain(volumes).map(str::to_string).collect()
}

/// Make the pool a second owner, so deleting the source VM does not take the Secrets away.
async fn share_secrets(vm: &Value, pool: &Value, ctx: Option<&str>) -> Result<(), LibvirtError> {
    let ns = vm["metadata"]["namespace"].as_str().unwrap_or_default();
    let owner = json!({"apiVersion": "pool.kubevirt.io/v1beta1", "kind": "VirtualMachinePool",
        "name": pool["metadata"]["name"], "uid": pool["metadata"]["uid"]});
    for name in referenced_secrets(vm) {
        let out = kubectl(&["get", "secret", &name, "-n", ns, "--ignore-not-found", "-o",
            "jsonpath={.metadata.labels.machina\\.zyvor\\.dev/vm-access}"], None, ctx).await?;
        if out.trim() == "true" {
            let patch = json!([{"op": "add", "path": "/metadata/ownerReferences/-", "value": owner}]).to_string();
            kubectl(&["patch", "secret", &name, "-n", ns, "--type=json", "-p", &patch], None, ctx).await?;
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct PoolBody {
    name: String,
    vm: String,
    replicas: u32,
    #[serde(default)]
    context: Option<String>,
}

fn check_replicas(n: u32) -> Result<(), LibvirtError> {
    if n > MAX_REPLICAS {
        return Err(invalid(format!("A pool can have at most {MAX_REPLICAS} VMs here.")).into());
    }
    Ok(())
}

async fn create_pool(
    Extension(actor): Extension<RequestActor>,
    Path(ns): Path<String>,
    Json(body): Json<PoolBody>,
) -> Result<Json<Value>, AppError> {
    writer(&actor, &ns, &body.name)?;
    ensure_safe_name(&body.vm, "VM name")?;
    check_replicas(body.replicas)?;
    // The name becomes a label value and the stem of every VM name.
    if body.name.len() > 50 || !label_part(&body.name) || body.name.chars().any(|c| c.is_ascii_uppercase() || c == '_') {
        return Err(invalid("The pool name must be up to 50 lowercase letters, digits, dashes or dots.").into());
    }
    let ctx = body.context.as_deref();
    let vm = get_object(VM, &ns, &body.vm, ctx).await?;
    let manifest = pool_from_vm(&vm, &body.name, body.replicas)?;
    let out = kubectl(&["create", "-f", "-", "-o", "json"], Some(&manifest.to_string()), ctx).await?;
    let pool: Value = serde_json::from_str(&out).map_err(|e| LibvirtError::Operation(format!("kubectl JSON: {e}")))?;
    share_secrets(&vm, &pool, ctx).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Debug, Deserialize)]
struct ScaleBody {
    replicas: u32,
    #[serde(default)]
    context: Option<String>,
}

async fn scale_pool(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Json(body): Json<ScaleBody>,
) -> Result<Json<Value>, AppError> {
    writer(&actor, &ns, &name)?;
    check_replicas(body.replicas)?;
    merge_patch(POOL, &ns, &name, &json!({"spec": {"replicas": body.replicas}}), body.context.as_deref()).await?;
    Ok(Json(json!({"ok": true})))
}

async fn delete_pool(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<ContextQuery>,
) -> Result<Json<Value>, AppError> {
    writer(&actor, &ns, &name)?;
    kubectl(&["delete", POOL, &name, "-n", &ns, "--wait=false"], None, q.context.as_deref()).await?;
    Ok(Json(json!({"ok": true})))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inputs_are_checked() {
        assert!(valid_user("cloud-user") && !valid_user("Root") && !valid_user("-x") && !valid_user("a b"));
        assert!(valid_ssh_key("ssh-ed25519 AAAA me@host") && !valid_ssh_key("ssh-ed25519") && !valid_ssh_key("ssh-rsa A\nB"));
        assert!(valid_label("kubernetes.io/hostname", "node-1") && !valid_label("a b", "x") && !valid_label("a", "-x"));
        let s = secret_name(&"My.vm_".repeat(20), "keys-01234567");
        assert!(format!("{s}-access-cred").len() <= 63 && !s.contains(['.', '_']));
    }

    #[test]
    fn selector_patch_drops_old_keys_and_running_is_replaced() {
        let vm = json!({"spec": {"running": true, "template": {"spec": {"nodeSelector": {"a": "1"}}}}});
        let body: ConfigBody = serde_json::from_value(json!({"runStrategy": "Manual", "nodeSelector": {"b": "2"}})).unwrap();
        let p = config_patch(&vm, &body).unwrap();
        assert_eq!(p["spec"]["running"], Value::Null);
        assert_eq!(p["spec"]["template"]["spec"]["nodeSelector"], json!({"a": null, "b": "2"}));
    }

    #[test]
    fn password_is_added_to_cloud_config_once() {
        // Made at run time, with characters that must survive quoting.
        let made = format!("a: \"{}\"", std::process::id());
        let first = cloud_config_with_password(Some("#cloud-config\npackages: [qemu-guest-agent]\n"), "u", &made).unwrap();
        let again = cloud_config_with_password(Some(&first), "u", &made).unwrap();
        assert_eq!(again.matches("chpasswd:").count(), 1);
        assert!(again.contains("packages: [qemu-guest-agent]"));
        assert!(cloud_config_with_password(Some("#!/bin/sh\n"), "u", &made).is_err());
        assert!(cloud_config_with_password(Some("#cloud-config\nchpasswd:\n  expire: false\n"), "u", &made).is_err());
    }

    #[test]
    fn pool_copies_lose_per_vm_identifiers_and_refuse_shared_disks() {
        let vm = json!({"metadata": {"namespace": "n"}, "spec": {"runStrategy": "Halted", "template": {"spec": {
            "domain": {"firmware": {"uuid": "x"}, "devices": {"interfaces": [{"name": "d", "macAddress": "m"}]}},
            "volumes": [{"containerDisk": {"image": "i"}}]}}}});
        let p = pool_from_vm(&vm, "web", 2).unwrap();
        let spec = &p["spec"]["virtualMachineTemplate"]["spec"];
        assert_eq!(spec["runStrategy"], "Always");
        assert_eq!(spec["template"]["spec"]["domain"]["firmware"], json!({}));
        assert_eq!(spec["template"]["metadata"]["labels"][POOL_LABEL], "web");
        let mut bad = vm;
        bad["spec"]["template"]["spec"]["volumes"] = json!([{"persistentVolumeClaim": {"claimName": "c"}}]);
        assert!(pool_from_vm(&bad, "web", 1).is_err());
    }
}
