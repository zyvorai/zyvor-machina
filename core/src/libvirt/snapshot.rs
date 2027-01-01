// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use serde::{Deserialize, Serialize};
use tracing::warn;
use virt::connect::Connect;
use virt::domain::Domain;
use virt::domain_snapshot::DomainSnapshot;
use virt::sys;

use super::domain::lookup_domain;
use super::storage;
use crate::state::SnapshotInfo;
use crate::state::{CreateSnapshotRequest, SnapshotDiskSpec};
use crate::xml;
use crate::LibvirtError;

pub fn list_snapshots(conn: &Connect, vm_name: &str) -> Result<Vec<SnapshotInfo>, LibvirtError> {
    let domain = lookup_domain(conn, vm_name)?;

    let snaps = domain
        .list_all_snapshots(0)
        .map_err(LibvirtError::map_op("Failed to list snapshots"))?;

    let current = DomainSnapshot::current(&domain, 0)
        .ok()
        .and_then(|s| s.get_name().ok());

    let mut result = Vec::new();
    for snap in snaps {
        let name = snap
            .get_name()
            .map_err(LibvirtError::map_op("Failed to get snapshot name"))?;

        let xml_str = match snap.get_xml_desc(0) {
            Ok(x) => x,
            Err(e) => {
                warn!("Failed to get XML for snapshot '{}': {}", name, e);
                String::new()
            }
        };

        let creation_time = xml::extract_simple_text(&xml_str, "creationTime")
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(0);

        let state =
            xml::extract_simple_text(&xml_str, "state").unwrap_or_else(crate::unknown_string);
        let description = xml::extract_simple_text(&xml_str, "description").unwrap_or_default();

        let parent = extract_parent_name(&xml_str).unwrap_or_default();

        let is_current = current.as_deref() == Some(name.as_str());

        result.push(SnapshotInfo {
            name,
            vm_name: vm_name.to_string(),
            creation_time,
            state,
            description,
            parent,
            is_current,
        });
    }

    Ok(result)
}

pub fn list_all_snapshots(conn: &Connect) -> Result<Vec<SnapshotInfo>, LibvirtError> {
    let domains = conn
        .list_all_domains(0)
        .map_err(LibvirtError::map_op("Failed to list domains"))?;

    let mut all_snaps = Vec::new();
    for domain in domains {
        let name = domain.get_name().unwrap_or_default();
        match list_snapshots(conn, &name) {
            Ok(snaps) => all_snaps.extend(snaps),
            Err(e) => warn!("Failed to list snapshots for VM '{}': {}", name, e),
        }
    }

    Ok(all_snaps)
}

fn parse_domain_disks_for_snapshot(xml_str: &str) -> Vec<(String, Option<String>, Option<String>)> {
    // Returns (target_dev, source_file, source_dev) for device='disk'
    let mut out = Vec::new();
    for block in crate::xml::split_blocks(xml_str, "disk") {
        let device = crate::xml::extract_attr(&block, "disk", "device").unwrap_or_default();
        if device != "disk" {
            continue;
        }
        let target = crate::xml::extract_attr(&block, "target", "dev").unwrap_or_default();
        if target.is_empty() {
            continue;
        }
        let file = crate::xml::extract_attr(&block, "source", "file");
        let dev = crate::xml::extract_attr(&block, "source", "dev");
        out.push((target, file, dev));
    }
    out
}

/// Target names of the CD and floppy drives.
fn media_targets(xml_str: &str) -> Vec<String> {
    crate::xml::split_blocks(xml_str, "disk")
        .iter()
        .filter(|block| {
            matches!(
                crate::xml::extract_attr(block, "disk", "device").as_deref(),
                Some("cdrom" | "floppy")
            )
        })
        .filter_map(|block| crate::xml::extract_attr(block, "target", "dev"))
        .filter(|target| !target.is_empty())
        .collect()
}

/// Whether a running guest's external snapshot can be merged. libvirt 9.9 block-commits the
/// disks, but with stacked CD overlays and more than one snapshot QEMU was denied a layer and
/// crashed, so that combination still needs the VM off.
fn live_merge_is_safe(libvirt: u32, snapshots: usize, layered_media: bool) -> bool {
    libvirt >= 9_009_000 && (snapshots == 1 || !layered_media)
}

