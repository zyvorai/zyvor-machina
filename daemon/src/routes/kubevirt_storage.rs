// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! KubeVirt/CDI storage: disk import (DataVolume), PVC expansion, VM export and memory dump.
//! Uses `kubectl` only. Export tokens are secrets: they are returned to writers on request and
//! never logged.

use axum::extract::{Path, Query};
use axum::http::header::CACHE_CONTROL;
use axum::response::IntoResponse;
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use base64::Engine;
use machina_core::{LibvirtError, LibvirtManager};
use serde::Deserialize;
use serde_json::{json, Value};

use super::k8s::{ensure_safe_name, safe_namespace};
use super::kubevirt_ops::{kubectl, stamped};
use crate::auth::{require_browser_session_for_host_insight, RequestActor};
use crate::error::AppError;

const SUB: &str = "/apis/subresources.kubevirt.io/v1/namespaces";
const DUMP_LABEL: &str = "machina.zyvor.dev/memory-dump";
const DV: &str = "datavolumes.cdi.kubevirt.io";
const EXPORT: &str = "virtualmachineexports.export.kubevirt.io";

pub(super) fn kubevirt_storage_routes() -> Router<LibvirtManager> {
    Router::new()
        .route("/k8s/kubevirt/disks", get(list_disks).post(import_disk))
        .route(
            "/k8s/kubevirt/disks/{namespace}/{name}",
            delete(cancel_import),
        )
        .route(
            "/k8s/kubevirt/virtualmachines/{namespace}/{name}/storage",
            get(vm_storage).post(vm_storage_action),
        )
        .route(
            "/k8s/kubevirt/exports/{namespace}/{name}/token",
            post(export_token),
        )
}

fn reader(actor: &RequestActor) -> Result<(), AppError> {
    Ok(require_browser_session_for_host_insight(actor)?)
}

fn writer(actor: &RequestActor) -> Result<(), AppError> {
    reader(actor)?;
    if !actor.role.can_write() {
        return Err(
            LibvirtError::Forbidden("This requires the operator or admin role.".into()).into(),
        );
    }
    Ok(())
}

fn invalid(msg: impl Into<String>) -> AppError {
    LibvirtError::Invalid(msg.into()).into()
}

fn parse(s: &str) -> Result<Value, LibvirtError> {
    serde_json::from_str(s)
        .map_err(|e| LibvirtError::Operation(format!("unreadable kubectl output: {e}")))
}

async fn get_json(args: &[&str], context: Option<&str>) -> Result<Value, LibvirtError> {
    let mut full = vec!["get"];
    full.extend_from_slice(args);
    full.extend_from_slice(&["-o", "json"]);
    parse(&kubectl(&full, None, context).await?)
}

async fn create(manifest: Value, context: Option<&str>) -> Result<(), LibvirtError> {
    kubectl(&["create", "-f", "-"], Some(&manifest.to_string()), context)
        .await
        .map(drop)
}

fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v["items"].as_array().into_iter().flatten()
}

/// Bytes in a Kubernetes quantity such as `1500Mi`, `10Gi` or `1G`.
fn quantity(q: &str) -> Option<u128> {
    let q = q.trim();
    let split = q
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(q.len());
    let (num, unit) = q.split_at(split);
    let num: f64 = num.parse().ok()?;
    let mul: f64 = match unit {
        "" => 1.0,
        "k" => 1e3,
        "M" => 1e6,
        "G" => 1e9,
        "T" => 1e12,
        "Ki" => 1024.0,
        "Mi" => 1024f64.powi(2),
        "Gi" => 1024f64.powi(3),
        "Ti" => 1024f64.powi(4),
        _ => return None,
    };
    Some((num * mul) as u128)
}

