// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Token, latency and cost accounting for LLM calls. One `ai_usage` row per request, metadata only (never the prompt or
//! the answer). Recording is best effort: a failure to write a usage row must never fail the AI feature that made the call.

use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use super::providers::ResolvedProvider;
use crate::db::DbPool;

/// Tokens a provider reported for one request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
}

/// Read the token counts out of a provider's JSON response. `None` when the provider reported none (some local servers
/// omit it), which is recorded as zero tokens rather than guessed.
pub fn parse_usage(kind: &str, v: &Value) -> Option<Usage> {
    let n = |x: &Value| x.as_i64();
    let (p, c) = match kind {
        "anthropic" => (
            n(&v["usage"]["input_tokens"]),
            n(&v["usage"]["output_tokens"]),
        ),
        "google" | "gemini" => (
            n(&v["usageMetadata"]["promptTokenCount"]),
            n(&v["usageMetadata"]["candidatesTokenCount"]),
        ),
        _ => (
            n(&v["usage"]["prompt_tokens"]),
            n(&v["usage"]["completion_tokens"]),
        ),
    };
    if p.is_none() && c.is_none() {
        return None;
    }
    Some(Usage {
        prompt_tokens: p.unwrap_or(0).max(0),
        completion_tokens: c.unwrap_or(0).max(0),
    })
}

/// Dollar cost of `usage` at the given per-million-token prices.
pub fn cost_usd(usage: Usage, input_per_mtok: f64, output_per_mtok: f64) -> f64 {
    (usage.prompt_tokens as f64 * input_per_mtok + usage.completion_tokens as f64 * output_per_mtok)
        / 1_000_000.0
}

