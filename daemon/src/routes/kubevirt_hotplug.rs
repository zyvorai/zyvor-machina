// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Changing a KubeVirt VM's hardware: disk and network hotplug, CPU and memory, instance type and
//! preference. Uses `kubectl` only, like `kubevirt_ops`.

use axum::extract::{Path, Query};
use axum::{Extension, Json};
use machina_core::LibvirtError;
use serde::Deserialize;
use serde_json::{json, Value};

use super::k8s::ensure_safe_name;
use super::kubevirt_ops::{guard, kubectl, ContextQuery};
use crate::auth::RequestActor;
use crate::error::AppError;

const SUB: &str = "/apis/subresources.kubevirt.io/v1/namespaces";
const VM: &str = "virtualmachines.kubevirt.io";
const NAD: &str = "network-attachment-definitions.k8s.cni.cncf.io";
const CLUSTER_TYPE: &str = "virtualmachineclusterinstancetype";
const NS_TYPE: &str = "virtualmachineinstancetype";
const CLUSTER_PREF: &str = "virtualmachineclusterpreference";
const NS_PREF: &str = "virtualmachinepreference";

#[derive(Debug, Default, Deserialize)]
pub(crate) struct HardwareBody {
    /// `add_disk`, `remove_disk`, `add_nic`, `remove_nic`, `set_cpu_memory`, `set_instancetype`.
    action: String,
    /// Disk or network interface name.
    #[serde(default)]
    device: Option<String>,
    /// Existing PVC to attach. Without it `add_disk` creates a blank DataVolume of `size_gib`.
    #[serde(default)]
    claim: Option<String>,
    #[serde(default)]
    size_gib: Option<u32>,
    #[serde(default)]
    storage_class: Option<String>,
    /// NetworkAttachmentDefinition for `add_nic`.
    #[serde(default)]
    network: Option<String>,
    #[serde(default)]
    sockets: Option<u32>,
    #[serde(default)]
    memory_mib: Option<u64>,
    /// `set_instancetype`: absent leaves it alone, `""` removes it.
    #[serde(default)]
    instancetype: Option<String>,
    #[serde(default)]
    instancetype_kind: Option<String>,
    #[serde(default)]
    preference: Option<String>,
    #[serde(default)]
    preference_kind: Option<String>,
    #[serde(default)]
    context: Option<String>,
}

fn invalid(msg: impl Into<String>) -> LibvirtError {
    LibvirtError::Invalid(msg.into())
}

fn required<'a>(value: &'a Option<String>, what: &str) -> Result<&'a str, LibvirtError> {
    let v = value.as_deref().map(str::trim).filter(|v| !v.is_empty()).ok_or_else(|| invalid(format!("{what} is required")))?;
    ensure_safe_name(v, what)?;
    Ok(v)
}

async fn get_json(args: &[&str], context: Option<&str>) -> Result<Value, LibvirtError> {
    let out = kubectl(args, None, context).await?;
    serde_json::from_str(&out).map_err(|e| LibvirtError::Operation(format!("kubectl returned invalid JSON: {e}")))
}

/// Object names in a list, or nothing when the list cannot be read.
async fn names(kind: &str, ns: Option<&str>, context: Option<&str>) -> Vec<String> {
    let mut args = vec!["get", kind, "-o", "json"];
    if let Some(ns) = ns {
        args.extend(["-n", ns]);
    }
    let list = get_json(&args, context).await.unwrap_or_default();
    list["items"].as_array().into_iter().flatten().filter_map(|i| i["metadata"]["name"].as_str().map(String::from)).collect()
}

async fn patch_vm(ns: &str, name: &str, patch: Value, context: Option<&str>) -> Result<(), LibvirtError> {
    kubectl(&["patch", VM, name, "-n", ns, "--type", "merge", "-p", &patch.to_string()], None, context).await.map(drop)
}

