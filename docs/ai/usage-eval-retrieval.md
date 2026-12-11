# AI usage, evaluation and retrieval

Three small pieces that make the AI features measurable and easier to trust. All are off the hot path: none of them
changes what a VM, a host or the fleet does.

## Usage and cost

Every model call is recorded in `ai_usage`: provider, model, what it was for (`agent`, `llm:infrastructure`, ...), tokens in
and out, latency, whether it worked, and the cost. **Prompts and answers are never stored.** Recording is best effort and
cannot fail the feature that made the call.

- `GET /api/v1/ai/usage?hours=24` (operator) returns totals and a breakdown by provider kind, model and purpose.
  The window is 1 to 8760 hours.
- Platform → AI Providers shows the same numbers under **Usage and cost**.
- Cost needs a price: `PUT /api/v1/ai/providers/{id}/models/{model}/price` with
  `{"input_per_mtok": 3.0, "output_per_mtok": 15.0}` (admin, USD per million tokens, 0 to 100000). The model is registered if it has not been seen before, so
  a model that appears in usage can always be priced. A model with no price
  costs 0, which is right for a local model and shows as a dash in the UI. The price in force when a call is made is
  stored on its row, so changing a price does not rewrite history.
- Tokens come from the provider's own `usage` field (Anthropic, Google and OpenAI-style servers). A server that reports
  none is recorded as 0 tokens, not estimated.

## Evaluation set

`controller/tests/ai_eval.rs` scores the deterministic AI engines against fixed scenarios in
`controller/tests/ai_eval/*.json`. No model, network or database is involved, so it runs in a normal `cargo test`.
Today it covers the Black Box root-cause ranking: single causes (storage, scheduler, memory, network, security),
competing causes, and traps such as routine events that must not become a diagnosis.

```
cargo test -p machina-controller --test ai_eval -- --nocapture    # prints a scorecard
```

A case marked `known_gap` records a weakness that is understood but not fixed. It must still fail; when a fix makes it
pass, the run fails until the flag is removed, so the list cannot go stale. The run also fails if the engine is wrong
with high confidence.

To add a scenario, append a case to the JSON file: a frozen incident (`events`), optional `intel`, `net` and `scx`
overrides, and the expected top hypothesis (or `"none"`).

## Semantic search over the event log

Knowledge search (`POST /api/v1/ai/knowledge/search`) matches names and text. With an embedding model set it also finds
event-log entries by meaning ("disk almost full" finds "pool at 97 %").

1. Make a provider that serves an OpenAI-style `/v1/embeddings` endpoint the default (OpenAI, Ollama, vLLM or any
   compatible server). Anthropic and Google providers are not used for embeddings.
2. `PUT /api/v1/ai/knowledge/retrieval` with `{"embedding_model": "nomic-embed-text"}` (admin). An empty value turns it
   off again.
3. `POST /api/v1/ai/knowledge/reindex?limit=64` (admin) embeds recent events that have no vector yet; call it again
   while `remaining` is above 0. `GET /api/v1/ai/knowledge/retrieval` shows the model and how many events are indexed.

If the embedding model is unset or the provider fails, search quietly stays keyword-only. Only event-log messages are
indexed. Per-user memory is not: the search endpoint has no user scope, so indexing it would leak one user's notes to
another. Documentation is not indexed.