/// A size typed by a person: a whole number of Mi, Gi or Ti.
fn disk_size(s: &str) -> Result<String, AppError> {
    let s = s.trim();
    let digits = s
        .strip_suffix("Mi")
        .or_else(|| s.strip_suffix("Gi"))
        .or_else(|| s.strip_suffix("Ti"));
    match digits {
        Some(d)
            if !d.is_empty()
                && d.len() <= 6
                && d.bytes().all(|b| b.is_ascii_digit())
                && d.bytes().any(|b| b != b'0') =>
        {
            Ok(s.to_string())
        }
        _ => Err(invalid(
            "size must be a whole number followed by Mi, Gi or Ti, for example 10Gi",
        )),
    }
}

fn clean_text(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 2048
        && !s.starts_with('-')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// `http`/`https` only, without credentials in it (they would be stored in the DataVolume).
fn http_url(url: &str) -> Result<String, AppError> {
    let url = url.trim();
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let host = rest.map(|r| r.split(['/', '?', '#']).next().unwrap_or(""));
    match host {
        Some(h) if clean_text(url) && !h.is_empty() && !h.contains('@') => Ok(url.to_string()),
        _ => Err(invalid(
            "URL must be an http:// or https:// address without a user name or password",
        )),
    }
}

/// A container image as CDI wants it: `docker://host/repo:tag`.
fn registry_url(image: &str) -> Result<String, AppError> {
    let image = image.trim();
    let bare = image.strip_prefix("docker://").unwrap_or(image);
    let host = bare.split('/').next().unwrap_or("");
    if !clean_text(bare)
        || bare.contains("://")
        || host.is_empty()
        || (host.contains('@') && bare.contains('/'))
    {
        return Err(invalid("image must look like quay.io/org/image:tag"));
    }
    Ok(format!("docker://{bare}"))
}

#[derive(Debug, Deserialize)]
struct DisksQuery {
    #[serde(default)]
    namespace: Option<String>,
    #[serde(default)]
    context: Option<String>,
}

/// Query strings can carry signed-URL secrets, so they are not echoed back.
fn source_of(dv: &Value) -> String {
    let s = &dv["spec"]["source"];
    if let Some(u) = s["http"]["url"].as_str() {
        u.split(['?', '#']).next().unwrap_or("").to_string()
    } else if let Some(u) = s["registry"]["url"].as_str() {
        u.to_string()
    } else if let Some(n) = s["pvc"]["name"].as_str() {
        format!("PVC {}/{n}", s["pvc"]["namespace"].as_str().unwrap_or(""))
    } else {
        String::new()
    }
}

fn dv_row(dv: &Value) -> Value {
    let phase = dv["status"]["phase"].as_str().unwrap_or("Pending");
    let message = dv["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|c| c["type"] == "Running")
        .and_then(|c| c["message"].as_str())
        .filter(|_| phase != "Succeeded")
        .unwrap_or("");
    json!({
        "name": dv["metadata"]["name"],
        "phase": phase,
        "progress": dv["status"]["progress"].as_str().filter(|p| *p != "N/A"),
        "restarts": dv["status"]["restartCount"].as_u64().unwrap_or(0),
        "source": source_of(dv),
        "message": message,
    })
}

async fn list_disks(
    Extension(actor): Extension<RequestActor>,
    Query(q): Query<DisksQuery>,
) -> Result<Json<Value>, AppError> {
    reader(&actor)?;
    let ns = safe_namespace(q.namespace.as_deref())?;
    let ctx = q.context.as_deref();
    let (dvs, pvcs, classes) = tokio::join!(
        async { get_json(&[DV, "-n", &ns], ctx).await },
        async { get_json(&["persistentvolumeclaims", "-n", &ns], ctx).await },
        async { get_json(&["storageclasses"], ctx).await },
    );
    let claims: Vec<Value> = items(&pvcs?)
        .filter(|p| !p["metadata"]["name"].as_str().unwrap_or("").starts_with("prime-"))
        .map(|p| json!({"name": p["metadata"]["name"], "size": p["spec"]["resources"]["requests"]["storage"]}))
        .collect();
    let classes: Vec<Value> = classes
        .map(|c| {
            items(&c)
                .map(|s| json!({
                    "name": s["metadata"]["name"],
                    "default": s["metadata"]["annotations"]["storageclass.kubernetes.io/is-default-class"] == "true",
                }))
                .collect()
        })
        .unwrap_or_default();
    Ok(Json(
        json!({"dataVolumes": items(&dvs?).map(dv_row).collect::<Vec<_>>(), "claims": claims, "storageClasses": classes}),
    ))
}

#[derive(Debug, Deserialize)]
struct ImportBody {
    namespace: String,
    name: String,
    /// `http`, `registry` or `pvc`.
    source: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    source_namespace: Option<String>,
    #[serde(default)]
    source_name: Option<String>,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    storage_class: Option<String>,
    #[serde(default)]
    context: Option<String>,
}

fn import_manifest(b: &ImportBody) -> Result<Value, AppError> {
    ensure_safe_name(&b.namespace, "namespace")?;
    ensure_safe_name(&b.name, "name")?;
    let url = b.url.as_deref().unwrap_or("");
    let source = match b.source.as_str() {
        "http" => json!({"http": {"url": http_url(url)?}}),
        "registry" => json!({"registry": {"url": registry_url(url)?}}),
        "pvc" => {
            let name = b.source_name.as_deref().unwrap_or("");
            let ns = b
                .source_namespace
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&b.namespace);
            ensure_safe_name(name, "source PVC")?;
            ensure_safe_name(ns, "source namespace")?;
            json!({"pvc": {"name": name, "namespace": ns}})
        }
        other => return Err(invalid(format!("unknown source \"{other}\""))),
    };
    // Block volumes need containerd's `device_ownership_from_security_context` for the CDI
    // importer to open them; a filesystem volume imports on any cluster.
    let mut storage = json!({"volumeMode": "Filesystem"});
    match b.size.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => storage["resources"] = json!({"requests": {"storage": disk_size(s)?}}),
        // A copy takes the size of its source.
        None if b.source == "pvc" => {}
        None => return Err(invalid("size is required")),
    }
    if let Some(c) = b.storage_class.as_deref().filter(|c| !c.is_empty()) {
        ensure_safe_name(c, "storage class")?;
        storage["storageClassName"] = json!(c);
    }
    Ok(
        json!({"apiVersion": "cdi.kubevirt.io/v1beta1", "kind": "DataVolume",
        // Start now instead of waiting for a VM to use the disk.
        "metadata": {"name": b.name, "namespace": b.namespace,
            "annotations": {"cdi.kubevirt.io/storage.bind.immediate.requested": "true"}},
        "spec": {"source": source, "storage": storage}}),
    )
}

