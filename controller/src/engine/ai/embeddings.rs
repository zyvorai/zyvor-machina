// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Semantic retrieval over the event log. Event messages are embedded through the default provider's OpenAI-style
//! `/v1/embeddings` endpoint (OpenAI, Ollama, vLLM or any compatible server), stored in `ai_embeddings`, and ranked by
//! cosine similarity against the query. With no embedding model set, or on any provider error, knowledge search simply
//! stays keyword-only.
//!
//! Only fleet-wide, non-private sources are indexed. Per-user memory entries are deliberately not: the search endpoint
//! has no user scope, so indexing them would expose one user's notes to another.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::knowledge_search::KnowledgeHit;
use super::providers::ResolvedProvider;
use crate::db::DbPool;

/// New items embedded per reindex call at most.
pub const MAX_REINDEX: usize = 256;
const BATCH: usize = 32;
const SNIPPET_CHARS: usize = 400;
const SCAN_ROWS: i64 = 5000;
/// Below this cosine similarity a hit is noise, not a match.
const MIN_SIMILARITY: f32 = 0.45;

pub async fn embedding_model(pool: &DbPool) -> anyhow::Result<String> {
    Ok(
        crate::db::query_scalar("SELECT embedding_model FROM ai_retrieval_settings WHERE id = 1")
            .fetch_optional(pool)
            .await?
            .unwrap_or_default(),
    )
}

pub async fn set_embedding_model(pool: &DbPool, model: &str, actor: &str) -> anyhow::Result<()> {
    crate::db::query(
        "UPDATE ai_retrieval_settings SET embedding_model = ?, updated_by = ?, updated_at = CURRENT_TIMESTAMP WHERE id = 1",
    )
    .bind(model.trim())
    .bind(actor)
    .execute(pool)
    .await?;
    Ok(())
}

pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let (mut dot, mut na, mut nb) = (0.0f32, 0.0f32, 0.0f32);
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    if na == 0.0 || nb == 0.0 {
        return 0.0;
    }
    (dot / (na.sqrt() * nb.sqrt())).clamp(-1.0, 1.0)
}

pub fn text_hash(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// The `n` vectors of an embeddings response, in input order (providers may return them out of order, tagged by `index`).
pub fn parse_embeddings(v: &Value, n: usize) -> Option<Vec<Vec<f32>>> {
    let data = v["data"].as_array()?;
    if data.len() != n {
        return None;
    }
    let mut out: Vec<Option<Vec<f32>>> = vec![None; n];
    for (pos, item) in data.iter().enumerate() {
        let idx = item["index"].as_u64().map(|i| i as usize).unwrap_or(pos);
        let vec: Option<Vec<f32>> = item["embedding"]
            .as_array()?
            .iter()
            .map(|x| x.as_f64().map(|f| f as f32))
            .collect();
        let slot = out.get_mut(idx)?;
        *slot = Some(vec?);
    }
    out.into_iter().collect()
}

/// A stored item to rank against.
pub struct Stored {
    pub id: String,
    pub snippet: String,
    pub vector: Vec<f32>,
}

/// The `k` most similar items with a similarity of at least `MIN_SIMILARITY`, best first.
pub fn rank<'a>(query: &[f32], items: &'a [Stored], k: usize) -> Vec<(&'a Stored, f32)> {
    let mut scored: Vec<(&Stored, f32)> = items
        .iter()
        .map(|s| (s, cosine(query, &s.vector)))
        .filter(|(_, c)| *c >= MIN_SIMILARITY)
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));
    scored.truncate(k);
    scored
}

async fn embedding_provider(pool: &DbPool) -> anyhow::Result<ResolvedProvider> {
    let resolved = super::providers::resolve_default(pool)
        .await?
        .ok_or_else(|| anyhow::anyhow!("no AI provider is configured"))?;
    if matches!(resolved.kind.as_str(), "anthropic" | "google" | "gemini") {
        anyhow::bail!(
            "the default provider ({}) has no OpenAI-style embeddings endpoint; make an openai, ollama, vllm or openai_compatible provider the default",
            resolved.kind
        );
    }
    super::llm::validate_base_url(&resolved.base_url).map_err(|e| anyhow::anyhow!(e))?;
    Ok(resolved)
}