async fn volume_call(ns: &str, name: &str, verb: &str, body: Value, context: Option<&str>) -> Result<(), LibvirtError> {
    let path = format!("{SUB}/{ns}/virtualmachines/{name}/{verb}");
    kubectl(&["replace", "--raw", &path, "-f", "-"], Some(&body.to_string()), context).await.map(drop)
}

fn add_volume_body(disk: &str, claim: Option<&str>) -> Value {
    let source = match claim {
        Some(c) => json!({"persistentVolumeClaim": {"claimName": c, "hotpluggable": true}}),
        None => json!({"dataVolume": {"name": disk, "hotpluggable": true}}),
    };
    // Hotplugged disks go on the SCSI bus, which every guest with virtio drivers can rescan.
    json!({"name": disk, "disk": {"name": disk, "serial": disk, "disk": {"bus": "scsi"}}, "volumeSource": source})
}

fn blank_volume(ns: &str, name: &str, size_gib: u32, storage_class: Option<&str>) -> Value {
    let mut storage = json!({"resources": {"requests": {"storage": format!("{size_gib}Gi")}}});
    if let Some(sc) = storage_class {
        storage["storageClassName"] = json!(sc);
    }
    json!({"apiVersion": "cdi.kubevirt.io/v1beta1", "kind": "DataVolume",
        "metadata": {"name": name, "namespace": ns,
            "annotations": {"cdi.kubevirt.io/storage.bind.immediate.requested": "true"}},
        "spec": {"source": {"blank": {}}, "storage": storage}})
}

/// The VM's disks, with whether each can be detached while running.
fn disks_of(vm: &Value, vmi: &Value) -> Vec<Value> {
    vm["spec"]["template"]["spec"]["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            let (source, hotplug) = if let Some(p) = v.get("persistentVolumeClaim") {
                (format!("PVC {}", p["claimName"].as_str().unwrap_or("?")), p["hotpluggable"] == true)
            } else if let Some(d) = v.get("dataVolume") {
                (format!("DataVolume {}", d["name"].as_str().unwrap_or("?")), d["hotpluggable"] == true)
            } else {
                let kind = v.as_object().and_then(|o| o.keys().find(|k| *k != "name").cloned()).unwrap_or_default();
                (kind, false)
            };
            let phase = vmi["status"]["volumeStatus"]
                .as_array()
                .and_then(|s| s.iter().find(|s| s["name"] == v["name"]))
                .map(|s| s["phase"].clone())
                .unwrap_or(Value::Null);
            json!({"name": v["name"], "source": source, "hotplug": hotplug, "phase": phase})
        })
        .collect()
}

fn nics_of(vm: &Value) -> Vec<Value> {
    let spec = &vm["spec"]["template"]["spec"];
    spec["domain"]["devices"]["interfaces"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| {
            let net = spec["networks"].as_array().and_then(|n| n.iter().find(|n| n["name"] == i["name"]));
            let multus = net.and_then(|n| n["multus"]["networkName"].as_str());
            json!({"name": i["name"], "network": multus.unwrap_or("pod network"),
                "removable": multus.is_some() && i["state"] != "absent", "removing": i["state"] == "absent"})
        })
        .collect()
}

/// New interface and network lists for adding (`network` set) or removing `nic`.
fn nic_patch(vm: &Value, nic: &str, network: Option<&str>) -> Result<Value, LibvirtError> {
    let spec = &vm["spec"]["template"]["spec"];
    let mut interfaces = spec["domain"]["devices"]["interfaces"].as_array().cloned().unwrap_or_default();
    let mut networks = spec["networks"].as_array().cloned().unwrap_or_default();
    match network {
        Some(nad) => {
            if interfaces.iter().any(|i| i["name"] == nic) {
                return Err(invalid(format!("interface {nic} already exists")));
            }
            interfaces.push(json!({"name": nic, "bridge": {}}));
            networks.push(json!({"name": nic, "multus": {"networkName": nad}}));
        }
        None => {
            if !networks.iter().any(|n| n["name"] == nic && n.get("multus").is_some()) {
                return Err(invalid("only interfaces on an attached network can be removed"));
            }
            let i = interfaces.iter_mut().find(|i| i["name"] == nic).ok_or_else(|| invalid(format!("no interface {nic}")))?;
            i["state"] = json!("absent");
        }
    }
    // The resource version makes the patch fail if the VM changed since it was read.
    Ok(json!({"metadata": {"resourceVersion": vm["metadata"]["resourceVersion"]},
        "spec": {"template": {"spec": {"domain": {"devices": {"interfaces": interfaces}}, "networks": networks}}}}))
}

