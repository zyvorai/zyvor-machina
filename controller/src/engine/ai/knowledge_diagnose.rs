// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use crate::db::DbPool;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DiagnoseHypothesis {
    pub title: String,
    pub confidence: f32,
    pub evidence: String,
    pub action: String,
}

#[derive(Debug, Serialize)]
pub struct KnowledgeDiagnosis {
    pub query: String,
    pub summary: String,
    pub hypotheses: Vec<DiagnoseHypothesis>,
    pub related_vm_count: i64,
    pub failed_task_count: i64,
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub async fn diagnose(pool: &DbPool, query: &str) -> anyhow::Result<KnowledgeDiagnosis> {
    let q = query.trim();
    let ql = q.to_lowercase();
    let pattern = format!("%{}%", escape_like(q));

    let related_vm_count: i64 =
        crate::db::query_scalar("SELECT COUNT(*) FROM vms WHERE name LIKE ? ESCAPE '\\' OR EXISTS (SELECT 1 FROM json_each(COALESCE(tags,'[]')) WHERE value = ?)")
            .bind(&pattern)
            .bind(q)
            .fetch_one(pool)
            .await
            .unwrap_or(0);

    let failed_task_count: i64 = crate::db::query_scalar(
        "SELECT COUNT(*) FROM tasks WHERE status = 'failed' AND (operation LIKE ? ESCAPE '\\' OR created_at > datetime('now', '-7 days'))",
    )
    .bind(&pattern)
    .fetch_one(pool)
    .await
    .unwrap_or(0);

    let high_cpu_vms: i64 = crate::db::query_scalar(
        "SELECT COUNT(*) FROM vms v JOIN vm_metrics m ON m.vm_id = v.id WHERE m.cpu_percent > 85",
    )
    .fetch_one(pool)
    .await
    .unwrap_or(0);

    let mut hypotheses = Vec::new();

    // A hypothesis is only offered when the data supports it. Words like "slow" or "billing" in a question are
    // not evidence of anything: with no VM above 85% CPU this says nothing and the search fallback answers instead.
    if (ql.contains("slow")
        || ql.contains("latency")
        || ql.contains("billing")
        || ql.contains("payment"))
        && high_cpu_vms > 0
    {
        hypotheses.push(DiagnoseHypothesis {
            title: "Hotspot VMs consuming CPU".into(),
            confidence: 0.65,
            evidence: format!(
                "{high_cpu_vms} VM(s) above 85% CPU; {related_vm_count} VM(s) match the query"
            ),
            action: "Open Zyra SRE on the top consumers; consider rebalancing.".into(),
        });
    }

    if ql.contains("down") || ql.contains("unreachable") || ql.contains("offline") {
        hypotheses.push(DiagnoseHypothesis {
            title: "Host or network path failure".into(),
            confidence: 0.82,
            evidence: "Correlate host state, fence events, and recent migrations.".into(),
            action: "Run Digital Twin impact simulation and check HA policies.".into(),
        });
    }

    if hypotheses.is_empty() {
        let hits = super::knowledge_search::search(pool, q).await?;
        hypotheses.push(DiagnoseHypothesis {
            title: "Infrastructure search correlation".into(),
            confidence: 0.55,
            evidence: format!("{} knowledge hit(s) for query", hits.hits.len()),
            action: "Review linked VMs, tasks, and audit entries in Knowledge tab.".into(),
        });
    }

    let summary = format!(
        "Diagnosis for '{q}' — {} hypothesis(es), {related_vm_count} VM(s), {failed_task_count} failed task(s) in scope",
        hypotheses.len()
    );

    Ok(KnowledgeDiagnosis {
        query: q.into(),
        summary,
        hypotheses,
        related_vm_count,
        failed_task_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_latency_word_alone_is_not_a_diagnosis() {
        let pool = crate::db::testing::pool().await;
        for q in ["payments are slow", "billing latency"] {
            let d = diagnose(&pool, q).await.unwrap();
            assert!(
                d.hypotheses
                    .iter()
                    .all(|h| h.title != "Database or API saturation"),
                "{q}: {:?}",
                d.hypotheses.iter().map(|h| &h.title).collect::<Vec<_>>()
            );
            assert_eq!(d.hypotheses.len(), 1, "{q}");
            assert_eq!(d.hypotheses[0].title, "Infrastructure search correlation");
            assert!(d.hypotheses[0].confidence < 0.6);
        }
    }
}
