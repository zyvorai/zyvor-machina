// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! "Why is this VM unhealthy?" — gathers what the platform already knows about
//! one VM and names the likely cause. Plain rules, no model: every cause carries
//! the evidence it rests on, and when the evidence is not there it says so.

use std::time::Duration;

use serde::Serialize;
use uuid::Uuid;

use crate::agent_client;
use crate::db::DbPool;
use crate::tasks::worker::host_agent_addr;

const PROBE: Duration = Duration::from_secs(12);
const DISK_FULL_PERCENT: u64 = 92;
const HOST_STALE_SECS: f64 = 180.0;

#[derive(Debug, Default, Clone)]
pub struct Evidence {
    pub observed: String,
    pub desired: String,
    pub last_error: String,
    pub host_state: Option<String>,
    pub host_heartbeat_age_secs: Option<f64>,
    pub host_maintenance: bool,
    pub host_memory_percent: Option<f64>,
    pub cpu_percent: Option<f64>,
    pub guest_ip: Option<String>,
    /// `None` when the guest could not be asked at all.
    pub agent_reachable: Option<bool>,
    pub guest_issues: Vec<String>,
    /// (mountpoint, percent used)
    pub filesystems: Vec<(String, u64)>,
    /// (operation, message) of tasks that failed in the last day, newest first.
    pub failed_tasks: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Cause {
    pub severity: &'static str,
    pub title: String,
    pub explanation: String,
    pub fix: String,
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnosis {
    /// `problem`, `healthy` or `unknown` (not enough evidence to say).
    pub verdict: &'static str,
    pub headline: String,
    /// Most likely first.
    pub causes: Vec<Cause>,
    pub checked: Vec<&'static str>,
    pub missing: Vec<String>,
}

fn cause(severity: &'static str, title: impl Into<String>, explanation: impl Into<String>, fix: impl Into<String>, evidence: Vec<String>) -> Cause {
    Cause { severity, title: title.into(), explanation: explanation.into(), fix: fix.into(), evidence }
}

pub fn diagnose(e: &Evidence) -> Diagnosis {
    let mut causes = Vec::new();
    let mut checked = vec!["power state", "recent tasks"];
    let mut missing = Vec::new();
    let running = e.observed == "running";
    let meant_off = matches!(e.desired.as_str(), "stopped" | "sleeping" | "paused");

    match e.host_state.as_deref() {
        None => missing.push("The VM is not placed on a host, so nothing on the host side could be checked.".into()),
        Some(state) => {
            checked.push("host");
            let stale = e.host_heartbeat_age_secs.is_some_and(|a| a > HOST_STALE_SECS);
            if state != "online" || stale {
                causes.push(cause(
                    "critical",
                    "The host is not reporting",
                    "Machina cannot reach the machine this VM runs on, so the VM state shown may be out of date.",
                    "Check the host is powered on and machina-agent is running there.",
                    vec![match e.host_heartbeat_age_secs {
                        Some(a) if stale => format!("Host state {state}; last heartbeat {} min ago", (a / 60.0).round()),
                        _ => format!("Host state {state}"),
                    }],
                ));
            }
            if let Some(m) = e.host_memory_percent.filter(|m| *m >= 92.0) {
                causes.push(cause(
                    "warning",
                    "The host is nearly out of memory",
                    "Guests on this host can be slowed by swapping or killed by the kernel.",
                    "Migrate or stop some VMs on this host.",
                    vec![format!("Host memory {m:.0}% used")],
                ));
            }
        }
    }

    if !running {
        if e.observed == "crashed" {
            causes.push(cause(
                "critical",
                "The guest crashed",
                "The hypervisor reports the guest as crashed.",
                "Open the console or serial log for the crash message, then restart the VM.",
                vec!["State: crashed".into()],
            ));
        } else if e.observed == "paused" && e.desired == "running" {
            causes.push(cause(
                "critical",
                "The VM is paused unexpectedly",
                "Libvirt pauses a guest on its own when its disk returns errors, most often because the storage is full.",
                "Check free space on the storage pool holding its disks, then resume.",
                vec!["State: paused, but it should be running".into()],
            ));
        } else if !meant_off && e.desired != "running" {
            // Adopted VMs carry no intended state; do not claim they ought to be up.
            causes.push(cause(
                "warning",
                "The VM is off",
                "Machina has no record of whether it is meant to be running.",
                "Start it if you need it.",
                vec![format!("State: {}", e.observed)],
            ));
        } else if !meant_off {
            causes.push(cause(
                "critical",
                "The VM is off but should be running",
                "It was not stopped from Machina.",
                "Start it. If it stops again, check the console and the host's libvirt log.",
                vec![format!("State: {}", e.observed)],
            ));
        }
    }

    if !e.last_error.trim().is_empty() {
        causes.push(cause(
            "warning",
            "The last operation reported an error",
            e.last_error.trim(),
            "Fix what the message names, then retry the operation.",
            vec![e.last_error.trim().to_string()],
        ));
    }
    if let Some((op, message)) = e.failed_tasks.first() {
        causes.push(cause(
            "warning",
            format!("A recent {op} task failed"),
            message.clone(),
            "Open Tasks for the full error.",
            e.failed_tasks.iter().take(3).map(|(o, m)| format!("{o}: {m}")).collect(),
        ));
    }

    if running {
        checked.push("CPU use");
        if let Some(c) = e.cpu_percent.filter(|c| *c >= 90.0) {
            causes.push(cause(
                "warning",
                "The guest is using nearly all its CPU",
                "Work inside the guest is queueing for processor time.",
                "Find the busy process in the guest, or add vCPUs.",
                vec![format!("CPU {c:.0}%")],
            ));
        }
        match e.agent_reachable {
            Some(true) => {
                checked.extend(["guest agent", "guest disks"]);
                for (mount, used) in e.filesystems.iter().filter(|(_, u)| *u >= DISK_FULL_PERCENT) {
                    causes.push(cause(
                        if *used >= 98 { "critical" } else { "warning" },
                        format!("{mount} is almost full"),
                        "Services fail in odd ways when a filesystem runs out of space.",
                        "Delete files in the guest or grow the disk.",
                        vec![format!("{mount} {used}% used")],
                    ));
                }
                if e.filesystems.is_empty() {
                    missing.push("The guest did not report its filesystems.".into());
                }
                for issue in &e.guest_issues {
                    causes.push(cause("warning", "The guest reports a problem", issue.clone(), "Look at it inside the guest.", vec![issue.clone()]));
                }
                if e.guest_ip.as_deref().unwrap_or("").is_empty() {
                    causes.push(cause(
                        "warning",
                        "The guest has no IP address",
                        "Nothing can reach it over the network.",
                        "Check the guest's network configuration and that its network is up with DHCP.",
                        vec!["Guest agent answered but reported no address".into()],
                    ));
                }
            }
            reachable => {
                missing.push(if reachable == Some(false) {
                    "The guest agent did not answer, so disks and services inside the guest were not checked. Install or start qemu-guest-agent.".into()
                } else {
                    "The guest could not be asked (no host connection).".to_string()
                });
                if e.guest_ip.as_deref().unwrap_or("").is_empty() {
                    causes.push(cause(
                        "warning",
                        "No IP address and no guest agent",
                        "The guest may still be booting, stuck at boot, or without working networking.",
                        "Open the console and see how far it got.",
                        vec!["No address seen for this VM".into()],
                    ));
                }
            }
        }
    }

    causes.sort_by_key(|c| if c.severity == "critical" { 0 } else { 1 });
    let (verdict, headline) = if let Some(first) = causes.first() {
        ("problem", first.title.clone())
    } else if !running && meant_off {
        ("healthy", format!("Nothing is wrong: the VM is {} on purpose.", e.desired))
    } else if e.agent_reachable == Some(true) {
        ("healthy", "No problem found.".to_string())
    } else {
        ("unknown", "No problem visible from outside, but there is not enough evidence to call it healthy.".to_string())
    };
    Diagnosis { verdict, headline, causes, checked, missing }
}

pub async fn gather(pool: &DbPool, vm_id: Uuid) -> anyhow::Result<Option<Evidence>> {
    type Row = (String, Option<Uuid>, String, String, Option<String>, Option<String>);
    let row: Option<Row> = crate::db::query_as(
        "SELECT name, host_id, observed_state, desired_state, last_error, guest_ip FROM vms WHERE id = ?",
    )
    .bind(vm_id)
    .fetch_optional(pool)
    .await?;
    let Some((name, host_id, observed, desired, last_error, guest_ip)) = row else {
        return Ok(None);
    };
    let mut e = Evidence {
        observed,
        desired,
        last_error: last_error.unwrap_or_default(),
        guest_ip,
        ..Default::default()
    };
    e.cpu_percent = crate::db::query_scalar("SELECT cpu_percent FROM vm_metrics WHERE vm_id = ?")
        .bind(vm_id)
        .fetch_optional(pool)
        .await?;
    // Failures that a later run of the same operation fixed are not a cause.
    e.failed_tasks = crate::db::query_as::<_, (String, String)>(
        "SELECT t.operation, COALESCE(t.message, '') FROM tasks t
         WHERE t.resource_id = ? AND t.status = 'failed' AND t.created_at > datetime('now', '-1 day')
           AND NOT EXISTS (SELECT 1 FROM tasks n WHERE n.resource_id = t.resource_id AND n.operation = t.operation
                           AND n.status = 'completed' AND n.created_at > t.created_at)
         ORDER BY t.created_at DESC LIMIT 5",
    )
    .bind(vm_id)
    .fetch_all(pool)
    .await?;
    let Some(host) = host_id else { return Ok(Some(e)) };
    let h: Option<(String, Option<f64>, bool, i64, i64)> = crate::db::query_as(
        "SELECT state, (julianday('now') - julianday(last_heartbeat_at)) * 86400.0,
                maintenance_mode, memory_used_mib, memory_total_mib FROM hosts WHERE id = ?",
    )
    .bind(host)
    .fetch_optional(pool)
    .await?;
    if let Some((state, age, maintenance, used, total)) = h {
        e.host_state = Some(state);
        e.host_heartbeat_age_secs = age;
        e.host_maintenance = maintenance;
        e.host_memory_percent = (total > 0).then(|| used as f64 * 100.0 / total as f64);
    }
    if e.observed == "running" {
        probe_guest(pool, host, &name, &mut e).await;
    }
    Ok(Some(e))
}

/// Ask the guest, within a time limit; anything that fails is left unknown.
async fn probe_guest(pool: &DbPool, host: Uuid, name: &str, e: &mut Evidence) {
    let Ok(addr) = host_agent_addr(pool, host).await else { return };
    let Ok(Ok(mut client)) = tokio::time::timeout(PROBE, agent_client::connect(&addr)).await else {
        return;
    };
    if let Ok(Ok(g)) = tokio::time::timeout(PROBE, agent_client::get_guest_health(&mut client, name)).await {
        e.agent_reachable = Some(g.agent_reachable);
        if g.agent_reachable {
            e.guest_issues = g.issues;
            if !g.guest_ip.is_empty() {
                e.guest_ip = Some(g.guest_ip);
            }
        }
    }
    if e.agent_reachable == Some(true) {
        if let Ok(Ok(v)) = tokio::time::timeout(PROBE, agent_client::get_guest_observability(&mut client, name)).await {
            e.filesystems = filesystems(&v);
        }
    }
}

fn filesystems(v: &serde_json::Value) -> Vec<(String, u64)> {
    v["filesystems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let total = f["total_bytes"].as_u64().filter(|t| *t > 0)?;
            // Read-only images are always "full".
            if matches!(f["fs_type"].as_str(), Some("squashfs" | "iso9660" | "udf")) {
                return None;
            }
            let used = f["used_bytes"].as_u64()?;
            Some((f["mountpoint"].as_str()?.to_string(), (used.saturating_mul(100) / total).min(100)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn running() -> Evidence {
        Evidence {
            observed: "running".into(),
            desired: "running".into(),
            host_state: Some("online".into()),
            guest_ip: Some("10.0.0.5".into()),
            agent_reachable: Some(true),
            filesystems: vec![("/".into(), 40)],
            ..Default::default()
        }
    }

    #[test]
    fn healthy_only_with_evidence() {
        assert_eq!(diagnose(&running()).verdict, "healthy");
        let blind = Evidence { agent_reachable: Some(false), ..running() };
        let d = diagnose(&blind);
        assert_eq!(d.verdict, "unknown");
        assert!(!d.missing.is_empty());
    }

    #[test]
    fn causes_are_ranked_and_evidenced() {
        let e = Evidence {
            filesystems: vec![("/".into(), 99)],
            cpu_percent: Some(97.0),
            ..running()
        };
        let d = diagnose(&e);
        assert_eq!(d.verdict, "problem");
        assert_eq!(d.headline, "/ is almost full");
        assert!(d.causes.iter().all(|c| !c.evidence.is_empty()));
    }

    #[test]
    fn stopped_on_purpose_is_not_a_fault() {
        let e = Evidence { observed: "shutoff".into(), desired: "stopped".into(), ..running() };
        assert_eq!(diagnose(&e).verdict, "healthy");
        let e = Evidence { observed: "shutoff".into(), ..running() };
        assert_eq!(diagnose(&e).headline, "The VM is off but should be running");
    }

    #[tokio::test]
    async fn gathers_from_the_database() {
        use crate::engine::test_support::{seed_host, test_state};
        let (state, _rx) = test_state().await;
        let host = seed_host(&state.pool, Uuid::new_v4()).await;
        let vm = Uuid::new_v4();
        crate::db::query("INSERT INTO vms (id, host_id, name, observed_state) VALUES (?, ?, 'a', 'shutoff')")
            .bind(vm)
            .bind(host)
            .execute(&state.pool)
            .await
            .unwrap();
        crate::db::query("UPDATE hosts SET last_heartbeat_at = datetime('now', '-1 hour') WHERE id = ?")
            .bind(host)
            .execute(&state.pool)
            .await
            .unwrap();
        crate::db::query("INSERT INTO vm_metrics (vm_id, cpu_percent) VALUES (?, 1.5)")
            .bind(vm)
            .execute(&state.pool)
            .await
            .unwrap();
        crate::db::query("INSERT INTO tasks (id, operation, status, resource_id, message) VALUES (?, 'vm.power', 'failed', ?, 'no space')")
            .bind(Uuid::new_v4())
            .bind(vm)
            .execute(&state.pool)
            .await
            .unwrap();
        let e = gather(&state.pool, vm).await.unwrap().unwrap();
        assert_eq!(e.failed_tasks, vec![("vm.power".to_string(), "no space".to_string())]);
        assert!(e.host_heartbeat_age_secs.unwrap() > HOST_STALE_SECS);
        assert_eq!(diagnose(&e).verdict, "problem");
        assert!(gather(&state.pool, Uuid::new_v4()).await.unwrap().is_none());
    }

    #[test]
    fn unknown_intent_is_not_called_a_fault_of_machina() {
        let e = Evidence { observed: "shutoff".into(), desired: "unknown".into(), ..running() };
        let d = diagnose(&e);
        assert_eq!(d.headline, "The VM is off");
        assert_eq!(d.causes[0].severity, "warning");
    }

    #[test]
    fn read_only_images_do_not_count_as_full() {
        let v = serde_json::json!({"filesystems": [
            {"mountpoint": "/snap/x", "fs_type": "squashfs", "total_bytes": 10, "used_bytes": 10},
            {"mountpoint": "/", "fs_type": "ext4", "total_bytes": 100, "used_bytes": 93}
        ]});
        assert_eq!(filesystems(&v), vec![("/".to_string(), 93)]);
    }
}