async fn import_disk(
    Extension(actor): Extension<RequestActor>,
    Json(body): Json<ImportBody>,
) -> Result<Json<Value>, AppError> {
    writer(&actor)?;
    create(import_manifest(&body)?, body.context.as_deref()).await?;
    Ok(Json(json!({"ok": true, "name": body.name})))
}

/// Removes an unfinished import. A finished one is a disk and is left alone.
async fn cancel_import(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<DisksQuery>,
) -> Result<Json<Value>, AppError> {
    writer(&actor)?;
    ensure_safe_name(&ns, "namespace")?;
    ensure_safe_name(&name, "name")?;
    let ctx = q.context.as_deref();
    let dv = get_json(&[DV, &name, "-n", &ns], ctx).await?;
    if dv["status"]["phase"] == "Succeeded" {
        return Err(invalid(
            "this import has finished; the disk was not removed",
        ));
    }
    kubectl(&["delete", DV, &name, "-n", &ns, "--wait=false"], None, ctx).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Debug, Deserialize)]
struct ContextQuery {
    #[serde(default)]
    context: Option<String>,
}

/// The PVCs behind a VM's disks as `(volume, claim)`; a DataVolume's PVC has the same name.
fn claims_of(vm: &Value) -> Vec<(String, String)> {
    vm["spec"]["template"]["spec"]["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["memoryDump"].is_null())
        .filter_map(|v| {
            let claim = v["dataVolume"]["name"]
                .as_str()
                .or_else(|| v["persistentVolumeClaim"]["claimName"].as_str())?;
            Some((v["name"].as_str()?.to_string(), claim.to_string()))
        })
        .collect()
}

/// Exports of this VM or of one of its claims, newest first.
fn exports_of(list: &Value, vm: &str, claims: &[String]) -> Vec<Value> {
    let mut out: Vec<Value> = items(list)
        .filter(|e| {
            let src = &e["spec"]["source"];
            let name = src["name"].as_str().unwrap_or("");
            match src["kind"].as_str() {
                Some("VirtualMachine") => name == vm,
                Some("PersistentVolumeClaim") => claims.iter().any(|c| c == name),
                _ => false,
            }
        })
        .map(|e| {
            let st = &e["status"];
            let message = st["conditions"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| c["status"] == "False")
                .filter_map(|c| {
                    c["message"]
                        .as_str()
                        .filter(|m| !m.is_empty())
                        .or_else(|| c["reason"].as_str())
                })
                .next()
                .unwrap_or("");
            json!({
                "name": e["metadata"]["name"],
                "source": e["spec"]["source"]["name"],
                "created": e["metadata"]["creationTimestamp"],
                "phase": st["phase"].as_str().unwrap_or("Pending"),
                "expires": st["ttlExpirationTime"],
                "message": message,
                "internal": links_of(&st["links"]["internal"]),
                "external": links_of(&st["links"]["external"]),
                // Public CA certificate of the in-cluster links.
                "ca": st["links"]["internal"]["cert"],
            })
        })
        .collect();
    out.sort_by(|a, b| b["created"].as_str().cmp(&a["created"].as_str()));
    out
}

fn links_of(link: &Value) -> Vec<Value> {
    link["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|v| {
            v["formats"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |f| json!({"volume": v["name"], "format": f["format"], "url": f["url"]}))
        })
        .collect()
}

