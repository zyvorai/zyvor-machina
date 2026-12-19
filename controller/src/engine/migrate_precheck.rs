// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use serde::Serialize;
use crate::db::DbPool;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
pub struct MigrateCheck {
    pub name: String,
    pub passed: bool,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MigratePrecheckResult {
    pub ok: bool,
    pub checks: Vec<MigrateCheck>,
}

/// Where a host runs, for the cloud storage check.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudPlace {
    pub provider: String,
    pub region: String,
    pub zone: String,
}

impl CloudPlace {
    fn is_cloud(&self) -> bool {
        !self.provider.is_empty()
    }
}

/// Cloud instances share no disks: local NVMe belongs to one instance, and a network disk (EBS, Persistent Disk, managed
/// disk) attaches to one instance at a time, in one zone. So between two cloud hosts a migration only works if the disk
/// travels over the network (`copy_storage`) or already lives on storage both can reach (an Atlas volume). This turns
/// that into a clear verdict instead of a libvirt failure halfway through. `None` when neither host is a cloud host: the
/// existing behaviour is untouched.
pub fn cloud_storage_check(
    src: &CloudPlace,
    dst: &CloudPlace,
    network_volume: bool,
    copy_storage: bool,
) -> Option<MigrateCheck> {
    if !src.is_cloud() && !dst.is_cloud() {
        return None;
    }
    let far = if src.provider != dst.provider {
        " The hosts are on different clouds: expect slow transfer and provider egress charges."
    } else if src.region != dst.region {
        " The hosts are in different regions: expect higher latency and inter-region data charges."
    } else if src.zone != dst.zone {
        " The hosts are in different zones: the provider may bill cross-zone transfer."
    } else {
        ""
    };
    if network_volume {
        return Some(pass(
            "cloud_storage",
            &format!("The VM's disk is a network volume (Atlas): no disk copy is needed.{far}"),
        ));
    }
    if copy_storage {
        return Some(pass(
            "cloud_storage",
            &format!(
                "Cloud hosts share no disks, so the VM's disks will be copied to the destination over the network with the memory (needs free space there).{far}"
            ),
        ));
    }
    Some(fail(
        "cloud_storage",
        "Cloud hosts share no disks: the VM's disk is local to this instance (local NVMe or a network disk attached to one instance), so a migration without copying storage would fail or lose the disk.",
        "Retry with copy_storage=true (storage migration: slower, copies the whole disk, needs free space on the destination), put the VM's disk on storage both hosts reach (an Atlas/Ceph/NFS volume), or stop the VM and recreate it from a backup on the other host.",
    ))
}

