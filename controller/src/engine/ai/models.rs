// Copyright 2026 Zyvor AI Labs Private Limited
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Which model is used when none is chosen, replacements for those a vendor
//! has retired or is about to, and what the newer ones need in a request.

use serde_json::{json, Value};

pub const OPENAI_DEFAULT: &str = "gpt-6-luna";
pub const ANTHROPIC_DEFAULT: &str = "claude-sonnet-5-6";

/// Models that think count the thinking against this limit, so leave room.
pub const ANTHROPIC_MAX_TOKENS: u32 = 16000;

/// The model for a provider that has none configured.
pub fn default_model(kind: &str) -> &'static str {
    match kind {
        "anthropic" => ANTHROPIC_DEFAULT,
        "google" | "gemini" => "gemini-3.6-flash",
        "xai" => "grok-4.7",
        k if super::llm::uses_local_endpoint(k) => "llama3",
        _ => OPENAI_DEFAULT,
    }
}

/// The model to ask for. A saved configuration may still name one that no
/// longer answers. Only a vendor's own endpoint is rewritten: others serve
/// whatever names they like.
pub fn current(kind: &str, base_url: &str, model: String) -> String {
    let base = base_url.trim().trim_end_matches('/');
    let own = match kind {
        "openai" => base.is_empty() || base == "https://api.openai.com/v1",
        "anthropic" => base.is_empty() || base == "https://api.anthropic.com",
        "google" | "gemini" => base.is_empty(),
        _ => false,
    };
    if !own {
        return model;
    }
    match model.as_str() {
        // Shuts down on 2027-01-14.
        "gpt-4o-mini" | "gpt-4o-mini-2024-07-18" => OPENAI_DEFAULT.into(),
        // Retired on 2026-06-15.
        "claude-sonnet-4-20250514" => ANTHROPIC_DEFAULT.into(),
        // Shut down on 2026-06-01.
        "gemini-2.0-flash" => "gemini-3.6-flash".into(),
        _ => model,
    }
}

fn reasons(model: &str) -> bool {
    model.starts_with("gpt-5")
        || model.starts_with("gpt-6")
        || model
            .strip_prefix('o')
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// Sets the output limit, and for GPT-6 turns reasoning off, on a Chat
/// Completions body.
pub fn openai_limits(body: &mut Value, model: &str, max_tokens: u32) {
    // OpenAI's reasoning models reject `max_tokens`; many compatible servers
    // know only that one.
    let field = if reasons(model) {
        "max_completion_tokens"
    } else {
        "max_tokens"
    };
    body[field] = json!(max_tokens);
    // GPT-6 takes function tools here only with reasoning off.
    if model.starts_with("gpt-6") {
        body["reasoning_effort"] = json!("none");
    }
}

/// Lets the API answer with another model when this one declines. Returns the
/// beta header to send with it, for the endpoint and model known to accept it.
pub fn anthropic_fallback(
    body: &mut Value,
    base_url: &str,
) -> Option<(&'static str, &'static str)> {
    let base = base_url.trim().trim_end_matches('/');
    let own = base.is_empty() || base == "https://api.anthropic.com";
    if !own || body["model"] != ANTHROPIC_DEFAULT {
        return None;
    }
    body["fallbacks"] = json!("default");
    Some(("anthropic-beta", "server-side-fallback-2026-07-01"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retired_models_are_replaced_only_on_the_vendors_endpoint() {
        let now = |kind, base, model: &str| current(kind, base, model.to_string());
        assert_eq!(now("openai", "", "gpt-4o-mini"), "gpt-6-luna");
        assert_eq!(
            now("anthropic", "", "claude-sonnet-4-20250514"),
            "claude-sonnet-5-6"
        );
        assert_eq!(
            now("openai", "http://proxy/v1", "gpt-4o-mini"),
            "gpt-4o-mini"
        );
        assert_eq!(now("openai_compatible", "", "gpt-4o-mini"), "gpt-4o-mini");
        assert_eq!(default_model("anthropic"), "claude-sonnet-5-6");
        assert_eq!(default_model("vllm"), "llama3");
    }

    #[test]
    fn each_model_gets_the_parameters_it_accepts() {
        let mut body = json!({});
        openai_limits(&mut body, "gpt-6-luna", 7);
        assert_eq!(
            body,
            json!({"max_completion_tokens": 7, "reasoning_effort": "none"})
        );
        let mut body = json!({});
        openai_limits(&mut body, "llama3", 7);
        assert_eq!(body, json!({"max_tokens": 7}));
    }
}
