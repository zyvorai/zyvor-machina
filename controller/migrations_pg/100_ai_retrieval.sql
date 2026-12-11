-- Semantic retrieval: one embedding vector per indexed item (event-log messages today), stored as a JSON array. The model
-- is named in ai_retrieval_settings; leaving it empty keeps knowledge search keyword-only.
CREATE TABLE ai_embeddings (
    source_kind TEXT NOT NULL,
    source_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    text_hash TEXT NOT NULL,
    snippet TEXT NOT NULL DEFAULT '',
    dim BIGINT NOT NULL,
    vector TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS')),
    PRIMARY KEY (source_kind, source_id)
);

CREATE TABLE ai_retrieval_settings (
    id BIGINT PRIMARY KEY NOT NULL CHECK (id = 1),
    embedding_model TEXT NOT NULL DEFAULT '',
    updated_by TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL DEFAULT (to_char((now() AT TIME ZONE 'utc'), 'YYYY-MM-DD HH24:MI:SS'))
);
INSERT INTO ai_retrieval_settings (id) VALUES (1);
