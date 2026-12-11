// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Scored evaluation of the deterministic AI engines against fixed scenarios, so a change to a threshold, a keyword list
//! or a weight shows up as a lost case instead of a surprise on a real fleet. No model, network or database is involved.
//!
//! A case marked `known_gap` records a weakness that is understood but not yet fixed: it must still fail. If it starts
//! passing, this test fails until the flag is removed, so the list of gaps cannot go stale.
//!
//! Run `cargo test -p machina-controller --test ai_eval -- --nocapture` to print the scorecard.

use machina_bpf::api::{
    BlackBoxEvent, BlackBoxIncident, BlackBoxIncidentStatus, NetHealth, ScxStatus, VmIntelReport,
};
use machina_controller::engine::ai::blackbox_rca::score;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// `Default` of `T` with the fields in `over` replaced (objects merge recursively, everything else replaces).
fn overlay<T: Default + Serialize + DeserializeOwned>(over: Option<&Value>) -> Option<T> {
    fn merge(base: &mut Value, over: &Value) {
        match (base, over) {
            (Value::Object(b), Value::Object(o)) => {
                for (k, v) in o {
                    merge(b.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
            (b, o) => *b = o.clone(),
        }
    }
    let over = over?;
    let mut v = serde_json::to_value(T::default()).unwrap();
    merge(&mut v, over);
    Some(serde_json::from_value(v).expect("fixture does not match the type"))
}

struct Outcome {
    name: String,
    expected: String,
    got: String,
    confidence: f64,
    pass: bool,
    known_gap: Option<String>,
}

fn run_case(c: &Value) -> Outcome {
    let name = c["name"].as_str().unwrap().to_string();
    let events: Vec<BlackBoxEvent> = c
        .get("events")
        .map(|e| serde_json::from_value(e.clone()).expect("events"))
        .unwrap_or_default();
    let incident = BlackBoxIncident {
        vm: "db".into(),
        status: BlackBoxIncidentStatus {
            id: "eval-1".into(),
            triggered_at: "2026-10-07T00:00:10Z".into(),
            frozen: true,
            events: events.len(),
            ..Default::default()
        },
        events,
    };
    let intel: Option<VmIntelReport> = overlay(c.get("intel"));
    let net: Option<NetHealth> = overlay(c.get("net"));
    let scx: Option<ScxStatus> = overlay(c.get("scx"));
    let r = score(
        "db",
        "h1",
        "host1",
        incident,
        intel.as_ref(),
        net.as_ref(),
        scx.as_ref(),
    );

    let expected = c["expect"].as_str().unwrap().to_string();
    let none = r.root_cause.starts_with("No dominant");
    let got = if none {
        "none".to_string()
    } else {
        r.hypotheses[0].id.clone()
    };
    let mut pass = got == expected;
    if let Some(min) = c.get("min_confidence").and_then(|x| x.as_f64()) {
        pass &= r.confidence >= min;
    }
    if expected == "none" {
        pass &= r.confidence <= 0.3;
    }
    Outcome {
        name,
        expected,
        got,
        confidence: r.confidence,
        pass,
        known_gap: c
            .get("known_gap")
            .and_then(|x| x.as_str())
            .map(String::from),
    }
}

#[test]
fn blackbox_rca_eval_set() {
    let doc: Value = serde_json::from_str(include_str!("ai_eval/blackbox_rca.json")).unwrap();
    let outcomes: Vec<Outcome> = doc["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(run_case)
        .collect();

    println!("\nBlack Box root cause: {} cases", outcomes.len());
    for o in &outcomes {
        let tag = match (o.pass, &o.known_gap) {
            (true, None) => "pass",
            (false, Some(_)) => "known gap",
            (true, Some(_)) => "FIXED? remove known_gap",
            (false, None) => "FAIL",
        };
        println!(
            "  [{tag:>9}] {:<62} expected {:<22} got {:<22} conf {:.2}",
            o.name, o.expected, o.got, o.confidence
        );
    }
    let graded: Vec<&Outcome> = outcomes.iter().filter(|o| o.known_gap.is_none()).collect();
    let passed = graded.iter().filter(|o| o.pass).count();
    println!(
        "  accuracy {passed}/{} on cases without a known gap; {} known gaps",
        graded.len(),
        outcomes.len() - graded.len()
    );

    let regressions: Vec<_> = outcomes
        .iter()
        .filter(|o| !o.pass && o.known_gap.is_none())
        .map(|o| o.name.as_str())
        .collect();
    assert!(
        regressions.is_empty(),
        "eval cases that no longer pass: {regressions:?}"
    );
    let stale: Vec<_> = outcomes
        .iter()
        .filter(|o| o.pass && o.known_gap.is_some())
        .map(|o| o.name.as_str())
        .collect();
    assert!(
        stale.is_empty(),
        "known_gap cases that now pass (remove the flag): {stale:?}"
    );

    // when the engine is confident it should be right: no wrong answer may report high confidence
    let confidently_wrong: Vec<_> = outcomes
        .iter()
        .filter(|o| !o.pass && o.confidence >= 0.7)
        .map(|o| o.name.as_str())
        .collect();
    assert!(
        confidently_wrong.is_empty(),
        "wrong but confident: {confidently_wrong:?}"
    );
}