pub async fn embed(
    resolved: &ResolvedProvider,
    model: &str,
    inputs: &[String],
) -> anyhow::Result<Vec<Vec<f32>>> {
    if inputs.is_empty() {
        return Ok(vec![]);
    }
    let url = super::llm::openai_base(resolved).replace("/chat/completions", "/embeddings");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()?;
    let mut req = client
        .post(url)
        .json(&json!({"model": model, "input": inputs}));
    if !resolved.api_key.is_empty() {
        req = req.bearer_auth(&resolved.api_key);
    }
    if !resolved.org_id.is_empty() {
        req = req.header("OpenAI-Organization", &resolved.org_id);
    }
    let resp = req.send().await?;
    if !resp.status().is_success() {
        anyhow::bail!("the embeddings endpoint returned {}", resp.status());
    }
    let v: Value = resp.json().await?;
    parse_embeddings(&v, inputs.len())
        .ok_or_else(|| anyhow::anyhow!("unexpected response from the embeddings endpoint"))
}

#[derive(Debug, Serialize)]
pub struct ReindexReport {
    pub model: String,
    pub embedded: usize,
    /// Recent events still without a vector after this call (raise the cap or call again).
    pub remaining: usize,
    pub indexed_total: i64,
}

fn clip(s: &str) -> String {
    s.chars().take(SNIPPET_CHARS).collect()
}

/// Embed recent events that have no current vector (or whose text changed). At most `cap` per call.
pub async fn reindex(pool: &DbPool, cap: usize) -> anyhow::Result<ReindexReport> {
    let model = embedding_model(pool).await?;
    if model.is_empty() {
        anyhow::bail!("set an embedding model first (PUT /api/v1/ai/knowledge/retrieval)");
    }
    let provider = embedding_provider(pool).await?;
    let cap = cap.clamp(1, MAX_REINDEX);

    let have: Vec<(String, String)> = crate::db::query_as(
        "SELECT source_id, text_hash FROM ai_embeddings WHERE source_kind = 'event' AND model_id = ?",
    )
    .bind(&model)
    .fetch_all(pool)
    .await?;
    let have: HashMap<String, String> = have.into_iter().collect();

    let events: Vec<(uuid::Uuid, String)> =
        crate::db::query_as("SELECT id, message FROM events ORDER BY created_at DESC LIMIT ?")
            .bind(SCAN_ROWS)
            .fetch_all(pool)
            .await?;
    let todo: Vec<(String, String)> = events
        .into_iter()
        .map(|(id, m)| (id.to_string(), clip(&m)))
        .filter(|(id, text)| {
            !text.trim().is_empty()
                && have.get(id).map(|h| h.as_str()) != Some(text_hash(text).as_str())
        })
        .collect();
    let remaining_total = todo.len();
    let todo: Vec<(String, String)> = todo.into_iter().take(cap).collect();

    let mut embedded = 0;
    for chunk in todo.chunks(BATCH) {
        let texts: Vec<String> = chunk.iter().map(|(_, t)| t.clone()).collect();
        let vectors = embed(&provider, &model, &texts).await?;
        for ((id, text), vec) in chunk.iter().zip(vectors) {
            crate::db::query(
                "INSERT INTO ai_embeddings (source_kind, source_id, model_id, text_hash, snippet, dim, vector)
                 VALUES ('event', ?, ?, ?, ?, ?, ?)
                 ON CONFLICT (source_kind, source_id) DO UPDATE SET model_id = excluded.model_id,
                   text_hash = excluded.text_hash, snippet = excluded.snippet, dim = excluded.dim, vector = excluded.vector",
            )
            .bind(id)
            .bind(&model)
            .bind(text_hash(text))
            .bind(text)
            .bind(vec.len() as i64)
            .bind(serde_json::to_string(&vec)?)
            .execute(pool)
            .await?;
            embedded += 1;
        }
    }
    let indexed_total: i64 =
        crate::db::query_scalar("SELECT COUNT(*) FROM ai_embeddings WHERE source_kind = 'event'")
            .fetch_one(pool)
            .await?;
    Ok(ReindexReport {
        model,
        embedded,
        remaining: remaining_total.saturating_sub(embedded),
        indexed_total,
    })
}