fn deletes_external_live(conn: &Connect, domain: &Domain) -> bool {
    let xml = domain.get_xml_desc(0).unwrap_or_default();
    live_merge_is_safe(
        conn.get_lib_version().unwrap_or(0),
        domain.list_all_snapshots(0).map_or(0, |s| s.len()),
        super::delete_files::has_layered_media(&xml),
    )
}

fn normalize_mode(s: &str) -> String {
    s.trim().to_ascii_lowercase()
}

fn default_storage_mode(conn: &Connect) -> String {
    // Cockpit uses external snapshots when libvirt >= 9.9.0.
    match conn.get_lib_version() {
        Ok(v) if v >= 9_009_000 => "external".into(),
        _ => "internal".into(),
    }
}

fn validate_snapshot_file_output(conn: &Connect, path: &str) -> Result<(), LibvirtError> {
    if path.trim().is_empty() {
        return Ok(());
    }
    storage::assert_new_disk_output_parent_allowed(conn, path)?;
    Ok(())
}

fn join_dir_file(dir: &str, file: &str) -> String {
    let d = dir.trim_end_matches('/');
    format!("{d}/{file}")
}

fn safe_name_component(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect()
}

pub(crate) fn guest_fs_freeze(domain: &Domain) -> Result<i32, LibvirtError> {
    let ret = unsafe { sys::virDomainFSFreeze(domain.as_ptr(), std::ptr::null_mut(), 0, 0) };
    if ret < 0 {
        return Err(LibvirtError::Internal("guest fs freeze failed".into()));
    }
    Ok(ret)
}

fn guest_fs_thaw(domain: &Domain) {
    let _ = unsafe { sys::virDomainFSThaw(domain.as_ptr(), std::ptr::null_mut(), 0, 0) };
}

/// RAII guard that thaws the guest filesystems on drop unless disarmed. This pairs a
/// `guest_fs_freeze` with a guaranteed thaw on EVERY exit path — including the many
/// `?` early returns between freeze and snapshot creation. Without it, a failed
/// snapshot (bad path, validation error, unsupported storage) left the guest's
/// filesystems frozen indefinitely, stalling all guest I/O until a manual
/// `virsh domfsthaw`.
pub(crate) struct ThawGuard<'a> {
    pub(crate) domain: &'a Domain,
    pub(crate) armed: bool,
}

impl Drop for ThawGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            guest_fs_thaw(self.domain);
        }
    }
}