async fn vm_storage(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<ContextQuery>,
) -> Result<Json<Value>, AppError> {
    reader(&actor)?;
    ensure_safe_name(&ns, "namespace")?;
    ensure_safe_name(&name, "name")?;
    let ctx = q.context.as_deref();
    let vm = get_json(&["virtualmachines.kubevirt.io", &name, "-n", &ns], ctx).await?;
    let (pvcs, classes, exports) = tokio::join!(
        async { get_json(&["persistentvolumeclaims", "-n", &ns], ctx).await },
        async { get_json(&["storageclasses"], ctx).await },
        async { get_json(&[EXPORT, "-n", &ns], ctx).await },
    );
    let pvcs = pvcs?;
    let classes = classes.unwrap_or_default();
    let used = claims_of(&vm);
    let disks: Vec<Value> = used
        .iter()
        .map(|(volume, claim)| {
            let p = items(&pvcs)
                .find(|p| p["metadata"]["name"] == claim.as_str())
                .cloned()
                .unwrap_or_default();
            let sc = p["spec"]["storageClassName"].clone();
            let expandable = items(&classes)
                .any(|c| c["metadata"]["name"] == sc && c["allowVolumeExpansion"] == true);
            let requested = &p["spec"]["resources"]["requests"]["storage"];
            let capacity = &p["status"]["capacity"]["storage"];
            // The volume is still growing while it holds less than was asked for.
            let resizing =
                requested.as_str().and_then(quantity) > capacity.as_str().and_then(quantity);
            json!({"volume": volume, "claim": claim, "storageClass": sc, "expandable": expandable,
                "requested": requested, "capacity": capacity, "resizing": resizing})
        })
        .collect();
    let dump = &vm["status"]["memoryDumpRequest"];
    let mut claims: Vec<String> = used.into_iter().map(|(_, c)| c).collect();
    if let Some(c) = dump["claimName"].as_str() {
        claims.push(c.to_string());
    }
    let (exports, export_error) = match exports {
        Ok(l) => (exports_of(&l, &name, &claims), None),
        Err(e) => (Vec::new(), Some(e.to_string())),
    };
    Ok(Json(json!({
        "disks": disks,
        "exports": exports,
        "exportError": export_error,
        "memoryDump": if dump.is_null() { Value::Null } else {
            json!({"claim": dump["claimName"], "phase": dump["phase"], "message": dump["message"], "file": dump["fileName"]})
        },
    })))
}