/// Meaning-based hits for `query`. Empty when retrieval is off; an error means the provider failed (callers fall back to
/// keyword hits).
pub async fn semantic_hits(
    pool: &DbPool,
    query: &str,
    k: usize,
) -> anyhow::Result<Vec<KnowledgeHit>> {
    let model = embedding_model(pool).await?;
    if model.is_empty() || query.trim().is_empty() {
        return Ok(vec![]);
    }
    let provider = embedding_provider(pool).await?;
    let q = embed(&provider, &model, &[clip(query)])
        .await?
        .pop()
        .unwrap_or_default();
    let rows: Vec<(String, String, String)> = crate::db::query_as(
        "SELECT source_id, snippet, vector FROM ai_embeddings WHERE source_kind = 'event' AND model_id = ? LIMIT ?",
    )
    .bind(&model)
    .bind(SCAN_ROWS)
    .fetch_all(pool)
    .await?;
    let stored: Vec<Stored> = rows
        .into_iter()
        .filter_map(|(id, snippet, vector)| {
            Some(Stored {
                id,
                snippet,
                vector: serde_json::from_str(&vector).ok()?,
            })
        })
        .collect();
    Ok(rank(&q, &stored, k)
        .into_iter()
        .map(|(s, sim)| KnowledgeHit {
            kind: "event".into(),
            id: s.id.clone(),
            title: s.snippet.chars().take(80).collect(),
            snippet: format!("Similar log entry · {:.0}% match", sim * 100.0),
            score: sim,
            navigate: Some("/platform/events".into()),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_is_scale_free_and_safe() {
        assert!((cosine(&[1.0, 0.0], &[2.0, 0.0]) - 1.0).abs() < 1e-6);
        assert!(cosine(&[1.0, 0.0], &[0.0, 3.0]).abs() < 1e-6);
        assert!((cosine(&[1.0, 1.0], &[-1.0, -1.0]) + 1.0).abs() < 1e-6);
        // mismatched, empty and zero vectors are 0, never NaN
        assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0);
        assert_eq!(cosine(&[], &[]), 0.0);
        assert_eq!(cosine(&[0.0, 0.0], &[1.0, 1.0]), 0.0);
    }

    #[test]
    fn parses_out_of_order_and_rejects_malformed_responses() {
        let v = json!({"data": [{"index": 1, "embedding": [0.0, 1.0]}, {"index": 0, "embedding": [1.0, 0.0]}]});
        assert_eq!(
            parse_embeddings(&v, 2).unwrap(),
            vec![vec![1.0, 0.0], vec![0.0, 1.0]]
        );
        assert!(parse_embeddings(&v, 3).is_none(), "wrong count");
        assert!(
            parse_embeddings(&json!({"data": [{"index": 5, "embedding": [1.0]}]}), 1).is_none(),
            "index out of range"
        );
        assert!(
            parse_embeddings(&json!({"data": [{"embedding": ["x"]}]}), 1).is_none(),
            "non-numeric"
        );
        assert!(parse_embeddings(&json!({"error": "nope"}), 1).is_none());
    }

    fn st(id: &str, v: &[f32]) -> Stored {
        Stored {
            id: id.into(),
            snippet: id.into(),
            vector: v.to_vec(),
        }
    }

    #[test]
    fn ranks_by_similarity_drops_noise_and_is_stable() {
        let items = vec![
            st("far", &[0.0, 1.0]),
            st("near", &[0.9, 0.1]),
            st("same", &[1.0, 0.0]),
            st("tie-b", &[1.0, 0.0]),
        ];
        let hits = rank(&[1.0, 0.0], &items, 10);
        let ids: Vec<&str> = hits.iter().map(|(s, _)| s.id.as_str()).collect();
        assert_eq!(
            ids,
            ["same", "tie-b", "near"],
            "orthogonal item is filtered, ties break by id"
        );
        assert_eq!(rank(&[1.0, 0.0], &items, 1).len(), 1);
    }

    #[test]
    fn hash_changes_with_the_text() {
        assert_eq!(text_hash("a"), text_hash("a"));
        assert_ne!(text_hash("a"), text_hash("b"));
        assert_eq!(text_hash("a").len(), 64);
    }

    #[tokio::test]
    async fn retrieval_is_off_until_a_model_is_set() {
        let pool = crate::db::testing::pool().await;
        assert_eq!(embedding_model(&pool).await.unwrap(), "");
        assert!(semantic_hits(&pool, "disk full", 5)
            .await
            .unwrap()
            .is_empty());
        assert!(reindex(&pool, 10).await.is_err());
        set_embedding_model(&pool, " nomic-embed-text ", "admin")
            .await
            .unwrap();
        assert_eq!(embedding_model(&pool).await.unwrap(), "nomic-embed-text");
    }
}
