// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Undo. Before a risky change to a libvirt VM the worker records how to put it
//! back: the old CPU/memory values, the detached disk's path, or — where the
//! data itself changes (disk grow, snapshot revert) — a safety snapshot.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::agent_client;
use crate::db::DbPool;
use crate::engine::vm_lifecycle;
use crate::state::AppState;
use crate::tasks::worker::{host_agent_addr, update_task_progress};
use crate::tasks::TaskMessage;

/// Safety snapshots kept per VM; older ones are deleted.
pub const KEEP_SNAPSHOTS: i64 = 3;
const SNAPSHOT_PREFIX: &str = "undo-";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    /// Put the old CPU count and/or memory size back.
    Size { vcpus: Option<u32>, memory_mib: Option<u64> },
    /// Reattach a detached disk.
    Attach { path: String, target: String },
    /// Revert to the safety snapshot taken before the change.
    Snapshot { name: String },
    /// Nothing can be restored; `reason` says why.
    None { reason: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub id: Uuid,
    pub action: String,
    pub summary: String,
    pub created_at: String,
    pub used_at: Option<String>,
    pub undoable: bool,
    /// Going back discards what the guest wrote since.
    pub discards_data: bool,
    pub reason: Option<String>,
}

/// Only plain libvirt VMs: KubeVirt, FluxVM and Atlas-backed disks have their own paths.
pub async fn applies(pool: &DbPool, vm_id: Uuid) -> bool {
    let source: Option<String> =
        crate::db::query_scalar("SELECT COALESCE(inventory_source, 'libvirt') FROM vms WHERE id = ?")
            .bind(vm_id)
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    source.as_deref() == Some("libvirt") && !crate::engine::atlas_vm::vm_is_atlas_backed(pool, vm_id).await
}

