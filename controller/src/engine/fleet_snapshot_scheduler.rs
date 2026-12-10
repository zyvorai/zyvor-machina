// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use crate::db::DbPool;
use uuid::Uuid;

use crate::state::AppState;
use crate::tasks::enqueue::enqueue_task;

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(300));
        loop {
            interval.tick().await;
            if !state.leader.is_leader() {
                continue;
            }
            if let Err(e) = tick(&state).await {
                tracing::warn!("fleet snapshot scheduler: {e:#}");
            }
        }
    });
}

async fn tick(state: &AppState) -> anyhow::Result<()> {
    let rows: Vec<(Uuid, String, String, String, bool, bool, i32)> = crate::db::query_as(
        "SELECT id, name, project, tag_filter, disk_only, quiesce, retain_count
         FROM fleet_snapshot_schedules
         WHERE enabled = TRUE
           AND (last_run_at IS NULL OR last_run_at < datetime('now', '-23 hours'))",
    )
    .fetch_all(&state.pool)
    .await?;

    for (sched_id, _name, project, tag_filter, disk_only, quiesce, retain) in rows {
        // A failure here must not abort the whole tick: if it did, schedules later in `rows`
        // would be skipped this tick, and — worse — this schedule's `last_run_at` would stay
        // stale, so the *next* tick would see it as still due and re-enqueue snapshots for
        // VMs that already got one in this run (duplicate snapshots). Log and move on instead.
        if let Err(e) = enqueue_snapshots_for_schedule(
            &state.pool,
            state,
            sched_id,
            &project,
            &tag_filter,
            disk_only,
            quiesce,
        )
        .await
        {
            tracing::warn!("fleet snapshot scheduler: schedule {sched_id} enqueue failed: {e:#}");
            continue;
        }
        if let Err(e) = prune_retained_snapshots(state, &project, &tag_filter, retain).await {
            tracing::warn!("fleet snapshot scheduler: schedule {sched_id} retention failed: {e:#}");
        }
        crate::db::query(
            "UPDATE fleet_snapshot_schedules SET last_run_at = datetime('now') WHERE id = ?",
        )
        .bind(sched_id)
        .execute(&state.pool)
        .await?;
    }
    Ok(())
}

/// The managed libvirt VMs a schedule targets: a project, a tag, both, or the whole fleet.
async fn select_vms(
    pool: &DbPool,
    project: &str,
    tag_filter: &str,
) -> anyhow::Result<Vec<(Uuid, String, Option<Uuid>)>> {
    let vms: Vec<(Uuid, String, Option<Uuid>)> = if !project.is_empty() && !tag_filter.is_empty() {
        crate::db::query_as(
            "SELECT id, name, host_id FROM vms
             WHERE managed = TRUE AND COALESCE(inventory_source, 'libvirt') = 'libvirt'
               AND lifecycle_phase NOT IN ('retired', 'deleting')
               AND project = ? AND EXISTS (SELECT 1 FROM json_each(COALESCE(tags,'[]')) WHERE value = ?)",
        )
        .bind(project)
        .bind(tag_filter)
        .fetch_all(pool)
        .await?
    } else if !project.is_empty() {
        crate::db::query_as(
            "SELECT id, name, host_id FROM vms
             WHERE managed = TRUE AND COALESCE(inventory_source, 'libvirt') = 'libvirt'
               AND lifecycle_phase NOT IN ('retired', 'deleting')
               AND project = ?",
        )
        .bind(project)
        .fetch_all(pool)
        .await?
    } else if !tag_filter.is_empty() {
        // A tag with no project selects that tag across every project, never the whole fleet.
        crate::db::query_as(
            "SELECT id, name, host_id FROM vms
             WHERE managed = TRUE AND COALESCE(inventory_source, 'libvirt') = 'libvirt'
               AND lifecycle_phase NOT IN ('retired', 'deleting')
               AND EXISTS (SELECT 1 FROM json_each(COALESCE(tags,'[]')) WHERE value = ?)",
        )
        .bind(tag_filter)
        .fetch_all(pool)
        .await?
    } else {
        crate::db::query_as(
            "SELECT id, name, host_id FROM vms
             WHERE managed = TRUE AND COALESCE(inventory_source, 'libvirt') = 'libvirt'
               AND lifecycle_phase NOT IN ('retired', 'deleting')",
        )
        .fetch_all(pool)
        .await?
    };
    Ok(vms)
}

/// Retention: keep the newest `retain_count` completed `fleet-*` snapshots per VM in the
/// schedule's scope and enqueue `vm.snapshot.delete` for older ones. Only snapshots this
/// scheduler names (`fleet-YYYYMMDD`) are touched, never ones an operator took by hand.
async fn prune_retained_snapshots(
    app: &AppState,
    project: &str,
    tag_filter: &str,
    retain_count: i32,
) -> anyhow::Result<()> {
    if retain_count < 1 {
        return Ok(());
    }
    for (vm_id, _name, host_id) in select_vms(&app.pool, project, tag_filter).await? {
        let prunable: Vec<(String,)> = crate::db::query_as(
            "SELECT name FROM snapshot_records
             WHERE vm_id = ? AND status = 'completed' AND name LIKE 'fleet-%'
               AND id NOT IN (
                   SELECT id FROM snapshot_records
                   WHERE vm_id = ? AND status = 'completed' AND name LIKE 'fleet-%'
                   ORDER BY created_at DESC LIMIT ?
               )",
        )
        .bind(vm_id)
        .bind(vm_id)
        .bind(retain_count as i64)
        .fetch_all(&app.pool)
        .await?;
        for (snap_name,) in prunable {
            let _ = enqueue_task(
                app,
                "vm.snapshot.delete",
                serde_json::json!({ "vm_id": vm_id.to_string(), "snapshot_name": snap_name }),
                Some("vm"),
                Some(vm_id),
                host_id,
            )
            .await;
        }
    }
    Ok(())
}

