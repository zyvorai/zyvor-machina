// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Minimal serde mirrors of the `fluxvm-api` wire types. Every field is
//! defaulted and unknown fields are ignored so FluxVM schema additions never
//! break listing.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{DiskInfo, InterfaceInfo, VmDetails, VmInfo, VmMetrics};

pub const BACKEND_NAME: &str = "fluxvm";

/// Label FluxVM puts on an adopt-mode migration receiver until it is adopted.
/// Such a record shares its name with the source VM, so name lookups skip it.
pub const MIGRATING_FROM_LABEL: &str = "fluxvm.dev/migrating-from";
pub const LIVE_VCPUS_LABEL: &str = "fluxvm.dev/live-vcpus";
pub const LIVE_MEMORY_LABEL: &str = "fluxvm.dev/live-memory-mib";

/// FluxVM hypervisors accepted in `CreateVmRequest.backend` (kebab-case on the wire).
pub const FLUXVM_HYPERVISORS: &[&str] =
    &["auto", "qemu", "cloud-hypervisor", "firecracker", "flux-vm"];

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FluxRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub backend: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub disk: String,
    #[serde(default)]
    pub tap_name: Option<String>,
    #[serde(default)]
    pub guest_ip: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub request: FluxRequestView,
    #[serde(default)]
    pub labels: std::collections::BTreeMap<String, String>,
}

impl FluxRecord {
    /// An adopt-mode migration receiver that has not been adopted yet.
    pub fn is_incoming_migration(&self) -> bool {
        self.labels.contains_key(MIGRATING_FROM_LABEL)
    }

    /// vCPUs including hot-adds since the last start.
    pub fn live_vcpus(&self) -> u32 {
        self.labels
            .get(LIVE_VCPUS_LABEL)
            .and_then(|v| v.parse().ok())
            .unwrap_or(self.request.vcpus)
    }