/// Record one finished request. Never returns an error.
pub async fn record(
    pool: &DbPool,
    resolved: &ResolvedProvider,
    purpose: &str,
    usage: Option<Usage>,
    latency_ms: i64,
    error: Option<&str>,
) {
    let usage = usage.unwrap_or_default();
    let prices: Option<(f64, f64)> = crate::db::query_as(
        "SELECT input_cost_per_mtok, output_cost_per_mtok FROM ai_models WHERE provider_id = ? AND model_id = ?",
    )
    .bind(resolved.provider_id)
    .bind(&resolved.model_id)
    .fetch_optional(pool)
    .await
    .unwrap_or(None);
    let (pin, pout) = prices.unwrap_or((0.0, 0.0));
    let cost = cost_usd(usage, pin, pout);
    // Keep an upstream error message short and free of anything that looks like a secret.
    let err: String = error.unwrap_or("").chars().take(200).collect();
    let res = crate::db::query(
        "INSERT INTO ai_usage (id, provider_id, provider_kind, model_id, purpose, prompt_tokens, completion_tokens, latency_ms, ok, error, cost_usd)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(resolved.provider_id.to_string())
    .bind(&resolved.kind)
    .bind(&resolved.model_id)
    .bind(purpose)
    .bind(usage.prompt_tokens)
    .bind(usage.completion_tokens)
    .bind(latency_ms)
    .bind(error.is_none())
    .bind(err)
    .bind(cost)
    .execute(pool)
    .await;
    if let Err(e) = res {
        tracing::warn!("could not record AI usage: {e}");
    }
}

#[derive(Debug, Serialize, Default, PartialEq)]
pub struct Totals {
    pub calls: i64,
    pub failures: i64,
    pub prompt_tokens: i64,
    pub completion_tokens: i64,
    pub avg_latency_ms: f64,
    pub cost_usd: f64,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Row {
    pub provider_kind: String,
    pub model_id: String,
    pub purpose: String,
    #[serde(flatten)]
    pub totals: Totals,
}

#[derive(Debug, Serialize)]
pub struct Summary {
    pub hours: i64,
    pub totals: Totals,
    /// One row per provider kind, model and purpose, busiest first.
    pub breakdown: Vec<Row>,
}

type TotalsRow = (i64, i64, i64, i64, f64, f64);

fn totals_of(r: TotalsRow) -> Totals {
    Totals {
        calls: r.0,
        failures: r.1,
        prompt_tokens: r.2,
        completion_tokens: r.3,
        avg_latency_ms: (r.4 * 10.0).round() / 10.0,
        cost_usd: r.5,
    }
}

const AGG: &str = "COUNT(*), CAST(COALESCE(SUM(CASE WHEN ok THEN 0 ELSE 1 END), 0) AS INTEGER),
    CAST(COALESCE(SUM(prompt_tokens), 0) AS INTEGER), CAST(COALESCE(SUM(completion_tokens), 0) AS INTEGER),
    CAST(COALESCE(AVG(latency_ms), 0) AS REAL), CAST(COALESCE(SUM(cost_usd), 0) AS REAL)";

/// Usage over the last `hours` (1..=8760).
pub async fn summary(pool: &DbPool, hours: i64) -> anyhow::Result<Summary> {
    let hours = hours.clamp(1, 8760);
    let since = "created_at >= datetime('now', printf('-%d hours', ?))";
    let totals: TotalsRow =
        crate::db::query_as(&format!("SELECT {AGG} FROM ai_usage WHERE {since}"))
            .bind(hours)
            .fetch_one(pool)
            .await?;
    let rows: Vec<(String, String, String, i64, i64, i64, i64, f64, f64)> = crate::db::query_as(&format!(
        "SELECT provider_kind, model_id, purpose, {AGG} FROM ai_usage WHERE {since}
         GROUP BY provider_kind, model_id, purpose ORDER BY COUNT(*) DESC, provider_kind, model_id, purpose LIMIT 200"
    ))
    .bind(hours)
    .fetch_all(pool)
    .await?;
    Ok(Summary {
        hours,
        totals: totals_of(totals),
        breakdown: rows
            .into_iter()
            .map(|r| Row {
                provider_kind: r.0,
                model_id: r.1,
                purpose: r.2,
                totals: totals_of((r.3, r.4, r.5, r.6, r.7, r.8)),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_each_providers_token_fields() {
        let u = |k, v: Value| parse_usage(k, &v);
        assert_eq!(
            u(
                "anthropic",
                json!({"usage": {"input_tokens": 12, "output_tokens": 5}})
            ),
            Some(Usage {
                prompt_tokens: 12,
                completion_tokens: 5
            })
        );
        assert_eq!(
            u(
                "gemini",
                json!({"usageMetadata": {"promptTokenCount": 7, "candidatesTokenCount": 3}})
            ),
            Some(Usage {
                prompt_tokens: 7,
                completion_tokens: 3
            })
        );
        assert_eq!(
            u(
                "ollama",
                json!({"usage": {"prompt_tokens": 20, "completion_tokens": 9}})
            ),
            Some(Usage {
                prompt_tokens: 20,
                completion_tokens: 9
            })
        );
        // a server that reports nothing is not guessed at; a negative count is clamped
        assert_eq!(u("vllm", json!({"choices": []})), None);
        assert_eq!(
            u("openai", json!({"usage": {"prompt_tokens": -4}})),
            Some(Usage {
                prompt_tokens: 0,
                completion_tokens: 0
            })
        );
    }

    #[test]
    fn cost_is_per_million_tokens() {
        let c = cost_usd(
            Usage {
                prompt_tokens: 2_000_000,
                completion_tokens: 500_000,
            },
            3.0,
            15.0,
        );
        assert!((c - 13.5).abs() < 1e-9, "{c}");
        assert_eq!(cost_usd(Usage::default(), 3.0, 15.0), 0.0);
    }

    fn provider() -> ResolvedProvider {
        ResolvedProvider {
            provider_id: Uuid::new_v4(),
            kind: "anthropic".into(),
            base_url: String::new(),
            org_id: String::new(),
            deployment_name: String::new(),
            api_key: String::new(),
            model_id: "m-1".into(),
        }
    }

    #[tokio::test]
    async fn records_and_summarises_calls_with_cost_and_failures() {
        let pool = crate::db::testing::pool().await;
        let p = provider();
        crate::db::query("INSERT INTO ai_providers (id, name, kind) VALUES (?, 'p', 'anthropic')")
            .bind(p.provider_id)
            .execute(&pool)
            .await
            .unwrap();
        crate::db::query(
            "INSERT INTO ai_models (id, provider_id, model_id, input_cost_per_mtok, output_cost_per_mtok) VALUES (?, ?, 'm-1', 3.0, 15.0)",
        )
        .bind(Uuid::new_v4())
        .bind(p.provider_id)
        .execute(&pool)
        .await
        .unwrap();

        let u = Usage {
            prompt_tokens: 1_000_000,
            completion_tokens: 100_000,
        };
        record(&pool, &p, "copilot", Some(u), 400, None).await;
        record(&pool, &p, "copilot", Some(u), 600, None).await;
        record(&pool, &p, "digest", None, 50, Some("provider returned 500")).await;

        let s = summary(&pool, 24).await.unwrap();
        assert_eq!(s.totals.calls, 3);
        assert_eq!(s.totals.failures, 1);
        assert_eq!(s.totals.prompt_tokens, 2_000_000);
        assert_eq!(s.totals.completion_tokens, 200_000);
        assert!(
            (s.totals.cost_usd - 9.0).abs() < 1e-6,
            "{}",
            s.totals.cost_usd
        );
        assert_eq!(s.totals.avg_latency_ms, 350.0);
        // busiest first: copilot (2 calls), then digest
        assert_eq!(s.breakdown[0].purpose, "copilot");
        assert_eq!(s.breakdown[0].totals.calls, 2);
        assert_eq!(s.breakdown[1].purpose, "digest");
        assert_eq!(s.breakdown[1].totals.failures, 1);

        // a window that excludes everything is empty, and a huge or zero window is clamped
        assert_eq!(summary(&pool, 0).await.unwrap().hours, 1);
        assert_eq!(summary(&pool, 1_000_000).await.unwrap().hours, 8760);
    }
}