async fn enqueue_snapshots_for_schedule(
    pool: &DbPool,
    app: &AppState,
    _sched_id: Uuid,
    project: &str,
    tag_filter: &str,
    disk_only: bool,
    quiesce: bool,
) -> anyhow::Result<()> {
    let vms = select_vms(pool, project, tag_filter).await?;

    let stamp = chrono::Utc::now().format("%Y%m%d");
    for (vm_id, vm_name, host_id) in vms {
        let snap_name = format!("fleet-{stamp}");
        let record_id = Uuid::new_v4();
        crate::db::query(
            "INSERT INTO snapshot_records (id, vm_id, name, status) VALUES (?, ?, ?, 'pending')",
        )
        .bind(record_id)
        .bind(vm_id)
        .bind(&snap_name)
        .execute(pool)
        .await?;
        if let Err(e) = enqueue_task(
            app,
            "vm.snapshot",
            serde_json::json!({
                "vm_id": vm_id.to_string(),
                "snapshot_id": record_id.to_string(),
                "name": snap_name,
                "description": format!("Fleet scheduled snapshot for {vm_name}"),
                "disk_only": disk_only,
                "quiesce": quiesce,
                "storage_mode": "",
            }),
            Some("vm"),
            Some(vm_id),
            host_id,
        )
        .await
        {
            let _ = crate::db::query("DELETE FROM snapshot_records WHERE id = ?")
                .bind(record_id)
                .execute(pool)
                .await;
            // Log and keep going: aborting here would skip the remaining VMs in this
            // schedule *and* (via the caller) leave last_run_at stale, causing the whole
            // schedule — including VMs already enqueued above — to be retried next tick.
            tracing::warn!(
                "fleet snapshot scheduler: enqueue vm.snapshot for {vm_id}: {}",
                e.message
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_support::{seed_host, test_state};

    async fn seed_vm(pool: &DbPool, host: Uuid, id: u128, project: &str, tags: &str) -> Uuid {
        let vm = Uuid::from_u128(id);
        crate::db::query(
            "INSERT INTO vms (id, host_id, name, desired_state, observed_state, project, tags)
             VALUES (?, ?, ?, 'running', 'running', ?, ?)",
        )
        .bind(vm)
        .bind(host)
        .bind(format!("vm{id}"))
        .bind(project)
        .bind(tags)
        .execute(pool)
        .await
        .unwrap();
        vm
    }

    #[tokio::test]
    async fn a_schedule_selects_by_project_tag_both_or_neither() {
        let (state, _rx) = test_state().await;
        let host = seed_host(&state.pool, Uuid::from_u128(1)).await;
        let a = seed_vm(&state.pool, host, 10, "web", r#"["gold"]"#).await;
        let b = seed_vm(&state.pool, host, 11, "web", "[]").await;
        let c = seed_vm(&state.pool, host, 12, "db", r#"["gold"]"#).await;
        let ids = |v: Vec<(Uuid, String, Option<Uuid>)>| {
            let mut x: Vec<Uuid> = v.into_iter().map(|r| r.0).collect();
            x.sort();
            x
        };
        let pool = &state.pool;
        assert_eq!(ids(select_vms(pool, "", "").await.unwrap()), vec![a, b, c]);
        assert_eq!(ids(select_vms(pool, "web", "").await.unwrap()), vec![a, b]);
        // A tag with no project is that tag across every project, not the whole fleet.
        assert_eq!(ids(select_vms(pool, "", "gold").await.unwrap()), vec![a, c]);
        assert_eq!(ids(select_vms(pool, "web", "gold").await.unwrap()), vec![a]);
    }

    #[tokio::test]
    async fn retention_prunes_only_old_fleet_snapshots() {
        let (state, _rx) = test_state().await;
        let host = seed_host(&state.pool, Uuid::from_u128(1)).await;
        let vm = seed_vm(&state.pool, host, 10, "", "[]").await;
        for (n, name) in [
            "fleet-20261201",
            "fleet-20261202",
            "fleet-20261203",
            "by-hand",
        ]
        .iter()
        .enumerate()
        {
            crate::db::query(
                "INSERT INTO snapshot_records (id, vm_id, name, status, created_at)
                 VALUES (?, ?, ?, 'completed', ?)",
            )
            .bind(Uuid::from_u128(100 + n as u128))
            .bind(vm)
            .bind(*name)
            .bind(format!("2026-12-0{} 02:00:00", n + 1))
            .execute(&state.pool)
            .await
            .unwrap();
        }
        prune_retained_snapshots(&state, "", "", 2).await.unwrap();
        let names: Vec<String> = crate::db::query_scalar(
            "SELECT payload FROM tasks WHERE operation = 'vm.snapshot.delete'",
        )
        .fetch_all(&state.pool)
        .await
        .unwrap();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(names[0].contains("fleet-20261201"), "{names:?}");
    }
}