async fn cloud_place(pool: &DbPool, host_id: Uuid) -> CloudPlace {
    let row: Option<(String, String, String)> = crate::db::query_as(
        "SELECT COALESCE(cloud_provider, ''), COALESCE(cloud_region, ''), COALESCE(cloud_zone, '') FROM hosts WHERE id = ?",
    )
    .bind(host_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();
    row.map(|(provider, region, zone)| CloudPlace { provider, region, zone }).unwrap_or_default()
}

/// [`run_migrate_precheck_with`] for callers that do not copy storage (DRS, consolidation, the oracle): between cloud hosts
/// that fails the `cloud_storage` check, which is right because such a migration would fail anyway.
pub async fn run_migrate_precheck(
    pool: &DbPool,
    vm_id: Uuid,
    dest_host_id: Uuid,
    live: bool,
) -> anyhow::Result<MigratePrecheckResult> {
    run_migrate_precheck_with(pool, vm_id, dest_host_id, live, false).await
}

pub async fn run_migrate_precheck_with(
    pool: &DbPool,
    vm_id: Uuid,
    dest_host_id: Uuid,
    live: bool,
    copy_storage: bool,
) -> anyhow::Result<MigratePrecheckResult> {
    if crate::engine::fluxvm_fleet::is_fluxvm(pool, vm_id).await {
        return crate::engine::fluxvm_fleet::precheck(pool, vm_id, dest_host_id, live).await;
    }
    let mut checks = Vec::new();

    let vm_row: Option<(String, Option<Uuid>, i64, i32, String)> = crate::db::query_as(
        "SELECT name, host_id, memory_mib, vcpus, desired_state FROM vms WHERE id = ?",
    )
    .bind(vm_id)
    .fetch_optional(pool)
    .await?;

    let Some((vm_name, source_host_id, memory_mib, vcpus, desired_state)) = vm_row else {
        checks.push(fail(
            "vm_exists",
            "VM not found in inventory",
            "Create or sync the VM in platform inventory before migrating",
        ));
        return Ok(MigratePrecheckResult { ok: false, checks });
    };
    checks.push(pass("vm_exists", &format!("VM '{vm_name}' found")));

    // A vGPU partition lives on one host's GPU: the VM cannot leave it.
    if crate::api::vgpu::is_pinned(pool, vm_id).await {
        checks.push(fail(
            "vgpu_pinned",
            "The VM holds a vGPU partition on its current host",
            "Detach the partition (DELETE /api/v1/vms/{id}/mdev/{uuid}) before migrating, then attach one on the destination",
        ));
    } else {
        checks.push(pass("vgpu_pinned", "No vGPU partition pins the VM to its host"));
    }

    let source_host_id = match source_host_id {
        Some(id) => id,
        None => {
            checks.push(fail(
                "source_host",
                "VM has no assigned host",
                "Assign a host to the VM or re-apply the VM spec",
            ));
            return Ok(MigratePrecheckResult { ok: false, checks });
        }
    };

    if source_host_id == dest_host_id {
        checks.push(fail(
            "different_host",
            "Source and destination must differ",
            "Pick a different destination host for migration",
        ));
    } else {
        checks.push(pass("different_host", "Destination is a different host"));
    }

    let dest: Option<(String, String, bool, i64, i64, f32)> = crate::db::query_as(
        "SELECT hostname, state, maintenance_mode, memory_total_mib, memory_used_mib, cpu_percent
         FROM hosts WHERE id = ?",
    )
    .bind(dest_host_id)
    .fetch_optional(pool)
    .await?;

    let Some((dest_name, dest_state, maint, mem_total, mem_used, cpu)) = dest else {
        checks.push(fail(
            "dest_host",
            "Destination host not found",
            "Verify the destination host ID in the cluster inventory",
        ));
        return Ok(MigratePrecheckResult { ok: false, checks });
    };

    if dest_state != "online" {
        checks.push(fail(
            "dest_online",
            &format!("Host '{dest_name}' is {dest_state}"),
            "Wait for host validation to pass or clear maintenance before migrating",
        ));
    } else {
        checks.push(pass(
            "dest_online",
            &format!("Host '{dest_name}' is online"),
        ));
    }

    if maint {
        checks.push(fail(
            "dest_maintenance",
            "Destination host is in maintenance mode",
            "Exit maintenance mode on the destination host",
        ));
    } else {
        checks.push(pass("dest_maintenance", "Destination not in maintenance"));
    }

    let headroom = mem_total.saturating_sub(mem_used);
    if headroom < memory_mib {
        checks.push(fail(
            "dest_memory",
            &format!("Need {memory_mib} MiB free, only {headroom} MiB available"),
            "Free memory on the destination host or pick a less loaded host",
        ));
    } else {
        checks.push(pass(
            "dest_memory",
            &format!("{headroom} MiB memory headroom for {memory_mib} MiB VM"),
        ));
    }

    if cpu > 90.0 {
        checks.push(fail(
            "dest_cpu",
            &format!("Destination CPU at {cpu:.0}%"),
            "Wait for load to drop or choose another host via placement recommendations",
        ));
    } else {
        checks.push(pass("dest_cpu", &format!("Destination CPU at {cpu:.0}%")));
    }

    let dest_uri: Option<String> =
        crate::db::query_scalar("SELECT COALESCE(NULLIF(libvirt_uri, ''), '') FROM hosts WHERE id = ?")
            .bind(dest_host_id)
            .fetch_optional(pool)
            .await?;

    if dest_uri.as_deref().unwrap_or("").is_empty() {
        checks.push(fail(
            "dest_libvirt",
            "Destination libvirt URI not configured",
            "Set libvirt_uri to qemu:///system on the destination host record",
        ));
    } else {
        checks.push(pass("dest_libvirt", "Destination libvirt URI configured"));
    }

    {
        let src = cloud_place(pool, source_host_id).await;
        let dst = cloud_place(pool, dest_host_id).await;
        let network_volume: bool =
            crate::db::query_scalar::<_, i64>("SELECT COUNT(*) FROM vm_atlas_volumes WHERE vm_id = ?")
                .bind(vm_id)
                .fetch_one(pool)
                .await
                .map(|n| n > 0)
                .unwrap_or(false);
        if let Some(c) = cloud_storage_check(&src, &dst, network_volume, copy_storage) {
            checks.push(c);
        }
    }

    if live && desired_state != "running" {
        checks.push(fail(
            "live_state",
            "Live migration requires VM desired state running",
            "Start the VM before live migration or use offline migration",
        ));
    } else if live {
        checks.push(pass("live_state", "VM is eligible for live migration"));
    } else {
        checks.push(pass("live_state", "Offline migration path"));
    }

    let _ = vcpus;

    match host_addrs_for_precheck(pool, source_host_id, dest_host_id).await {
        Ok((source_addr, dest_cpu, dest_lv)) => {
            // Fail closed here too: `host_addrs_for_precheck` above already proved this
            // source host row exists, so a failure on this second read is a real (if
            // transient) DB error, not "no data". Silently defaulting to an empty
            // string previously made `cpu_compatible` auto-pass (it treats an empty
            // source model as always compatible) — i.e. the exact fail-open bug this
            // function was fixed to close, just one query deeper.
            match crate::db::query_scalar::<_, String>(
                "SELECT COALESCE(cpu_model, '') FROM hosts WHERE id = ?",
            )
            .bind(source_host_id)
            .fetch_one(pool)
            .await
            {
                Ok(source_cpu) => {
                    let matrix: serde_json::Value = crate::db::query_scalar(
                        "SELECT cpu_compat_matrix FROM clusters ORDER BY created_at LIMIT 1",
                    )
                    .fetch_one(pool)
                    .await
                    .unwrap_or(serde_json::json!([]));
                    let rules: Vec<crate::api::cpu_compat::CpuCompatRule> =
                        serde_json::from_value(matrix).unwrap_or_default();
                    if crate::api::cpu_compat::cpu_compatible(&rules, &source_cpu, &dest_cpu) {
                        checks.push(pass(
                            "cpu_compat",
                            &format!("CPU {source_cpu} compatible with {dest_cpu}"),
                        ));
                    } else {
                        checks.push(fail(
                            "cpu_compat",
                            &format!("CPU {source_cpu} not compatible with {dest_cpu}"),
                            "Use offline migration with CPU baseline or update the CPU compatibility matrix",
                        ));
                    }
                }
                Err(e) => {
                    checks.push(fail(
                        "cpu_compat",
                        &format!(
                            "Could not read source host CPU model to verify compatibility: {e}"
                        ),
                        "Verify the source host record in cluster inventory and retry",
                    ));
                }
            }

            // Fail closed: if we can't reach the source host's agent, or it can't run
            // its own pre-check, we have NOT verified migration safety on the source
            // side (disk space, block-migration support, active snapshots, etc.) — a
            // missing check here must not be silently treated as a passing one.
            match crate::agent_client::connect(&source_addr).await {
                Ok(mut client) => {
                    match crate::agent_client::precheck_migrate(
                        &mut client,
                        &vm_name,
                        &dest_cpu,
                        &dest_lv,
                    )
                    .await
                    {
                        Ok(agent_pre) => {
                            for c in agent_pre.checks {
                                if c.passed {
                                    checks.push(pass(&c.name, &c.message));
                                } else {
                                    checks.push(fail(
                                        &c.name,
                                        &c.message,
                                        "See agent migration pre-check details on the source host",
                                    ));
                                }
                            }
                        }
                        Err(e) => {
                            checks.push(fail(
                                "source_agent_precheck",
                                &format!(
                                    "Source host agent could not run its migration pre-check: {e}"
                                ),
                                "Check machina-agent logs on the source host and retry",
                            ));
                        }
                    }
                }
                Err(e) => {
                    checks.push(fail(
                        "source_agent_reachable",
                        &format!("Cannot reach source host agent to verify migration safety: {e}"),
                        "Verify machina-agent is running and reachable on the source host and retry",
                    ));
                }
            }
        }
        Err(e) => {
            checks.push(fail(
                "source_host_lookup",
                &format!("Could not look up source/destination host details: {e}"),
                "Verify source and destination host records in cluster inventory",
            ));
        }
    }

    let ok = checks.iter().all(|c| c.passed);
    Ok(MigratePrecheckResult { ok, checks })
}

async fn host_addrs_for_precheck(
    pool: &DbPool,
    source_host_id: Uuid,
    dest_host_id: Uuid,
) -> anyhow::Result<(String, String, String)> {
    let source: String = crate::db::query_scalar("SELECT agent_grpc_addr FROM hosts WHERE id = ?")
        .bind(source_host_id)
        .fetch_one(pool)
        .await?;
    let dest: (String, String) = crate::db::query_as(
        "SELECT COALESCE(cpu_model, ''), COALESCE(libvirt_version, '') FROM hosts WHERE id = ?",
    )
    .bind(dest_host_id)
    .fetch_one(pool)
    .await?;
    Ok((source, dest.0, dest.1))
}

fn pass(name: &str, message: &str) -> MigrateCheck {
    MigrateCheck {
        name: name.into(),
        passed: true,
        message: message.into(),
        remediation: None,
    }
}

fn fail(name: &str, message: &str, remediation: &str) -> MigrateCheck {
    MigrateCheck {
        name: name.into(),
        passed: false,
        message: message.into(),
        remediation: Some(remediation.into()),
    }
}

#[cfg(test)]
mod cloud_tests {
    use super::*;

    fn place(p: &str, r: &str, z: &str) -> CloudPlace {
        CloudPlace { provider: p.into(), region: r.into(), zone: z.into() }
    }

    #[test]
    fn non_cloud_hosts_are_not_affected() {
        assert!(cloud_storage_check(&place("", "", ""), &place("", "", ""), false, false).is_none());
    }

    #[test]
    fn cloud_hosts_without_a_storage_plan_fail_with_a_fix() {
        let a = place("aws", "us-east-1", "us-east-1a");
        let c = cloud_storage_check(&a, &a, false, false).unwrap();
        assert!(!c.passed);
        assert_eq!(c.name, "cloud_storage");
        assert!(c.message.contains("share no disks"));
        let fix = c.remediation.unwrap();
        assert!(fix.contains("copy_storage=true") && fix.contains("Atlas"));
    }

    #[test]
    fn copy_storage_passes_and_warns_about_distance() {
        let a = place("aws", "us-east-1", "us-east-1a");
        let same = cloud_storage_check(&a, &a, false, true).unwrap();
        assert!(same.passed && !same.message.contains("billed") && !same.message.contains("charges"));
        let zone = cloud_storage_check(&a, &place("aws", "us-east-1", "us-east-1b"), false, true).unwrap();
        assert!(zone.passed && zone.message.contains("different zones"));
        let region = cloud_storage_check(&a, &place("aws", "eu-west-1", "eu-west-1a"), false, true).unwrap();
        assert!(region.message.contains("different regions"));
        let cloud = cloud_storage_check(&a, &place("gcp", "x", "y"), false, true).unwrap();
        assert!(cloud.message.contains("different clouds"));
    }

    #[test]
    fn network_volumes_need_no_copy() {
        let a = place("azure", "westeurope", "westeurope-1");
        let c = cloud_storage_check(&a, &a, true, false).unwrap();
        assert!(c.passed && c.message.contains("network volume"));
    }

    #[test]
    fn one_cloud_host_is_enough_to_apply_the_rule() {
        assert!(cloud_storage_check(&place("aws", "r", "z"), &place("", "", ""), false, false).is_some());
    }
}