#[derive(Debug, Deserialize)]
struct StorageAction {
    /// `expand`, `export`, `delete_export`, `memory_dump` or `remove_memory_dump`.
    action: String,
    /// PVC to expand, or to export on its own.
    #[serde(default)]
    claim: Option<String>,
    #[serde(default)]
    size: Option<String>,
    /// Export to delete.
    #[serde(default)]
    export: Option<String>,
    #[serde(default)]
    context: Option<String>,
}

/// Room for the guest's memory plus KubeVirt's and the filesystem's overhead.
fn dump_size_mi(guest_memory: &str) -> Option<u128> {
    let mi = quantity(guest_memory)?.div_ceil(1 << 20);
    Some(mi + mi / 10 + 512)
}

async fn vm_storage_action(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Json(body): Json<StorageAction>,
) -> Result<Json<Value>, AppError> {
    writer(&actor)?;
    ensure_safe_name(&ns, "namespace")?;
    ensure_safe_name(&name, "name")?;
    let ctx = body.context.as_deref();
    let claim = body.claim.as_deref().filter(|c| !c.is_empty());
    if let Some(c) = claim {
        ensure_safe_name(c, "claim")?;
    }
    let vm = get_json(&["virtualmachines.kubevirt.io", &name, "-n", &ns], ctx).await?;
    let used = claims_of(&vm);
    let dump_claim = vm["status"]["memoryDumpRequest"]["claimName"].as_str();
    // A claim has to belong to this VM.
    let own = |c: &str| used.iter().any(|(_, u)| u == c) || dump_claim == Some(c);
    if claim.is_some_and(|c| !own(c)) {
        return Err(invalid("that claim is not a disk of this VM"));
    }
    match body.action.as_str() {
        "expand" => {
            let claim = claim.ok_or_else(|| invalid("claim is required"))?;
            let size = disk_size(body.size.as_deref().unwrap_or(""))?;
            let pvc = get_json(&["persistentvolumeclaims", claim, "-n", &ns], ctx).await?;
            let now = pvc["spec"]["resources"]["requests"]["storage"]
                .as_str()
                .unwrap_or("");
            if quantity(&size) <= quantity(now) {
                return Err(invalid(format!(
                    "the new size must be larger than {now}; a disk cannot shrink"
                )));
            }
            let patch = json!({"spec": {"resources": {"requests": {"storage": size}}}}).to_string();
            kubectl(
                &[
                    "patch",
                    "persistentvolumeclaims",
                    claim,
                    "-n",
                    &ns,
                    "--type=merge",
                    "-p",
                    &patch,
                ],
                None,
                ctx,
            )
            .await?;
        }
        "export" => {
            let source = match claim {
                Some(c) => json!({"apiGroup": "", "kind": "PersistentVolumeClaim", "name": c}),
                None => json!({"apiGroup": "kubevirt.io", "kind": "VirtualMachine", "name": name}),
            };
            create(
                json!({"apiVersion": "export.kubevirt.io/v1", "kind": "VirtualMachineExport",
                "metadata": {"name": stamped(&format!("{name}-export")), "namespace": ns},
                "spec": {"source": source, "ttlDuration": "2h"}}),
                ctx,
            )
            .await?;
        }
        "delete_export" => {
            let export = body.export.as_deref().unwrap_or("");
            ensure_safe_name(export, "export")?;
            kubectl(
                &["delete", EXPORT, export, "-n", &ns, "--wait=false"],
                None,
                ctx,
            )
            .await?;
        }
        "memory_dump" => {
            if dump_claim.is_some() {
                return Err(invalid("remove the current memory dump first"));
            }
            let vmi = get_json(
                &["virtualmachineinstances.kubevirt.io", &name, "-n", &ns],
                ctx,
            )
            .await?;
            let domain = &vmi["spec"]["domain"];
            let memory = domain["memory"]["guest"]
                .as_str()
                .or_else(|| domain["resources"]["requests"]["memory"].as_str())
                .and_then(dump_size_mi)
                .ok_or_else(|| {
                    LibvirtError::Operation("could not read the VM's memory size".into())
                })?;
            let pvc = stamped(&format!("{name}-memory"));
            let mut spec = json!({"accessModes": ["ReadWriteOnce"], "volumeMode": "Filesystem",
                "resources": {"requests": {"storage": format!("{memory}Mi")}}});
            // Same storage class as the VM's first disk, else the cluster default.
            if let Some((_, first)) = used.first() {
                let p = get_json(&["persistentvolumeclaims", first, "-n", &ns], ctx).await?;
                if let Some(sc) = p["spec"]["storageClassName"].as_str() {
                    spec["storageClassName"] = json!(sc);
                }
            }
            create(json!({"apiVersion": "v1", "kind": "PersistentVolumeClaim",
                "metadata": {"name": pvc, "namespace": ns, "labels": {DUMP_LABEL: "true"}}, "spec": spec}), ctx).await?;
            let path = format!("{SUB}/{ns}/virtualmachines/{name}/memorydump");
            let req = json!({"claimName": pvc}).to_string();
            if let Err(e) = kubectl(&["replace", "--raw", &path, "-f", "-"], Some(&req), ctx).await
            {
                let _ = kubectl(
                    &[
                        "delete",
                        "persistentvolumeclaims",
                        &pvc,
                        "-n",
                        &ns,
                        "--wait=false",
                    ],
                    None,
                    ctx,
                )
                .await;
                return Err(e.into());
            }
        }
        "remove_memory_dump" => {
            let pvc = dump_claim
                .ok_or_else(|| invalid("there is no memory dump"))?
                .to_string();
            ensure_safe_name(&pvc, "claim")?;
            let path = format!("{SUB}/{ns}/virtualmachines/{name}/removememorydump");
            kubectl(&["replace", "--raw", &path, "-f", "-"], Some("{}"), ctx).await?;
            // The claim holds the guest's RAM. Delete it if Machina made it.
            let selector = format!("{DUMP_LABEL}=true");
            let ours =
                get_json(&["persistentvolumeclaims", "-n", &ns, "-l", &selector], ctx).await?;
            if items(&ours).any(|p| p["metadata"]["name"] == pvc.as_str()) {
                kubectl(
                    &[
                        "delete",
                        "persistentvolumeclaims",
                        &pvc,
                        "-n",
                        &ns,
                        "--wait=false",
                    ],
                    None,
                    ctx,
                )
                .await?;
            }
        }
        other => return Err(invalid(format!("unknown action \"{other}\""))),
    }
    Ok(Json(json!({"ok": true, "action": body.action})))
}

