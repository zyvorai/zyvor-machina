-- Per-call record of every LLM request: which provider and model, what it was for, how many tokens, how long, whether it
-- worked, and what it cost. Metadata only: prompts and responses are never stored here.
CREATE TABLE ai_usage (
    id TEXT NOT NULL PRIMARY KEY,
    created_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS')),
    provider_id TEXT NOT NULL DEFAULT '',
    provider_kind TEXT NOT NULL DEFAULT '',
    model_id TEXT NOT NULL DEFAULT '',
    purpose TEXT NOT NULL DEFAULT '',
    prompt_tokens BIGINT NOT NULL DEFAULT 0,
    completion_tokens BIGINT NOT NULL DEFAULT 0,
    latency_ms BIGINT NOT NULL DEFAULT 0,
    ok BOOLEAN NOT NULL DEFAULT TRUE,
    error TEXT NOT NULL DEFAULT '',
    cost_usd DOUBLE PRECISION NOT NULL DEFAULT 0
);
CREATE INDEX idx_ai_usage_created ON ai_usage (created_at);

-- Price per million tokens, in USD. 0 means free or unknown (a local model).
ALTER TABLE ai_models ADD COLUMN input_cost_per_mtok DOUBLE PRECISION NOT NULL DEFAULT 0;
ALTER TABLE ai_models ADD COLUMN output_cost_per_mtok DOUBLE PRECISION NOT NULL DEFAULT 0;
