// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use super::FirewallAdapter;
use crate::firewall::detect::run_cmd;
use crate::firewall::types::{FirewallBackend, FirewallPosture, FirewallRule, StealthLevel};
use crate::LibvirtError;

pub struct UfwAdapter;

impl FirewallAdapter for UfwAdapter {
    fn read_posture(&self) -> Result<FirewallPosture, LibvirtError> {
        let status = run_cmd("ufw", &["status", "verbose"]).unwrap_or_else(|_| "inactive".into());
        let enabled = status.contains("Status: active");
        let default_inbound = status
            .lines()
            .find(|l| l.contains("Default:"))
            .and_then(|l| l.split("incoming:").nth(1))
            .map(|s| s.split(',').next().unwrap_or("").trim().to_string());
        let default_outbound = status
            .lines()
            .find(|l| l.contains("Default:"))
            .and_then(|l| l.split("outgoing:").nth(1))
            .map(|s| s.split(',').next().unwrap_or("").trim().to_string());
        let profile = if default_inbound.as_deref() == Some("deny") {
            Some("ProductionServer".into())
        } else if enabled {
            Some("Public".into())
        } else {
            None
        };
        Ok(FirewallPosture {
            enabled,
            backend: FirewallBackend::Ufw,
            profile,
            stealth_level: StealthLevel::Off,
            default_inbound,
            default_outbound,
            backend_zone: None,
            status_line: Some(status.lines().next().unwrap_or("ufw unknown").to_string()),
            drift_detected: false,
            last_changed: None,
        })
    }

    fn read_rules(&self) -> Result<Vec<FirewallRule>, LibvirtError> {
        let numbered = run_cmd("ufw", &["status", "numbered"]).unwrap_or_default();
        let mut rules = Vec::new();
        for line in numbered.lines() {
            if let Some(rule) = parse_rule(line) {
                rules.push(rule);
            }
        }
        Ok(rules)
    }

    fn snapshot_state(&self) -> Result<serde_json::Value, LibvirtError> {
        let status = run_cmd("ufw", &["status", "numbered"]).unwrap_or_default();
        Ok(serde_json::json!({ "numbered": status }))
    }
}

/// Interfaces that only carry traffic from this host's own guests and containers.
const INTERNAL_IFACES: [&str; 8] = ["lo", "virbr", "cni", "flannel", "docker", "br-", "veth", "mc"];