/// The token that downloads an export. Writers only, never cached, never logged.
async fn export_token(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<ContextQuery>,
) -> Result<impl IntoResponse, AppError> {
    writer(&actor)?;
    ensure_safe_name(&ns, "namespace")?;
    ensure_safe_name(&name, "name")?;
    let ctx = q.context.as_deref();
    let export = get_json(&[EXPORT, &name, "-n", &ns], ctx).await?;
    let secret = export["status"]["tokenSecretRef"]
        .as_str()
        .ok_or_else(|| invalid("the export has no token yet"))?;
    ensure_safe_name(secret, "secret")?;
    let data = get_json(&["secrets", secret, "-n", &ns], ctx).await?;
    let token = data["data"]["token"]
        .as_str()
        .and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok())
        .and_then(|b| String::from_utf8(b).ok())
        .ok_or_else(|| LibvirtError::Operation("the export token could not be read".into()))?;
    tracing::info!(
        "kubevirt export token shown to {} for {ns}/{name}",
        actor.username
    );
    Ok((
        [(CACHE_CONTROL, "no-store")],
        Json(json!({"token": token, "header": "x-kubevirt-export-token"})),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(source: &str) -> ImportBody {
        ImportBody {
            namespace: "n".into(),
            name: "d".into(),
            source: source.into(),
            url: None,
            source_namespace: None,
            source_name: None,
            size: Some("1Gi".into()),
            storage_class: None,
            context: None,
        }
    }

    #[test]
    fn urls_and_images_are_validated() {
        assert!(http_url("https://example.com/a.img?sig=1").is_ok());
        for bad in [
            "file:///etc/passwd",
            "ftp://x/a",
            "-o",
            "https://",
            "http://u:p@host/a",
            "http://h/a b",
            "docker://x/y",
        ] {
            assert!(http_url(bad).is_err(), "{bad}");
        }
        assert_eq!(
            registry_url("quay.io/a/b:1").ok().unwrap(),
            "docker://quay.io/a/b:1"
        );
        assert_eq!(
            registry_url("docker://quay.io/a/b@sha256:ab").ok().unwrap(),
            "docker://quay.io/a/b@sha256:ab"
        );
        for bad in ["", "oci-archive:///tmp/x", "-x", "u:p@quay.io/a", "a b"] {
            assert!(registry_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn sizes() {
        assert!(disk_size("10Gi").is_ok());
        for bad in ["", "Gi", "0Gi", "1.5Gi", "10", "10G", "-1Gi"] {
            assert!(disk_size(bad).is_err(), "{bad}");
        }
        assert!(quantity("1Gi") > quantity("1G"));
        assert_eq!(dump_size_mi("1Gi"), Some(1024 + 102 + 512));
    }

    #[test]
    fn import_manifests() {
        let mut b = body("pvc");
        b.source_name = Some("golden".into());
        b.size = None;
        let m = import_manifest(&b).ok().unwrap();
        assert_eq!(
            m["spec"]["source"]["pvc"],
            json!({"name": "golden", "namespace": "n"})
        );
        assert!(m["spec"]["storage"].get("resources").is_none());
        assert_eq!(m["spec"]["storage"]["volumeMode"], "Filesystem");
        let mut b = body("http");
        b.url = Some("http://h/a.img".into());
        b.size = None;
        assert!(import_manifest(&b).is_err());
    }

    #[test]
    fn listed_source_hides_the_query_string() {
        let dv = json!({"spec": {"source": {"http": {"url": "https://h/a.img?token=s3cret"}}}});
        assert_eq!(source_of(&dv), "https://h/a.img");
    }

    #[test]
    fn exports_belong_to_the_vm_or_its_claims() {
        let list = json!({"items": [
            {"metadata": {"name": "a"}, "spec": {"source": {"kind": "VirtualMachine", "name": "web"}},
             "status": {"links": {"internal": {"volumes": [{"name": "root", "formats": [{"format": "gzip", "url": "https://x"}]}]}}}},
            {"metadata": {"name": "b"}, "spec": {"source": {"kind": "PersistentVolumeClaim", "name": "web-disk"}}},
            {"metadata": {"name": "c"}, "spec": {"source": {"kind": "VirtualMachine", "name": "db"}}}]});
        let out = exports_of(&list, "web", &["web-disk".into()]);
        assert_eq!(out.len(), 2);
        let a = out.iter().find(|e| e["name"] == "a").unwrap();
        assert_eq!(a["internal"][0]["url"], "https://x");
    }

    #[test]
    fn claims_skip_the_memory_dump_volume() {
        let vm = json!({"spec": {"template": {"spec": {"volumes": [
            {"name": "root", "dataVolume": {"name": "web-disk"}},
            {"name": "cloud", "cloudInitNoCloud": {}},
            {"name": "dump", "memoryDump": {"claimName": "m"}, "persistentVolumeClaim": {"claimName": "m"}}]}}}});
        assert_eq!(
            claims_of(&vm),
            [("root".to_string(), "web-disk".to_string())]
        );
    }
}
