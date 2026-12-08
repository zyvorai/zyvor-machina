// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Fleet desktop aggregator (Phase 35).

use serde::Serialize;
use crate::db::DbPool;

use crate::config::ControllerConfig;
use crate::engine::ai::zyra_summary;
use crate::engine::fleet_linux;
use crate::engine::fleet_linux::FleetLinuxHealthOverview;
use crate::engine::observability;

#[derive(Debug, Clone, Serialize)]
pub struct FleetDesktopOverview {
    pub summary: String,
    pub zyra_status: String,
    pub zeus_highlights: Vec<String>,
    pub slo_count: usize,
    pub slo_breach_count: usize,
    pub p95_latency_ms: i32,
    pub hosts_online: i64,
    pub hosts_total: i64,
    pub vm_count: i64,
    pub active_tasks: i64,
    pub failed_tasks_24h: i64,
    pub unread_notifications: i64,
    pub pressure_hosts: usize,
    pub linux_summary: String,
}

pub async fn overview(
    pool: &DbPool,
    cfg: &ControllerConfig,
) -> anyhow::Result<FleetDesktopOverview> {
    let zeus = zyra_summary::summarize(pool).await?;
    let obs = observability::overview(pool).await?;
    let linux =
        fleet_linux::overview(pool, cfg)
            .await
            .unwrap_or_else(|_| FleetLinuxHealthOverview {
                hosts_scanned: 0,
                pressure_hosts: 0,
                thermal_alerts: 0,
                smart_alerts: 0,
                hosts: vec![],
                summary: "Linux health unavailable".into(),
            });
    let hosts_total: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM hosts")
        .fetch_one(pool)
        .await?;
    let vm_count: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM vms")
        .fetch_one(pool)
        .await?;
    let active_tasks: i64 =
        crate::db::query_scalar("SELECT COUNT(*) FROM tasks WHERE status IN ('pending', 'running')")
            .fetch_one(pool)
            .await?;
    let failed_tasks_24h = new_failures_24h(pool).await?;
    let unread_notifications: i64 =
        crate::db::query_scalar("SELECT COUNT(*) FROM notification_outbox WHERE delivered = FALSE")
            .fetch_one(pool)
            .await
            .unwrap_or(0);
    let slo_breach_count = obs.slos.iter().filter(|s| s.status == "breach").count();
    Ok(FleetDesktopOverview {
        summary: format!(
            "Zeus {} · {} SLO(s) · {} hosts · {} VMs · {} active tasks · {}",
            zeus.status,
            obs.slos.len(),
            zeus.hosts_online,
            vm_count,
            active_tasks,
            linux.summary
        ),
        zyra_status: zeus.status,
        zeus_highlights: zeus.highlights,
        slo_count: obs.slos.len(),
        slo_breach_count,
        p95_latency_ms: obs.p95_latency_ms,
        hosts_online: zeus.hosts_online,
        hosts_total,
        vm_count,
        active_tasks,
        failed_tasks_24h,
        unread_notifications,
        pressure_hosts: linux.pressure_hosts,
        linux_summary: linux.summary,
    })
}

/// Failures the top bar should still point at: acknowledging one removes it from the count.
async fn new_failures_24h(pool: &crate::db::DbPool) -> Result<i64, sqlx::Error> {
    crate::db::query_scalar(
        "SELECT COUNT(*) FROM tasks WHERE status = 'failed' AND acknowledged_at IS NULL AND created_at > datetime('now', '-24 hours')",
    )
    .fetch_one(pool)
    .await
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    async fn acknowledged_failures_are_not_counted() {
        let pool = crate::db::testing::pool().await;
        for acknowledged in [false, true] {
            crate::db::query(
                "INSERT INTO tasks (id, operation, status, payload) VALUES (?, 'host.inventory', 'failed', '{}')",
            )
            .bind(uuid::Uuid::new_v4())
            .execute(&pool)
            .await
            .unwrap();
            if acknowledged {
                crate::db::query("UPDATE tasks SET acknowledged_at = CURRENT_TIMESTAMP")
                    .execute(&pool)
                    .await
                    .unwrap();
                assert_eq!(super::new_failures_24h(&pool).await.unwrap(), 0);
            } else {
                assert_eq!(super::new_failures_24h(&pool).await.unwrap(), 1);
            }
        }
    }
}