/// One line of `ufw status numbered`: `[ 1] <to>   ALLOW IN   <from>   # comment`.
///
/// A destination this cannot read (an application profile, an address) counts as every port, so an
/// unfamiliar rule never makes an open port look closed.
fn parse_rule(line: &str) -> Option<FirewallRule> {
    let (num, rest) = line.trim().strip_prefix('[')?.split_once(']')?;
    let num: usize = num.trim().parse().ok()?;
    let rest = rest.split('#').next().unwrap_or("");
    let (at, word, action) = [("ALLOW", "allow"), ("LIMIT", "limit"), ("DENY", "deny"), ("REJECT", "reject")]
        .into_iter()
        .find_map(|(word, action)| rest.find(word).map(|at| (at, word, action)))?;
    let to = rest[..at].replace("(v6)", "");
    let mut from = rest[at + word.len()..].trim();
    let mut direction = "inbound";
    for (flag, dir) in [("IN", "inbound"), ("OUT", "outbound"), ("FWD", "forward")] {
        if let Some(tail) = from.strip_prefix(flag) {
            direction = dir;
            from = tail.trim();
        }
    }
    let (to, iface) = match to.split_once(" on ") {
        Some((to, iface)) => (to.trim().to_string(), Some(iface.trim().to_string())),
        None => (to.trim().to_string(), None),
    };
    let spec = to.split_whitespace().last().unwrap_or("");
    let (port, protocol) = spec.split_once('/').unwrap_or((spec, "all"));
    let numeric = !port.is_empty() && port.chars().all(|c| c.is_ascii_digit() || c == ',' || c == ':');
    let source = match iface {
        Some(i) if INTERNAL_IFACES.iter().any(|p| i.starts_with(p)) => format!("on {i}"),
        _ if from.starts_with("Anywhere") => "0.0.0.0/0".to_string(),
        _ => from.split_whitespace().next().unwrap_or("any").to_string(),
    };
    Some(FirewallRule {
        id: format!("ufw-{num}"),
        direction: direction.into(),
        protocol: if numeric && matches!(protocol, "tcp" | "udp") { protocol.into() } else { "all".into() },
        ports: if numeric { port.into() } else { "*".into() },
        sources: vec![source],
        targets: vec![],
        action: action.into(),
        temporary: false,
        expires_at: None,
        description: Some(line.to_string()),
        scope: "host".into(),
        backend_ref: Some(format!("ufw rule {num}")),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_rule;

    fn read(line: &str) -> (String, String, String, String, String) {
        let r = parse_rule(line).unwrap();
        (r.direction, r.action, r.ports, r.protocol, r.sources[0].clone())
    }

    fn rule(d: &str, a: &str, p: &str, proto: &str, from: &str) -> (String, String, String, String, String) {
        (d.into(), a.into(), p.into(), proto.into(), from.into())
    }

    #[test]
    fn reads_the_rule_forms_ufw_prints() {
        assert_eq!(read("[ 1] 22/tcp                     ALLOW IN    Anywhere"), rule("inbound", "allow", "22", "tcp", "0.0.0.0/0"));
        assert_eq!(read("[ 2] 22                         LIMIT IN    Anywhere (v6)"), rule("inbound", "limit", "22", "all", "0.0.0.0/0"));
        assert_eq!(read("[ 3] 80,443/tcp                 ALLOW IN    Anywhere"), rule("inbound", "allow", "80,443", "tcp", "0.0.0.0/0"));
        assert_eq!(read("[ 4] 6000:6010/udp              DENY IN     Anywhere"), rule("inbound", "deny", "6000:6010", "udp", "0.0.0.0/0"));
        assert_eq!(read("[ 5] 5432                       ALLOW IN    10.0.0.0/8   # db"), rule("inbound", "allow", "5432", "all", "10.0.0.0/8"));
        assert_eq!(read("[10] Anywhere on virbr0         ALLOW IN    Anywhere"), rule("inbound", "allow", "*", "all", "on virbr0"));
        assert_eq!(read("[11] Anywhere on eth0           ALLOW IN    Anywhere"), rule("inbound", "allow", "*", "all", "0.0.0.0/0"));
        // An application profile could open anything.
        assert_eq!(read("[12] OpenSSH                    ALLOW IN    Anywhere"), rule("inbound", "allow", "*", "all", "0.0.0.0/0"));
        assert!(parse_rule("Status: active").is_none());
        assert!(parse_rule("     To                         Action      From").is_none());
    }
}

pub fn apply_profile_ops(profile: &str, enable: bool) -> Result<Vec<String>, LibvirtError> {
    let mut ops = Vec::new();
    if enable {
        ops.push("ufw --force enable".into());
    }
    match profile {
        "WebServer" => {
            ops.push("ufw default deny incoming".into());
            ops.push("ufw default allow outgoing".into());
            ops.push("ufw allow 80/tcp".into());
            ops.push("ufw allow 443/tcp".into());
        }
        "DatabaseServer" => {
            ops.push("ufw default deny incoming".into());
            ops.push("ufw allow from 10.0.0.0/8 to any port 5432 proto tcp".into());
        }
        "LockedDown" | "EmergencyIsolation" => {
            ops.push("ufw default deny incoming".into());
            ops.push("ufw default deny outgoing".into());
        }
        "Public" => {
            ops.push("ufw default deny incoming".into());
            ops.push("ufw default allow outgoing".into());
        }
        _ => {
            ops.push("ufw default deny incoming".into());
            ops.push("ufw default allow outgoing".into());
        }
    }
    Ok(ops)
}