fn cpu_memory_patch(vm: &Value, sockets: Option<u32>, memory_mib: Option<u64>) -> Result<Value, LibvirtError> {
    if vm["spec"]["instancetype"].is_object() {
        return Err(invalid("this VM takes its CPU and memory from an instance type; change or remove that instead"));
    }
    let mut domain = serde_json::Map::new();
    if let Some(s) = sockets {
        if !(1..=512).contains(&s) {
            return Err(invalid("CPU sockets must be between 1 and 512"));
        }
        domain.insert("cpu".into(), json!({"sockets": s}));
    }
    if let Some(m) = memory_mib {
        if !(64..=4 * 1024 * 1024).contains(&m) {
            return Err(invalid("memory must be between 64 MiB and 4 TiB"));
        }
        domain.insert("memory".into(), json!({"guest": format!("{m}Mi")}));
    }
    if domain.is_empty() {
        return Err(invalid("give CPU sockets or memory"));
    }
    Ok(json!({"spec": {"template": {"spec": {"domain": domain}}}}))
}

/// `kind` must be one of the two allowed; defaults to the cluster-wide one.
fn matcher(name: &str, kind: Option<&str>, cluster: &str, namespaced: &str) -> Result<Value, LibvirtError> {
    ensure_safe_name(name, "name")?;
    let kind = kind.unwrap_or(cluster);
    if kind != cluster && kind != namespaced {
        return Err(invalid(format!("unknown kind {kind}")));
    }
    // Dropping the revision makes KubeVirt take the new object instead of the one it saved.
    Ok(json!({"name": name, "kind": kind, "revisionName": null, "inferFromVolume": null}))
}

async fn set_instancetype(ns: &str, name: &str, vm: &Value, b: &HardwareBody) -> Result<(), LibvirtError> {
    let ctx = b.context.as_deref();
    let mut spec = serde_json::Map::new();
    match b.instancetype.as_deref().map(str::trim) {
        None => {}
        Some("") => {
            let old = &vm["spec"]["instancetype"];
            let Some(old_name) = old["name"].as_str() else { return Err(invalid("this VM has no instance type")) };
            // The VM needs its own CPU and memory again, so copy them from the type being removed.
            let kind = old["kind"].as_str().unwrap_or(CLUSTER_TYPE);
            let it = get_json(&["get", kind, old_name, "-n", ns, "-o", "json"], ctx).await?;
            spec.insert("instancetype".into(), Value::Null);
            spec.insert("template".into(), json!({"spec": {"domain": {
                "cpu": {"sockets": it["spec"]["cpu"]["guest"], "cores": 1, "threads": 1},
                "memory": {"guest": it["spec"]["memory"]["guest"]}}}}));
        }
        Some(new) => {
            spec.insert("instancetype".into(), matcher(new, b.instancetype_kind.as_deref(), CLUSTER_TYPE, NS_TYPE)?);
            // KubeVirt refuses a VM that sets these next to an instance type.
            spec.insert("template".into(), json!({"spec": {"domain": {"cpu": null, "memory": null, "resources": null}}}));
        }
    }
    match b.preference.as_deref().map(str::trim) {
        None => {}
        Some("") => {
            spec.insert("preference".into(), Value::Null);
        }
        Some(p) => {
            spec.insert("preference".into(), matcher(p, b.preference_kind.as_deref(), CLUSTER_PREF, NS_PREF)?);
        }
    }
    if spec.is_empty() {
        return Err(invalid("give an instance type or a preference"));
    }
    patch_vm(ns, name, json!({"spec": spec}), ctx).await
}