pub fn create_snapshot(
    conn: &Connect,
    vm_name: &str,
    req: &CreateSnapshotRequest,
) -> Result<(), LibvirtError> {
    if req.name.trim().is_empty() {
        return Err(LibvirtError::Invalid("snapshot name is required".into()));
    }
    let pre = super::cpu_memory::snapshot_precheck(conn, vm_name, req)?;
    if pre.blocked {
        return Err(LibvirtError::Operation(pre.message));
    }
    let domain = lookup_domain(conn, vm_name)?;
    let is_active = domain.is_active().unwrap_or(false);
    // Armed only if the freeze actually succeeded; drops (thaws) on every return path.
    let mut thaw_guard = ThawGuard {
        domain: &domain,
        armed: false,
    };
    if req.quiesce && is_active {
        match guest_fs_freeze(&domain) {
            Ok(n) if n >= 0 => thaw_guard.armed = true,
            Ok(_) => warn!("guest fs freeze returned unexpected count for '{vm_name}'"),
            Err(e) => warn!("guest fs freeze skipped for '{vm_name}': {e}"),
        }
    }
    let dom_xml = domain.get_xml_desc(0).unwrap_or_default();
    let dom_disks = parse_domain_disks_for_snapshot(&dom_xml);

    let disk_only = req.disk_only;
    let storage_mode = {
        let m = normalize_mode(&req.storage_mode);
        if m.is_empty() || m == "auto" {
            default_storage_mode(conn)
        } else {
            m
        }
    };
    if storage_mode != "external" && storage_mode != "internal" {
        return Err(LibvirtError::Invalid(
            "storage_mode must be 'auto', 'external', or 'internal'".into(),
        ));
    }

    let mut flags: u32 = 0;
    if disk_only {
        flags |= sys::VIR_DOMAIN_SNAPSHOT_CREATE_DISK_ONLY;
    }
    if req.atomic {
        flags |= sys::VIR_DOMAIN_SNAPSHOT_CREATE_ATOMIC;
    }
    if req.reuse_external {
        flags |= sys::VIR_DOMAIN_SNAPSHOT_CREATE_REUSE_EXT;
    }

    // Memory settings (only meaningful when not disk-only)
    let mut memory_xml = String::new();
    if disk_only {
        memory_xml.push_str("\n  <memory snapshot='no'/>");
    } else {
        if !is_active {
            // Offline snapshots cannot include VM memory state.
            memory_xml.push_str("\n  <memory snapshot='no'/>");
        } else {
            let mm = normalize_mode(&req.memory_snapshot);
            let mm = if mm.is_empty() {
                // Cockpit-style: match storage mode
                storage_mode.clone()
            } else {
                mm
            };
            if mm != "internal" && mm != "external" {
                return Err(LibvirtError::Invalid(
                    "memory_snapshot must be 'internal' or 'external' (or empty for default)"
                        .into(),
                ));
            }
            if mm == "external" {
                let mut mem_file = req.memory_file.trim().to_string();
                if mem_file.is_empty() {
                    // Default under primary VM disk dir (pool target)
                    let base = super::storage::primary_vm_disk_base_dir(conn)
                        .unwrap_or_else(|| "/var/lib/libvirt/images".to_string());
                    let dir = if !req.external_memory_dir.trim().is_empty() {
                        req.external_memory_dir.trim().to_string()
                    } else {
                        base
                    };
                    let f = format!(
                        "{}-{}-mem.save",
                        safe_name_component(vm_name),
                        safe_name_component(req.name.trim())
                    );
                    mem_file = join_dir_file(&dir, &f);
                }
                validate_snapshot_file_output(conn, &mem_file)?;
                memory_xml.push_str(&format!(
                    "\n  <memory snapshot='external' file='{}'/>",
                    crate::xml::escape(&mem_file)
                ));
            } else {
                memory_xml.push_str("\n  <memory snapshot='internal'/>");
            }
        }
    }

    // Disk specs
    let mut disk_specs: Vec<SnapshotDiskSpec> = req.disks.clone();
    // Normalize empty snapshot strings to default by storage_mode
    for d in &mut disk_specs {
        if d.snapshot.trim().is_empty() {
            d.snapshot = storage_mode.clone();
        }
    }

    let mut disks_xml = String::new();
    if !disk_specs.is_empty() || storage_mode == "external" || disk_only {
        let mut lines: Vec<String> = Vec::new();
        // Build desired map: name -> spec
        let mut map: std::collections::HashMap<String, SnapshotDiskSpec> =
            std::collections::HashMap::new();
        for d in disk_specs {
            map.insert(d.name.trim().to_string(), d);
        }
        // For each domain disk, decide snapshot mode
        for (target, src_file, src_dev) in dom_disks.iter() {
            let spec = map.get(target);
            let mode = spec
                .map(|s| normalize_mode(&s.snapshot))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| storage_mode.clone());

            let mode = if mode == "yes" {
                "external".to_string()
            } else {
                mode
            };
            if mode != "no" && mode != "external" && mode != "internal" && mode != "manual" {
                return Err(LibvirtError::Invalid(format!(
                    "invalid disk snapshot mode for {target}: {mode} (use no|external|internal|manual)"
                )));
            }

            if mode == "no" {
                lines.push(format!(
                    "    <disk name='{}' snapshot='no'/>",
                    crate::xml::escape(target)
                ));
                continue;
            }

            if mode == "internal" && storage_mode == "internal" {
                // A network-backed disk (src_file and src_dev both absent —
                // e.g. `<source protocol='rbd' .../>`) has no qcow2 file for a
                // libvirt-internal snapshot to live in; Ceph has its own,
                // different native snapshot mechanism. Refuse cleanly instead
                // of letting libvirt fail with an opaque error deep in QEMU.
                if src_file.is_none() && src_dev.is_none() {
                    return Err(LibvirtError::Invalid(format!(
                        "disk '{target}' is network-backed (e.g. Ceph/RBD) — internal \
                         qcow2-style snapshots aren't supported for it; use the storage \
                         backend's own snapshot mechanism instead"
                    )));
                }
                lines.push(format!(
                    "    <disk name='{}' snapshot='internal'/>",
                    crate::xml::escape(target)
                ));
                continue;
            }

            if mode == "manual" {
                lines.push(format!(
                    "    <disk name='{}' snapshot='manual'/>",
                    crate::xml::escape(target)
                ));
                continue;
            }

            // external
            let mut file = spec.map(|s| s.file.trim().to_string()).unwrap_or_default();
            let driver = spec
                .and_then(|s| {
                    let t = s.driver.trim();
                    if t.is_empty() {
                        None
                    } else {
                        Some(t.to_string())
                    }
                })
                .unwrap_or_else(|| "qcow2".to_string());

            if file.is_empty() && !req.external_disk_dir.trim().is_empty() {
                let f = format!(
                    "{}-{}-{}.qcow2",
                    safe_name_component(vm_name),
                    safe_name_component(req.name.trim()),
                    safe_name_component(target)
                );
                file = join_dir_file(req.external_disk_dir.trim(), &f);
            }

            if file.is_empty() {
                // For file-backed disks libvirt can auto-generate; for block disks it cannot.
                if src_file.is_none() && src_dev.is_some() {
                    return Err(LibvirtError::Invalid(format!(
                        "disk '{target}' is a block device; external snapshots require an explicit file path"
                    )));
                }
                // Neither file= nor dev= present — this is a network-backed
                // source (e.g. `<source protocol='rbd' .../>`), not a plain
                // file disk. Omitting <source> here would let libvirt try to
                // auto-generate a snapshot target the same way it does for a
                // real file disk, which fails with a confusing, unrelated
                // libvirt/QEMU-level error instead of an actionable one.
                if src_file.is_none() && src_dev.is_none() {
                    return Err(LibvirtError::Invalid(format!(
                        "disk '{target}' is network-backed (e.g. Ceph/RBD); external \
                         snapshots require an explicit file path here too"
                    )));
                }
                // omit <source> to let libvirt generate
                lines.push(format!(
                    "    <disk name='{}' snapshot='external'><driver type='{}'/></disk>",
                    crate::xml::escape(target),
                    crate::xml::escape(&driver),
                ));
            } else {
                validate_snapshot_file_output(conn, &file)?;
                lines.push(format!(
                    "    <disk name='{}' snapshot='external'>\n      <driver type='{}'/>\n      <source file='{}'/>\n    </disk>",
                    crate::xml::escape(target),
                    crate::xml::escape(&driver),
                    crate::xml::escape(&file),
                ));
            }
        }
        // CD and floppy images are not the guest's data. Left to libvirt's default, the
        // cloud-init CD gets an overlay of its own that a revert then leaves behind.
        for target in media_targets(&dom_xml) {
            if !map.contains_key(&target) {
                lines.push(format!(
                    "    <disk name='{}' snapshot='no'/>",
                    crate::xml::escape(&target)
                ));
            }
        }
        if !lines.is_empty() {
            disks_xml.push_str("\n  <disks>\n");
            disks_xml.push_str(&lines.join("\n"));
            disks_xml.push_str("\n  </disks>");
        }
    }

    let xml_str = format!(
        r#"<domainsnapshot>
  <name>{}</name>
  <description>{}</description>{}{} 
</domainsnapshot>"#,
        crate::xml::escape(req.name.trim()),
        crate::xml::escape(req.description.trim()),
        memory_xml,
        disks_xml,
    );

    DomainSnapshot::create_xml(&domain, &xml_str, flags)
        .map_err(LibvirtError::map_op("Failed to create snapshot"))?;
    // Success path: `thaw_guard` thaws on drop at function exit (same as every error
    // path), so no explicit thaw is needed here.
    Ok(())
}