pub async fn record(pool: &DbPool, vm_id: Uuid, action: &str, summary: &str, step: &Step) {
    let detail = serde_json::to_string(step).unwrap_or_default();
    if let Err(e) = crate::db::query(
        "INSERT INTO vm_undo_entries (id, vm_id, action, summary, detail) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4())
    .bind(vm_id)
    .bind(action)
    .bind(summary)
    .bind(detail)
    .execute(pool)
    .await
    {
        tracing::warn!(vm = %vm_id, "undo entry not recorded: {e}");
    }
}

/// Take a safety snapshot and record it. A failed snapshot does not block the
/// change; the entry says why there is nothing to go back to. `keep` names a
/// snapshot that pruning must leave alone (the one about to be reverted to).
pub async fn snapshot_first(state: &AppState, vm_id: Uuid, vm: &str, host: Uuid, action: &str, summary: &str, keep: Option<&str>) {
    if !applies(&state.pool, vm_id).await {
        return;
    }
    let name = format!("{SNAPSHOT_PREFIX}{}", &Uuid::new_v4().simple().to_string()[..8]);
    let step = match take_snapshot(state, vm, host, &name, summary).await {
        Ok((message, path)) => {
            let _ = crate::db::query(
                "INSERT INTO snapshot_records (id, vm_id, name, status, message, snapshot_path)
                 VALUES (?, ?, ?, 'completed', ?, ?)",
            )
            .bind(Uuid::new_v4())
            .bind(vm_id)
            .bind(&name)
            .bind(message)
            .bind(path)
            .execute(&state.pool)
            .await;
            Step::Snapshot { name }
        }
        Err(e) => Step::None { reason: format!("the safety snapshot failed: {e:#}") },
    };
    record(&state.pool, vm_id, action, summary, &step).await;
    prune(state, vm_id, vm, host, keep).await;
}

async fn take_snapshot(state: &AppState, vm: &str, host: Uuid, name: &str, description: &str) -> anyhow::Result<(String, String)> {
    let mut client = agent_client::connect(&host_agent_addr(&state.pool, host).await?).await?;
    // Internal, not the host's default: an external snapshot cannot be deleted while
    // the VM runs, so old safety snapshots could never be pruned.
    let resp = agent_client::create_snapshot(&mut client, vm, name, description, false, false, "internal").await?;
    anyhow::ensure!(resp.ok, "{}", resp.message);
    Ok((resp.message, resp.disk_path))
}

/// (entry id, snapshot name) of every entry backed by a safety snapshot, newest first.
async fn snapshot_entries(pool: &DbPool, vm_id: Uuid) -> Vec<(Uuid, String)> {
    let entries: Vec<(Uuid, String)> = crate::db::query_as(
        "SELECT id, detail FROM vm_undo_entries WHERE vm_id = ? AND detail LIKE '%\"kind\":\"snapshot\"%'
         ORDER BY created_at DESC, id DESC",
    )
    .bind(vm_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    entries
        .into_iter()
        .filter_map(|(id, detail)| match serde_json::from_str(&detail) {
            Ok(Step::Snapshot { name }) => Some((id, name)),
            _ => None,
        })
        .collect()
}

/// Safety snapshots beyond the newest `KEEP_SNAPSHOTS`, never the one in `keep`.
async fn excess(pool: &DbPool, vm_id: Uuid, keep: Option<&str>) -> Vec<(Uuid, String)> {
    snapshot_entries(pool, vm_id)
        .await
        .into_iter()
        .skip(KEEP_SNAPSHOTS as usize)
        .filter(|(_, name)| Some(name.as_str()) != keep)
        .collect()
}

/// Delete here rather than through a task: a refusal is not a fault of the VM,
/// so the entry stays as it is and a later prune retries.
async fn prune(state: &AppState, vm_id: Uuid, vm: &str, host: Uuid, keep: Option<&str>) {
    let old = excess(&state.pool, vm_id, keep).await;
    delete_snapshots(state, vm_id, vm, host, old, false).await;
}

/// `listed` keeps the entry, marked as no longer undoable, instead of dropping it.
async fn delete_snapshots(state: &AppState, vm_id: Uuid, vm: &str, host: Uuid, which: Vec<(Uuid, String)>, listed: bool) {
    if which.is_empty() {
        return;
    }
    let client = match host_agent_addr(&state.pool, host).await {
        Ok(addr) => agent_client::connect(&addr).await,
        Err(e) => Err(e),
    };
    let Ok(mut client) = client else { return };
    for (id, name) in which {
        match agent_client::delete_snapshot(&mut client, vm, &name).await {
            Ok(r) if r.deleted => {
                if listed {
                    expire(&state.pool, id).await;
                } else {
                    let _ = crate::db::query("DELETE FROM vm_undo_entries WHERE id = ?")
                        .bind(id)
                        .execute(&state.pool)
                        .await;
                }
                let _ = crate::db::query("DELETE FROM snapshot_records WHERE vm_id = ? AND name = ?")
                    .bind(vm_id)
                    .bind(&name)
                    .execute(&state.pool)
                    .await;
            }
            Ok(_) => tracing::info!(vm = %vm, "safety snapshot {name} kept for now"),
            Err(e) => tracing::info!(vm = %vm, "safety snapshot {name} kept for now: {e:#}"),
        }
    }
}

/// Whether a snapshot name is one of the safety snapshots.
pub fn is_safety(name: &str) -> bool {
    name.starts_with(SNAPSHOT_PREFIX)
}

/// libvirt will not delete a snapshot of the user's whose neighbour is one of
/// ours, nor ours once theirs sits on top. So the safety snapshots go just before
/// the user takes or deletes one; their entries stay, saying why.
pub async fn release(state: &AppState, vm_id: Uuid, vm: &str, host: Uuid) {
    let all = snapshot_entries(&state.pool, vm_id).await;
    delete_snapshots(state, vm_id, vm, host, all, true).await;
}

/// A safety snapshot is gone: its entry can no longer be undone.
pub async fn forget(pool: &DbPool, vm_id: Uuid, snapshot: &str) {
    for (id, name) in snapshot_entries(pool, vm_id).await {
        if name == snapshot {
            expire(pool, id).await;
        }
    }
}

async fn expire(pool: &DbPool, entry: Uuid) {
    let step = Step::None { reason: "its safety snapshot was removed to keep your own snapshots manageable".into() };
    let _ = crate::db::query("UPDATE vm_undo_entries SET detail = ? WHERE id = ?")
        .bind(serde_json::to_string(&step).unwrap_or_default())
        .bind(entry)
        .execute(pool)
        .await;
}

pub async fn list(pool: &DbPool, vm_id: Uuid) -> anyhow::Result<Vec<Entry>> {
    let rows: Vec<(Uuid, String, String, String, String, Option<String>)> = crate::db::query_as(
        "SELECT id, action, summary, detail, created_at, used_at FROM vm_undo_entries
         WHERE vm_id = ? ORDER BY created_at DESC, id DESC LIMIT 10",
    )
    .bind(vm_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, action, summary, detail, created_at, used_at)| {
            let step: Step = serde_json::from_str(&detail)
                .unwrap_or(Step::None { reason: "unreadable entry".into() });
            let reason = match &step {
                Step::None { reason } => Some(reason.clone()),
                _ => None,
            };
            Entry {
                id,
                action,
                summary,
                created_at,
                undoable: used_at.is_none() && reason.is_none(),
                discards_data: matches!(step, Step::Snapshot { .. }),
                used_at,
                reason,
            }
        })
        .collect())
}