async fn apply(ns: &str, name: &str, b: &HardwareBody) -> Result<(), LibvirtError> {
    let ctx = b.context.as_deref();
    let vm = get_json(&["get", VM, name, "-n", ns, "-o", "json"], ctx).await?;
    match b.action.as_str() {
        "add_disk" => {
            let claim = match b.claim.as_deref().map(str::trim).filter(|c| !c.is_empty()) {
                Some(_) => Some(required(&b.claim, "PVC")?),
                None => None,
            };
            let disk = match b.device.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
                Some(_) => required(&b.device, "disk name")?,
                None => claim.ok_or_else(|| invalid("disk name is required"))?,
            };
            if disks_of(&vm, &Value::Null).iter().any(|d| d["name"] == disk) {
                return Err(invalid(format!("disk {disk} already exists")));
            }
            if claim.is_none() {
                let size = b.size_gib.filter(|s| (1..=65536).contains(s)).ok_or_else(|| invalid("size must be between 1 and 65536 GiB"))?;
                let sc = match b.storage_class.as_deref().filter(|s| !s.is_empty()) {
                    Some(_) => Some(required(&b.storage_class, "storage class")?),
                    None => None,
                };
                let dv = blank_volume(ns, disk, size, sc);
                kubectl(&["create", "-f", "-"], Some(&dv.to_string()), ctx).await?;
            }
            let res = volume_call(ns, name, "addvolume", add_volume_body(disk, claim), ctx).await;
            if res.is_err() && claim.is_none() {
                // Do not leave behind the empty volume we just made.
                let _ = kubectl(&["delete", "datavolumes.cdi.kubevirt.io", disk, "-n", ns, "--wait=false"], None, ctx).await;
            }
            res
        }
        "remove_disk" => {
            let disk = required(&b.device, "disk name")?;
            if !disks_of(&vm, &Value::Null).iter().any(|d| d["name"] == disk && d["hotplug"] == true) {
                return Err(invalid("only disks added while running can be detached"));
            }
            volume_call(ns, name, "removevolume", json!({"name": disk}), ctx).await
        }
        "add_nic" => {
            let nic = required(&b.device, "interface name")?;
            // `namespace/name` is allowed for a network from another namespace.
            let nad = b.network.as_deref().map(str::trim).filter(|n| !n.is_empty()).ok_or_else(|| invalid("network is required"))?;
            for part in nad.splitn(2, '/') {
                ensure_safe_name(part, "network")?;
            }
            // A VM accepts a network that does not exist and then fails to start, so look first.
            let (nad_ns, nad_name) = nad.split_once('/').unwrap_or((ns, nad));
            kubectl(&["get", NAD, nad_name, "-n", nad_ns, "-o", "name"], None, ctx).await?;
            patch_vm(ns, name, nic_patch(&vm, nic, Some(nad))?, ctx).await
        }
        "remove_nic" => {
            let nic = required(&b.device, "interface name")?;
            patch_vm(ns, name, nic_patch(&vm, nic, None)?, ctx).await
        }
        "set_cpu_memory" => patch_vm(ns, name, cpu_memory_patch(&vm, b.sockets, b.memory_mib)?, ctx).await,
        "set_instancetype" => set_instancetype(ns, name, &vm, b).await,
        other => Err(invalid(format!("unknown action \"{other}\""))),
    }
}