pub fn delete_snapshot(conn: &Connect, vm_name: &str, snap_name: &str) -> Result<(), LibvirtError> {
    let domain = lookup_domain(conn, vm_name)?;

    let snap = DomainSnapshot::lookup_by_name(&domain, snap_name, 0)
        .map_err(|e| LibvirtError::NotFound(format!("Snapshot '{snap_name}' not found: {e}")))?;

    let flags: u32 = 0;
    // libvirt block-commits a running guest's overlay into its base, where that is safe.
    if domain.is_active().unwrap_or(false) && !deletes_external_live(conn, &domain) {
        let xml = snap.get_xml_desc(0).unwrap_or_default();
        let looks_external =
            xml.contains("snapshot='external'") || xml.contains("snapshot=\"external\"");
        if looks_external {
            // On a running guest the only option libvirt allows is METADATA_ONLY, which
            // drops tracking but leaves the overlay qcow2 files unmerged on disk — a
            // silent space leak and on-disk/reported chain divergence. Refuse and steer
            // the caller to stop the VM so the delete can actually merge the overlay.
            return Err(LibvirtError::Invalid(format!(
                "Cannot delete external snapshot '{snap_name}' while VM '{vm_name}' is \
                 running: it cannot be merged safely while the guest runs. Stop the VM and retry."
            )));
        }
    }

    // Merging writes into the files under the snapshot, which linked clones may be built on.
    super::delete_files::refuse_if_backing_others(
        conn,
        &domain,
        vm_name,
        "delete a snapshot of",
        true,
    )?;

    snap.delete(flags)
        .map_err(LibvirtError::map_op("Failed to delete snapshot"))?;

    Ok(())
}