    /// Memory (MiB) including hot-adds since the last start.
    pub fn live_memory_mib(&self) -> u64 {
        self.labels
            .get(LIVE_MEMORY_LABEL)
            .and_then(|v| v.parse().ok())
            .unwrap_or(self.request.memory_mib)
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FluxRequestView {
    #[serde(default)]
    pub vcpus: u32,
    #[serde(default)]
    pub memory_mib: u64,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub network: Value,
    #[serde(default)]
    pub data_disks: Vec<Value>,
    #[serde(default)]
    pub storage: String,
    #[serde(default)]
    pub agent: Option<Value>,
    #[serde(default)]
    pub cdroms: Vec<FluxCdrom>,
}

/// A CD-ROM drive; an empty `path` is a drive whose medium was ejected.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct FluxCdrom {
    pub name: String,
    #[serde(default)]
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FluxList {
    #[serde(default)]
    pub items: Vec<FluxRecord>,
}

/// Body for `POST /v1/vms`. Only the fields Machina exposes; FluxVM defaults the rest.
#[derive(Debug, Clone, Serialize)]
pub struct FluxCreate {
    pub name: String,
    pub backend: String,
    pub image: String,
    pub vcpus: u32,
    pub memory_mib: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk_size_gib: Option<u64>,
    pub network: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_init: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initrd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kernel_args: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent: Option<Value>,
    /// `shared` for an in-place disk; omitted = FluxVM's per-VM clone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cdroms: Vec<FluxCdrom>,
    /// Emulated TPM 2.0 (`swtpm`); QEMU. Windows 11 needs this with Secure Boot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tpm: Option<bool>,
    /// UEFI Secure Boot; QEMU (needs host OVMF with SB keys).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secure_boot: Option<bool>,
    /// Per-VM firmware image path (OVMF). Empty = FluxVM host default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,
    /// Add a virtio balloon (QEMU). `true` → default balloon options.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balloon: Option<Value>,
}

/// One entry of `GET /v1/vms/{id}/snapshots`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FluxSnapshot {
    pub tag: String,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub size_bytes: u64,
}

impl FluxSnapshot {
    pub fn to_snapshot_info(&self, vm_name: &str) -> crate::SnapshotInfo {
        crate::SnapshotInfo {
            name: self.tag.clone(),
            vm_name: vm_name.to_string(),
            creation_time: self
                .created_at
                .as_deref()
                .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                .map(|t| t.timestamp())
                .unwrap_or(0),
            state: "fluxvm".into(),
            description: format!("{} bytes", self.size_bytes),
            parent: String::new(),
            is_current: false,
        }
    }
}

/// `POST /v1/migration/receivers` response (the fields Machina uses).
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FluxReceiver {
    pub id: String,
    pub uri: String,
    pub token: String,
    #[serde(default)]
    pub source_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct FluxMetrics {
    #[serde(default)]
    pub cpu_usage_percent: f64,
    #[serde(default)]
    pub memory_usage_bytes: u64,
    #[serde(default)]
    pub disk_read_bytes: u64,
    #[serde(default)]
    pub disk_write_bytes: u64,
}

impl FluxMetrics {
    /// Map onto Machina's per-VM metrics shape. FluxVM reports lifetime-average
    /// CPU % rather than cumulative CPU time, so `cpu_time_ns` stays 0.
    pub fn to_vm_metrics(&self, rec: &FluxRecord) -> VmMetrics {
        let total = rec.live_memory_mib();
        let used = self.memory_usage_bytes / (1024 * 1024);
        let state = map_status(&rec.status);
        VmMetrics {
            name: rec.name.clone(),
            running: state == "running",
            state,
            cpu_time_ns: 0,
            vcpus: rec.request.vcpus,
            memory_total_mb: total,
            memory_used_mb: used,
            memory_pct: if total > 0 {
                (used as f64 / total as f64 * 100.0).min(100.0)
            } else {
                0.0
            },
            disk_rd_bytes: self.disk_read_bytes,
            disk_wr_bytes: self.disk_write_bytes,
            disk_rd_ops: 0,
            disk_wr_ops: 0,
            net_rx_bytes: 0,
            net_tx_bytes: 0,
            vcpus_detail: Vec::new(),
            disks: Vec::new(),
            nets: Vec::new(),
            cgroup: None,
            libvirt_connection: None,
        }
    }
}

/// FluxVM `VmStatus` (lowercase) → the libvirt state strings the UI already understands.
pub fn map_status(status: &str) -> String {
    match status {
        "running" => "running",
        "paused" => "paused",
        "stopped" => "shutoff",
        "creating" => "creating",
        "failed" => "crashed",
        "" => "no state",
        other => other,
    }
    .to_string()
}

fn vcpus(r: &FluxRecord) -> u32 {
    r.live_vcpus()
}

impl FluxRecord {
    pub fn to_vm_info(&self) -> VmInfo {
        let guest_ips: Vec<String> = self.guest_ip.iter().cloned().collect();
        VmInfo {
            name: self.name.clone(),
            state: map_status(&self.status),
            vcpus: vcpus(self),
            memory_mb: self.live_memory_mib(),
            libvirt_connection: None,
            guest_ip: self.guest_ip.clone(),
            guest_ips,
            backend: Some(BACKEND_NAME.to_string()),
            fluxvm_backend: Some(self.backend.clone()).filter(|b| !b.is_empty()),
        }
    }

    pub fn to_vm_details(&self) -> VmDetails {
        let mut disks = Vec::new();
        if !self.disk.is_empty() {
            disks.push(DiskInfo {
                device: "disk".into(),
                source: self.disk.clone(),
                driver: if self.disk.ends_with(".qcow2") {
                    "qcow2".into()
                } else {
                    "raw".into()
                },
                target: "vda".into(),
                bus: "virtio".into(),
                cache: String::new(),
                readonly: false,
                shareable: false,
                capacity_bytes: None,
                allocation_bytes: None,
                physical_bytes: None,
            });
        }
        for (i, d) in self.request.data_disks.iter().enumerate() {
            let name = d
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("data")
                .to_string();
            let path = d
                .get("path")
                .or_else(|| d.get("file"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let size_gib = d.get("size_gib").and_then(Value::as_u64);
            disks.push(DiskInfo {
                device: "disk".into(),
                source: path,
                driver: "qcow2".into(),
                target: if name.is_empty() {
                    format!("vd{}", (b'b' + i as u8) as char)
                } else {
                    name
                },
                bus: "virtio".into(),
                cache: String::new(),
                readonly: false,
                shareable: false,
                capacity_bytes: size_gib.map(|g| g.saturating_mul(1024 * 1024 * 1024)),
                allocation_bytes: None,
                physical_bytes: None,
            });
        }
        for cd in &self.request.cdroms {
            disks.push(DiskInfo {
                device: "cdrom".into(),
                source: cd.path.clone(),
                driver: "raw".into(),
                target: cd.name.clone(),
                bus: "sata".into(),
                cache: String::new(),
                readonly: true,
                shareable: false,
                capacity_bytes: None,
                allocation_bytes: None,
                physical_bytes: None,
            });
        }
        let mode = self
            .request
            .network
            .get("mode")
            .and_then(Value::as_str)
            .unwrap_or("none")
            .to_string();
        let mut interfaces = Vec::new();
        if mode != "none" {
            let net = &self.request.network;
            let tap = self.tap_name.as_deref().unwrap_or("tap");
            let source = if let Some(outer) = net.pointer("/direct/outer").and_then(Value::as_str) {
                format!("direct {outer} → {tap} (eBPF)")
            } else if net.get("netns").and_then(Value::as_bool) == Some(true) {
                format!("netns {tap} (eBPF)")
            } else if let Some(bridge) = net.get("bridge").and_then(Value::as_str) {
                format!("{bridge} · {tap}")
            } else {
                mode.clone()
            };
            interfaces.push(InterfaceInfo {
                mac_address: self
                    .request
                    .network
                    .get("mac")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                source,
                model: "virtio".into(),
                ip: self.guest_ip.clone(),
            });
        }
        if let Some(extra) = self.request.network.get("extra").and_then(Value::as_array) {
            for nic in extra {
                let tap = nic.get("tap_name").and_then(Value::as_str).unwrap_or("tap");
                let bridge = nic
                    .get("bridge")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                interfaces.push(InterfaceInfo {
                    mac_address: nic
                        .get("mac")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string(),
                    source: if bridge.is_empty() {
                        format!("direct · {tap}")
                    } else {
                        format!("{bridge} · {tap}")
                    },
                    model: "virtio".into(),
                    ip: None,
                });
            }
        }
        VmDetails {
            name: self.name.clone(),
            uuid: self.id.clone(),
            state: map_status(&self.status),
            vcpus: vcpus(self),
            memory_mb: self.live_memory_mib(),
            os_type: "hvm".into(),
            arch: std::env::consts::ARCH.into(),
            autostart: false,
            persistent: true,
            interfaces,
            disks,
            filesystems: Vec::new(),
            libvirt_connection: None,
            guest_ip: self.guest_ip.clone(),
            backend: Some(BACKEND_NAME.to_string()),
            fluxvm_backend: Some(self.backend.clone()).filter(|b| !b.is_empty()),
        }
    }
}

/// Body of `POST /v1/vms/{id}/resources` (cgroup v2 limits). Only the fields that are
/// set are sent, and FluxVM leaves every other control as it is: an omitted field is
/// "unchanged", never "reset".
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct ResourcePatch {
    /// CPU quota as a percentage of one core (150 = 1.5 cores).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu_quota_percent: Option<u64>,
    /// Memory limit in bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_max_bytes: Option<u64>,
    /// I/O weight, 1-10000 (cgroup default 100).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub io_weight: Option<u32>,
    /// Maximum number of PIDs in the VM's cgroup.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pids_max: Option<u64>,
    /// Host cores to pin the VM to, in `cpuset.cpus` syntax: `0-3`, `0,2,4`, `0-1,4-5`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpuset_cpus: Option<String>,
}

impl ResourcePatch {
    /// The body `fluxvm-api` expects: same fields, but `cpuset_cpus` as a list of CPU ids
    /// (it answers 422 to the `"0-3"` text the CLI takes).
    pub fn to_wire(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or(Value::Null);
        if let (Some(obj), Some(list)) = (
            v.as_object_mut(),
            self.cpuset_cpus.as_deref().and_then(cpuset_list),
        ) {
            obj.insert("cpuset_cpus".into(), Value::from(list));
        }
        v
    }

    /// Reject an empty patch and values FluxVM would refuse, with a message that says
    /// what to change, before anything is sent.
    pub fn validate(&self) -> Result<(), String> {
        if self.cpu_quota_percent.is_none()
            && self.memory_max_bytes.is_none()
            && self.io_weight.is_none()
            && self.pids_max.is_none()
            && self.cpuset_cpus.is_none()
        {
            return Err("set at least one limit".into());
        }
        if self.cpu_quota_percent == Some(0) {
            return Err("cpu_quota_percent must be at least 1".into());
        }
        if let Some(m) = self.memory_max_bytes {
            // FluxVM accepts any value, and a limit below what the guest uses makes the
            // kernel kill the VM (a 1-byte limit stopped a running VM in testing).
            if m < MIN_MEMORY_LIMIT_BYTES {
                return Err("memory_max_bytes must be at least 64 MiB".into());
            }
        }
        if self.pids_max == Some(0) {
            return Err("pids_max must be at least 1".into());
        }
        if let Some(w) = self.io_weight {
            if !(1..=10_000).contains(&w) {
                return Err("io_weight must be between 1 and 10000".into());
            }
        }
        if let Some(c) = &self.cpuset_cpus {
            if !valid_cpuset(c) {
                return Err("cpuset_cpus must look like 0-3, 0,2,4 or 0-1,4-5".into());
            }
        }
        Ok(())
    }
}

/// Smallest memory limit Machina will send (see `ResourcePatch::validate`).
pub const MIN_MEMORY_LIMIT_BYTES: u64 = 64 * 1024 * 1024;

/// Highest host CPU id accepted in a pinning list (keeps a typo like `0-4000000000` from
/// expanding into a huge list).
const MAX_CPU_ID: u32 = 4095;

/// Expand `cpuset.cpus` list syntax (`0-3`, `0,2,4`, `0-1,4-5`) into sorted, unique CPU ids.
/// `None` when the text is not valid list syntax.
pub fn cpuset_list(s: &str) -> Option<Vec<u32>> {
    if s.is_empty() {
        return None;
    }
    let mut out = Vec::new();
    for part in s.split(',') {
        let (a, b) = match part.split_once('-') {
            None => {
                let n = parse_cpu_id(part)?;
                (n, n)
            }
            Some((a, b)) => (parse_cpu_id(a)?, parse_cpu_id(b)?),
        };
        if a > b {
            return None;
        }
        out.extend(a..=b);
    }
    out.sort_unstable();
    out.dedup();
    Some(out)
}

fn parse_cpu_id(s: &str) -> Option<u32> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok().filter(|n| *n <= MAX_CPU_ID)
}

fn valid_cpuset(s: &str) -> bool {
    cpuset_list(s).is_some()
}

#[cfg(test)]
mod tests {
    #[test]
    fn resource_patch_rejects_empty_and_bad_values() {
        assert!(ResourcePatch::default().validate().is_err());
        let ok = ResourcePatch {
            cpu_quota_percent: Some(150),
            ..Default::default()
        };
        assert!(ok.validate().is_ok());
        for bad in [
            ResourcePatch {
                cpu_quota_percent: Some(0),
                ..Default::default()
            },
            ResourcePatch {
                memory_max_bytes: Some(0),
                ..Default::default()
            },
            ResourcePatch {
                memory_max_bytes: Some(1),
                ..Default::default()
            },
            ResourcePatch {
                memory_max_bytes: Some(MIN_MEMORY_LIMIT_BYTES - 1),
                ..Default::default()
            },
            ResourcePatch {
                pids_max: Some(0),
                ..Default::default()
            },
            ResourcePatch {
                io_weight: Some(0),
                ..Default::default()
            },
            ResourcePatch {
                io_weight: Some(10_001),
                ..Default::default()
            },
        ] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
        assert!(ResourcePatch {
            io_weight: Some(10_000),
            ..Default::default()
        }
        .validate()
        .is_ok());
        assert!(ResourcePatch {
            memory_max_bytes: Some(MIN_MEMORY_LIMIT_BYTES),
            ..Default::default()
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn cpuset_syntax_matches_the_kernel_list_format() {
        for good in ["0", "0-3", "0,2,4", "0-1,4-5"] {
            assert!(valid_cpuset(good), "{good}");
        }
        for bad in [
            "",
            "-1",
            "3-1",
            "a",
            "0,",
            ",0",
            "0-",
            "0 1",
            "1-2-3",
            "4096",
            "0-4000000000",
        ] {
            assert!(!valid_cpuset(bad), "{bad}");
        }
    }

    #[test]
    fn resource_patch_sends_only_the_fields_that_are_set() {
        let v = ResourcePatch {
            pids_max: Some(200),
            ..Default::default()
        }
        .to_wire();
        assert_eq!(v, serde_json::json!({ "pids_max": 200 }));
    }

    #[test]
    fn cpuset_goes_to_fluxvm_as_a_list_of_ids() {
        assert_eq!(cpuset_list("0-1,4-5"), Some(vec![0, 1, 4, 5]));
        assert_eq!(cpuset_list("2,0,2"), Some(vec![0, 2]));
        let v = ResourcePatch {
            cpuset_cpus: Some("0-3".into()),
            cpu_quota_percent: Some(100),
            ..Default::default()
        }
        .to_wire();
        assert_eq!(
            v,
            serde_json::json!({ "cpu_quota_percent": 100, "cpuset_cpus": [0, 1, 2, 3] })
        );
    }

    use super::*;
    use serde_json::json;

    fn sample() -> FluxRecord {
        serde_json::from_value(json!({
            "id": "5f0c1c3e-8a52-4a59-9d7c-0d6f1a1b2c3d",
            "name": "edge-1",
            "backend": "cloud-hypervisor",
            "status": "running",
            "pid": 1234,
            "disk": "/var/lib/fluxvm/vms/x/disk.qcow2",
            "tap_name": "fvtap0",
            "guest_ip": "10.0.0.5",
            "some_future_field": {"nested": true},
            "request": {
                "name": "edge-1",
                "backend": "cloud-hypervisor",
                "image": "/images/ubuntu.qcow2",
                "vcpus": 2,
                "memory_mib": 2048,
                "network": {"mode": "tap", "bridge": "vmbr0", "mac": "52:54:00:aa:bb:cc"}
            }
        }))
        .unwrap()
    }

    #[test]
    fn cdroms_show_as_readonly_cdrom_disks() {
        let mut rec = sample();
        rec.request.cdroms = vec![
            FluxCdrom {
                name: "install".into(),
                path: "/iso/win11.iso".into(),
            },
            FluxCdrom {
                name: "cd2".into(),
                path: String::new(),
            },
        ];
        let d = rec.to_vm_details();
        let cds: Vec<_> = d.disks.iter().filter(|x| x.device == "cdrom").collect();
        assert_eq!(cds.len(), 2);
        assert_eq!(
            (cds[0].target.as_str(), cds[0].source.as_str()),
            ("install", "/iso/win11.iso")
        );
        assert!(cds[0].readonly);
        assert_eq!(
            (cds[1].target.as_str(), cds[1].source.as_str()),
            ("cd2", "")
        );
    }

    #[test]
    fn status_maps_to_libvirt_strings() {
        assert_eq!(map_status("running"), "running");
        assert_eq!(map_status("paused"), "paused");
        assert_eq!(map_status("stopped"), "shutoff");
        assert_eq!(map_status("failed"), "crashed");
        assert_eq!(map_status("creating"), "creating");
    }

    #[test]
    fn record_maps_to_vm_info() {
        let info = sample().to_vm_info();
        assert_eq!(info.name, "edge-1");
        assert_eq!(info.state, "running");
        assert_eq!(info.vcpus, 2);
        assert_eq!(info.memory_mb, 2048);
        assert_eq!(info.backend.as_deref(), Some("fluxvm"));
        assert_eq!(info.fluxvm_backend.as_deref(), Some("cloud-hypervisor"));
        assert_eq!(info.guest_ips, vec!["10.0.0.5".to_string()]);
    }

    #[test]
    fn record_maps_to_vm_details() {
        let d = sample().to_vm_details();
        assert_eq!(d.uuid, "5f0c1c3e-8a52-4a59-9d7c-0d6f1a1b2c3d");
        assert_eq!(d.disks.len(), 1);
        assert_eq!(d.disks[0].driver, "qcow2");
        assert_eq!(d.interfaces.len(), 1);
        assert_eq!(d.interfaces[0].source, "vmbr0 · fvtap0");
        assert_eq!(d.interfaces[0].mac_address, "52:54:00:aa:bb:cc");
    }

    #[test]
    fn metrics_map_memory_pct() {
        let m = FluxMetrics {
            cpu_usage_percent: 12.5,
            memory_usage_bytes: 1024 * 1024 * 1024,
            disk_read_bytes: 7,
            disk_write_bytes: 9,
        };
        let vm = m.to_vm_metrics(&sample());
        assert!(vm.running);
        assert_eq!(vm.memory_used_mb, 1024);
        assert!((vm.memory_pct - 50.0).abs() < 1e-9);
        assert_eq!(vm.disk_wr_bytes, 9);
    }

    #[test]
    fn migration_receivers_are_flagged_by_label() {
        let mut r = sample();
        assert!(!r.is_incoming_migration());
        r.labels
            .insert(MIGRATING_FROM_LABEL.into(), "5f0c1c3e".into());
        assert!(r.is_incoming_migration());
        let parsed: FluxRecord = serde_json::from_value(json!({
            "id": "x", "name": "y",
            "labels": {"fluxvm.dev/migrating-from": "src"}
        }))
        .unwrap();
        assert!(parsed.is_incoming_migration());
    }

    #[test]
    fn hot_added_size_and_nics_show_up() {
        let mut r = sample();
        r.labels.insert(LIVE_VCPUS_LABEL.into(), "4".into());
        r.labels.insert(LIVE_MEMORY_LABEL.into(), "3072".into());
        r.request.network["extra"] =
            json!([{"bridge": "virbr0", "mac": "52:54:00:00:00:02", "tap_name": "fvx1"}]);
        let info = r.to_vm_info();
        assert_eq!((info.vcpus, info.memory_mb), (4, 3072));
        let d = r.to_vm_details();
        assert_eq!(d.interfaces.len(), 2);
        assert_eq!(d.interfaces[1].source, "virbr0 · fvx1");
        assert_eq!(d.interfaces[1].mac_address, "52:54:00:00:00:02");
    }

    #[test]
    fn minimal_record_parses() {
        let r: FluxRecord =
            serde_json::from_value(json!({"id": "x", "name": "y", "status": "stopped"})).unwrap();
        let info = r.to_vm_info();
        assert_eq!(info.state, "shutoff");
        assert_eq!(info.fluxvm_backend, None);
        assert!(r.to_vm_details().interfaces.is_empty());
    }
}