async fn read_hardware(ns: &str, name: &str, ctx: Option<&str>) -> Result<Value, LibvirtError> {
    let vm = get_json(&["get", VM, name, "-n", ns, "-o", "json"], ctx).await?;
    let nads = get_json(&["get", NAD, "-n", ns, "-o", "json"], ctx).await;
    let vmi_args = ["get", "virtualmachineinstances.kubevirt.io", name, "-n", ns, "-o", "json"];
    let (vmi, pvcs, classes, cluster_types, types, cluster_prefs, prefs) = tokio::join!(
        get_json(&vmi_args, ctx),
        names("persistentvolumeclaims", Some(ns), ctx),
        names("storageclasses", None, ctx),
        names(CLUSTER_TYPE, None, ctx),
        names(NS_TYPE, Some(ns), ctx),
        names(CLUSTER_PREF, None, ctx),
        names(NS_PREF, Some(ns), ctx),
    );
    let vmi = vmi.unwrap_or_default();
    let dom = &vm["spec"]["template"]["spec"]["domain"];
    // The VM's own settings, which the guest may not have yet (see `waiting`). With an instance type
    // the VM has none, so take them from the running instance.
    let own = if vm["spec"]["instancetype"].is_object() { &vmi["spec"]["domain"] } else { dom };
    let cpu = &own["cpu"];
    let memory = &own["memory"]["guest"];
    let waiting: Vec<Value> = vm["status"]["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(vmi["status"]["conditions"].as_array().into_iter().flatten())
        .filter(|c| {
            let t = c["type"].as_str().unwrap_or("");
            c["status"] == "True" && matches!(t, "RestartRequired" | "HotVCPUChange" | "HotMemoryChange" | "MigrationRequired")
        })
        .map(|c| json!({"type": c["type"], "message": c["message"]}))
        .collect();
    let choice = |cluster: Vec<String>, ck: &str, local: Vec<String>, lk: &str| -> Vec<Value> {
        cluster.into_iter().map(|n| json!({"name": n, "kind": ck})).chain(local.into_iter().map(|n| json!({"name": n, "kind": lk}))).collect()
    };
    let networks = nads.as_ref().ok().and_then(|l| l["items"].as_array().cloned()).unwrap_or_default();
    // PVCs this VM already uses, and CDI's temporary ones, are not offered.
    let used: Vec<&str> = vm["spec"]["template"]["spec"]["volumes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["persistentVolumeClaim"]["claimName"].as_str().or_else(|| v["dataVolume"]["name"].as_str()))
        .collect();
    let claims: Vec<String> = pvcs.into_iter().filter(|c| !c.starts_with("prime-") && !used.contains(&c.as_str())).collect();
    Ok(json!({
        "running": vmi["status"]["phase"] == "Running",
        "disks": disks_of(&vm, &vmi),
        "claims": claims,
        "storageClasses": classes,
        "nics": nics_of(&vm),
        "nicHotplug": nads.is_ok(),
        "networks": networks.iter().filter_map(|n| n["metadata"]["name"].as_str()).collect::<Vec<_>>(),
        "sockets": cpu["sockets"].as_u64().unwrap_or(1),
        "cores": cpu["cores"].as_u64().unwrap_or(1),
        "threads": cpu["threads"].as_u64().unwrap_or(1),
        "memory": memory,
        "waiting": waiting,
        "instancetype": vm["spec"]["instancetype"]["name"],
        "preference": vm["spec"]["preference"]["name"],
        "instancetypes": choice(cluster_types, CLUSTER_TYPE, types, NS_TYPE),
        "preferences": choice(cluster_prefs, CLUSTER_PREF, prefs, NS_PREF),
    }))
}

pub(crate) async fn kubevirt_vm_hardware(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Query(q): Query<ContextQuery>,
) -> Result<Json<Value>, AppError> {
    guard(&actor, &ns, &name)?;
    Ok(Json(read_hardware(&ns, &name, q.context.as_deref()).await?))
}

pub(crate) async fn kubevirt_vm_hardware_change(
    Extension(actor): Extension<RequestActor>,
    Path((ns, name)): Path<(String, String)>,
    Json(body): Json<HardwareBody>,
) -> Result<Json<Value>, AppError> {
    guard(&actor, &ns, &name)?;
    if !actor.role.can_write() {
        return Err(LibvirtError::Forbidden("Changing a KubeVirt VM requires the operator or admin role.".into()).into());
    }
    apply(&ns, &name, &body).await?;
    Ok(Json(json!({"ok": true, "action": body.action, "namespace": ns, "name": name})))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vm() -> Value {
        json!({"metadata": {"resourceVersion": "7"}, "spec": {"template": {"spec": {
            "domain": {"devices": {"interfaces": [{"name": "default", "masquerade": {}}]}},
            "networks": [{"name": "default", "pod": {}}],
            "volumes": [{"name": "root", "containerDisk": {}},
                {"name": "data", "persistentVolumeClaim": {"claimName": "c1", "hotpluggable": true}}]}}}})
    }

    #[test]
    fn only_hotplugged_disks_are_detachable() {
        let d = disks_of(&vm(), &json!({"status": {"volumeStatus": [{"name": "data", "phase": "Ready"}]}}));
        assert_eq!((d[0]["hotplug"] == true, d[0]["source"].as_str()), (false, Some("containerDisk")));
        assert_eq!((d[1]["hotplug"] == true, d[1]["phase"].as_str()), (true, Some("Ready")));
    }

    #[test]
    fn add_volume_picks_the_source() {
        assert_eq!(add_volume_body("d", Some("c"))["volumeSource"]["persistentVolumeClaim"]["claimName"], "c");
        assert_eq!(add_volume_body("d", None)["volumeSource"]["dataVolume"]["hotpluggable"], true);
    }

    #[test]
    fn nic_add_and_remove() {
        let added = nic_patch(&vm(), "net1", Some("lan")).unwrap();
        assert_eq!(added["spec"]["template"]["spec"]["networks"][1]["multus"]["networkName"], "lan");
        assert_eq!(added["metadata"]["resourceVersion"], "7");
        // The pod network stays.
        assert!(nic_patch(&vm(), "default", None).is_err());
        let mut with = vm();
        with["spec"]["template"]["spec"] = json!({"domain": {"devices": {"interfaces": [{"name": "net1", "bridge": {}}]}},
            "networks": [{"name": "net1", "multus": {"networkName": "lan"}}]});
        let removed = nic_patch(&with, "net1", None).unwrap();
        assert_eq!(removed["spec"]["template"]["spec"]["domain"]["devices"]["interfaces"][0]["state"], "absent");
    }

    #[test]
    fn cpu_memory_is_checked() {
        assert_eq!(cpu_memory_patch(&vm(), Some(2), Some(2048)).unwrap()["spec"]["template"]["spec"]["domain"]["memory"]["guest"], "2048Mi");
        assert!(cpu_memory_patch(&vm(), Some(0), None).is_err());
        assert!(cpu_memory_patch(&vm(), None, None).is_err());
        assert!(cpu_memory_patch(&json!({"spec": {"instancetype": {"name": "u1"}}}), Some(2), None).is_err());
    }

    #[test]
    fn instance_type_kind_is_restricted() {
        assert!(matcher("u1", Some("secret"), CLUSTER_TYPE, NS_TYPE).is_err());
        assert_eq!(matcher("u1", None, CLUSTER_TYPE, NS_TYPE).unwrap()["kind"], CLUSTER_TYPE);
    }

    /// Runs one change against a real cluster:
    /// `KV_NS=.. KV_VM=.. KV_BODY='{"action":..}' cargo test -p machina-daemon kubevirt_live -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "needs a cluster"]
    async fn kubevirt_live() {
        let env = |k: &str| std::env::var(k).unwrap_or_default();
        let (ns, vm) = (env("KV_NS"), env("KV_VM"));
        let body = env("KV_BODY");
        if !body.is_empty() {
            let body: HardwareBody = serde_json::from_str(&body).unwrap();
            println!("RESULT {:?}", apply(&ns, &vm, &body).await);
        }
        let mut h = read_hardware(&ns, &vm, None).await.unwrap();
        for k in ["instancetypes", "preferences"] {
            h[k] = json!(h[k].as_array().map(Vec::len));
        }
        println!("HARDWARE {h}");
    }
}