/// The stored step of an entry that has not been used yet.
pub async fn pending_step(pool: &DbPool, vm_id: Uuid, entry: Uuid) -> anyhow::Result<Option<Step>> {
    let detail: Option<String> = crate::db::query_scalar(
        "SELECT detail FROM vm_undo_entries WHERE id = ? AND vm_id = ? AND used_at IS NULL",
    )
    .bind(entry)
    .bind(vm_id)
    .fetch_optional(pool)
    .await?;
    Ok(detail.and_then(|d| serde_json::from_str(&d).ok()))
}

fn payload_id(payload: &Value, key: &str) -> anyhow::Result<Uuid> {
    payload[key]
        .as_str()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or_else(|| anyhow::anyhow!("{key} missing"))
}

pub async fn task_undo(state: &AppState, msg: &TaskMessage) -> anyhow::Result<()> {
    let vm_id = payload_id(&msg.payload, "vm_id")?;
    let entry = payload_id(&msg.payload, "entry_id")?;
    let step = pending_step(&state.pool, vm_id, entry)
        .await?
        .ok_or_else(|| anyhow::anyhow!("nothing to undo: the entry is gone or already used"))?;
    let (name, host): (String, Option<Uuid>) = crate::db::query_as("SELECT name, host_id FROM vms WHERE id = ?")
        .bind(vm_id)
        .fetch_one(&state.pool)
        .await?;
    let host = host.ok_or_else(|| anyhow::anyhow!("{name} has no host"))?;
    let mut client = agent_client::connect(&host_agent_addr(&state.pool, host).await?).await?;
    match &step {
        Step::Size { vcpus, memory_mib } => {
            if let Some(v) = vcpus {
                agent_client::set_vcpus(&mut client, &name, *v).await?;
                crate::db::query("UPDATE vms SET vcpus = ? WHERE id = ?")
                    .bind(i64::from(*v))
                    .bind(vm_id)
                    .execute(&state.pool)
                    .await?;
            }
            if let Some(m) = memory_mib {
                agent_client::set_memory(&mut client, &name, *m).await?;
                crate::db::query("UPDATE vms SET memory_mib = ? WHERE id = ?")
                    .bind(*m as i64)
                    .bind(vm_id)
                    .execute(&state.pool)
                    .await?;
            }
        }
        Step::Attach { path, target } => {
            agent_client::attach_disk(&mut client, &name, path, target).await?;
        }
        Step::Snapshot { name: snapshot } => {
            let resp = agent_client::revert_snapshot(&mut client, &name, snapshot).await?;
            anyhow::ensure!(resp.ok, "revert failed: {}", resp.message);
        }
        Step::None { reason } => anyhow::bail!("nothing to undo: {reason}"),
    }
    crate::db::query("UPDATE vm_undo_entries SET used_at = datetime('now') WHERE id = ?")
        .bind(entry)
        .execute(&state.pool)
        .await?;
    let _ = vm_lifecycle::sync_phase_from_observed(&state.pool, vm_id).await;
    state.emit_event("vm.undo", format!("Undid a change on {name}"));
    update_task_progress(&state.pool, msg.task_id, 100, "undone").await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_support::{seed_host, test_state};

    #[tokio::test]
    async fn pruning_spares_the_newest_three_and_the_revert_target() {
        let (state, _rx) = test_state().await;
        let vm = Uuid::new_v4();
        crate::db::query("INSERT INTO vms (id, name) VALUES (?, 'a')")
            .bind(vm)
            .execute(&state.pool)
            .await
            .unwrap();
        for i in 1..=5 {
            record(&state.pool, vm, "vm.disk.resize", "x", &Step::Snapshot { name: format!("undo-{i}") }).await;
            crate::db::query("UPDATE vm_undo_entries SET created_at = ? WHERE created_at > '2000-01-02' AND vm_id = ?")
                .bind(format!("2000-01-01 00:00:0{i}"))
                .bind(vm)
                .execute(&state.pool)
                .await
                .unwrap();
        }
        let names = |v: Vec<(Uuid, String)>| v.into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        assert_eq!(names(excess(&state.pool, vm, None).await), ["undo-2", "undo-1"]);
        assert_eq!(names(excess(&state.pool, vm, Some("undo-1")).await), ["undo-2"]);
    }

    #[tokio::test]
    async fn a_removed_safety_snapshot_stays_listed_but_cannot_be_undone() {
        let (state, _rx) = test_state().await;
        let vm = Uuid::new_v4();
        crate::db::query("INSERT INTO vms (id, name) VALUES (?, 'a')")
            .bind(vm)
            .execute(&state.pool)
            .await
            .unwrap();
        record(&state.pool, vm, "vm.disk.resize", "grew", &Step::Snapshot { name: "undo-1".into() }).await;
        forget(&state.pool, vm, "undo-1").await;
        let e = &list(&state.pool, vm).await.unwrap()[0];
        assert!(!e.undoable && e.reason.is_some());
        assert!(is_safety("undo-1") && !is_safety("mine"));
    }

    #[tokio::test]
    async fn entries_round_trip_and_are_used_once() {
        let (state, _rx) = test_state().await;
        let host = seed_host(&state.pool, Uuid::new_v4()).await;
        let vm = Uuid::new_v4();
        crate::db::query("INSERT INTO vms (id, host_id, name) VALUES (?, ?, 'a')")
            .bind(vm)
            .bind(host)
            .execute(&state.pool)
            .await
            .unwrap();
        assert!(applies(&state.pool, vm).await);
        let step = Step::Size { vcpus: Some(2), memory_mib: None };
        record(&state.pool, vm, "vm.resize", "vCPUs 2 → 4", &step).await;
        record(&state.pool, vm, "vm.disk.resize", "grew vda", &Step::None { reason: "no".into() }).await;
        let entries = list(&state.pool, vm).await.unwrap();
        assert_eq!(entries.len(), 2);
        let size = entries.iter().find(|e| e.action == "vm.resize").unwrap();
        assert!(size.undoable && !size.discards_data);
        assert!(!entries.iter().find(|e| e.action == "vm.disk.resize").unwrap().undoable);
        assert_eq!(pending_step(&state.pool, vm, size.id).await.unwrap(), Some(step));
        assert_eq!(pending_step(&state.pool, Uuid::new_v4(), size.id).await.unwrap(), None);
    }
}