pub fn revert_snapshot(conn: &Connect, vm_name: &str, snap_name: &str) -> Result<(), LibvirtError> {
    let domain = lookup_domain(conn, vm_name)?;

    let snap = DomainSnapshot::lookup_by_name(&domain, snap_name, 0)
        .map_err(|e| LibvirtError::NotFound(format!("Snapshot '{snap_name}' not found: {e}")))?;

    super::delete_files::refuse_if_backing_others(conn, &domain, vm_name, "revert", false)?;

    snap.revert(0)
        .map_err(LibvirtError::map_op("Failed to revert snapshot"))?;

    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotActionPrecheck {
    pub ok: bool,
    pub blocked: bool,
    pub message: String,
    pub vm_running: bool,
    pub external_snapshot: bool,
    pub has_vfio_hostdev: bool,
}

pub fn snapshot_action_precheck(
    conn: &Connect,
    vm_name: &str,
    snap_name: &str,
    action: &str,
) -> Result<SnapshotActionPrecheck, LibvirtError> {
    let domain = lookup_domain(conn, vm_name)?;
    let running = domain.is_active().unwrap_or(false);
    let active_xml = domain.get_xml_desc(0).unwrap_or_default();
    let vfio = super::cpu_memory::has_vfio_hostdev(&active_xml);

    let snap = DomainSnapshot::lookup_by_name(&domain, snap_name, 0)
        .map_err(|e| LibvirtError::NotFound(format!("Snapshot '{snap_name}' not found: {e}")))?;
    let snap_xml = snap.get_xml_desc(0).unwrap_or_default();
    let external =
        snap_xml.contains("snapshot='external'") || snap_xml.contains("snapshot=\"external\"");

    let snapshot_state = xml::extract_simple_text(&snap_xml, "state").unwrap_or_default();
    let action = action.trim().to_ascii_lowercase();
    let (ok, blocked, message) = snapshot_action_verdict(
        &action,
        running,
        external,
        vfio,
        &snapshot_state,
        deletes_external_live(conn, &domain),
    )?;

    Ok(SnapshotActionPrecheck {
        ok,
        blocked,
        message,
        vm_running: running,
        external_snapshot: external,
        has_vfio_hostdev: vfio,
    })
}

/// What the UI is told before a snapshot delete, revert or clone: `(ok, blocked, message)`.
///
/// The delete rule matches `delete_snapshot`, which refuses an external snapshot on a running
/// guest, so the answer here must not promise that it will work. A revert to a snapshot without
/// memory leaves the guest powered off.
fn snapshot_action_verdict(
    action: &str,
    running: bool,
    external: bool,
    vfio: bool,
    snapshot_state: &str,
    live_delete: bool,
) -> Result<(bool, bool, String), LibvirtError> {
    Ok(match action {
        "delete" => {
            if running && external && !live_delete {
                (
                    false,
                    true,
                    "This VM is running and this snapshot cannot be merged safely while it runs. Shut the VM down first, then delete the snapshot."
                        .into(),
                )
            } else if running && vfio {
                (
                    false,
                    true,
                    "Deleting snapshots of running VMs with VFIO devices is not supported.".into(),
                )
            } else {
                (true, false, String::new())
            }
        }
        "revert" => {
            let keeps_memory = matches!(snapshot_state, "running" | "paused");
            if running && vfio {
                (
                    false,
                    true,
                    "Reverting snapshots while VFIO passthrough devices are attached is not supported on a running guest."
                        .into(),
                )
            } else if running && !keeps_memory {
                (
                    true,
                    false,
                    "This snapshot has no memory state, so the revert powers the VM off. A VM the controller keeps running is started again automatically a moment later; otherwise start it yourself. Unsaved data in the guest is lost."
                        .into(),
                )
            } else if running {
                (
                    true,
                    false,
                    "Reverting a running guest may briefly pause I/O — ensure the guest is quiesced or shut off for safest results."
                        .into(),
                )
            } else {
                (true, false, String::new())
            }
        }
        "clone" => {
            if running {
                (
                    true,
                    false,
                    "Cloning from a snapshot of a running guest copies disk state at snapshot time; the new VM starts from that point-in-time image."
                        .into(),
                )
            } else {
                (true, false, String::new())
            }
        }
        other => {
            return Err(LibvirtError::Invalid(format!(
                "unknown snapshot action precheck: {other}"
            )));
        }
    })
}

fn extract_parent_name(xml_str: &str) -> Option<String> {
    let blocks = xml::split_blocks(xml_str, "parent");
    blocks
        .first()
        .and_then(|block| xml::extract_simple_text(block, "name"))
}

#[cfg(test)]
mod verdict_tests {
    use super::snapshot_action_verdict;

    #[test]
    fn a_running_vm_can_delete_an_external_snapshot_when_libvirt_merges_live() {
        assert_eq!(
            snapshot_action_verdict("delete", true, true, false, "disk-snapshot", true).unwrap(),
            (true, false, String::new())
        );
    }

    #[test]
    fn delete_of_an_external_snapshot_on_a_running_vm_is_blocked() {
        let (ok, blocked, message) =
            snapshot_action_verdict("delete", true, true, false, "disk-snapshot", false).unwrap();
        assert!(!ok && blocked);
        assert!(message.contains("Shut the VM down first"));
    }

    #[test]
    fn delete_is_allowed_when_the_vm_is_off_or_the_snapshot_is_internal() {
        assert_eq!(
            snapshot_action_verdict("delete", false, true, false, "disk-snapshot", false).unwrap(),
            (true, false, String::new())
        );
        assert_eq!(
            snapshot_action_verdict("delete", true, false, false, "running", false).unwrap(),
            (true, false, String::new())
        );
    }

    #[test]
    fn revert_of_a_disk_only_snapshot_on_a_running_vm_warns_about_the_power_off() {
        let (ok, blocked, message) =
            snapshot_action_verdict("revert", true, true, false, "disk-snapshot", false).unwrap();
        assert!(ok && !blocked);
        assert!(message.contains("powers the VM off"));
    }

    #[test]
    fn revert_to_a_snapshot_with_memory_only_mentions_the_io_pause() {
        let (_, _, message) =
            snapshot_action_verdict("revert", true, false, false, "running", false).unwrap();
        assert!(message.contains("briefly pause I/O"));
        assert!(!message.contains("powers the VM off"));
    }

    #[test]
    fn revert_of_a_stopped_vm_and_unknown_actions() {
        assert_eq!(
            snapshot_action_verdict("revert", false, true, false, "disk-snapshot", false).unwrap(),
            (true, false, String::new())
        );
        assert!(snapshot_action_verdict("explode", true, true, false, "", false).is_err());
    }
}

#[cfg(test)]
mod media_tests {
    #[test]
    fn a_live_merge_needs_a_single_snapshot_or_unlayered_media() {
        use super::live_merge_is_safe;
        assert!(live_merge_is_safe(12_000_000, 1, true));
        assert!(live_merge_is_safe(12_000_000, 3, false));
        assert!(!live_merge_is_safe(12_000_000, 2, true));
        assert!(!live_merge_is_safe(9_000_000, 1, false));
    }

    #[test]
    fn finds_the_cd_and_floppy_drives_only() {
        let xml = "<domain><devices>
          <disk type='file' device='disk'><target dev='vda'/></disk>
          <disk type='file' device='cdrom'><target dev='sda'/></disk>
          <disk type='file' device='floppy'><target dev='fda'/></disk>
        </devices></domain>";
        assert_eq!(super::media_targets(xml), ["sda", "fda"]);
    }
}
