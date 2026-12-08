// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use std::collections::HashMap;
use std::process::Command;

use super::detect::find_bin;
use super::types::{ExposureRisk, FirewallBackend, FirewallPosture, FirewallRule, OpenPort};
use crate::LibvirtError;

pub fn scan_open_ports() -> Result<Vec<OpenPort>, LibvirtError> {
    if let Ok(ports) = scan_with_ss() {
        if !ports.is_empty() {
            return Ok(ports);
        }
    }
    scan_proc_net()
}

fn scan_with_ss() -> Result<Vec<OpenPort>, LibvirtError> {
    let output = Command::new(find_bin("ss"))
        .args(["-tulnp"])
        .output()
        .map_err(LibvirtError::map_op("ss -tulnp"))?;
    if !output.status.success() {
        return Err(LibvirtError::Operation("ss failed".into()));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let services = load_services_map();
    let mut ports = Vec::new();
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 5 {
            continue;
        }
        let proto = parts[0].to_lowercase();
        let local = parts[4];
        let (bind, port) = parse_local_addr(local);
        let process = process_names(line);
        let service_name = services
            .get(&port)
            .cloned()
            .unwrap_or_else(|| guess_service(port));
        ports.push(OpenPort {
            port,
            protocol: proto,
            service_name,
            bind_address: bind,
            process,
            allowed_from: vec![],
            risk: ExposureRisk::Safe,
            evidence: vec![],
        });
    }
    Ok(ports)
}

/// `users:(("sshd",pid=1,fd=3),("systemd",pid=1,fd=4))` as `sshd, systemd`.
fn process_names(line: &str) -> Option<String> {
    let users = line.split_once("users:(")?.1;
    let mut names: Vec<&str> = Vec::new();
    for entry in users.split("(\"").skip(1) {
        if let Some((name, _)) = entry.split_once('"') {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    (!names.is_empty()).then(|| names.join(", "))
}

fn scan_proc_net() -> Result<Vec<OpenPort>, LibvirtError> {
    let mut ports = Vec::new();
    for (file, proto) in [("/proc/net/tcp", "tcp"), ("/proc/net/udp", "udp")] {
        let content = std::fs::read_to_string(file)
            .map_err(|e| LibvirtError::Operation(format!("read {file}: {e}")))?;
        for line in content.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 2 {
                continue;
            }
            let local = cols[1];
            let (_, port_hex) = local.split_once(':').unwrap_or(("0", "0"));
            let port = u16::from_str_radix(port_hex, 16).unwrap_or(0);
            if port == 0 {
                continue;
            }
            ports.push(OpenPort {
                port,
                protocol: proto.into(),
                service_name: guess_service(port),
                bind_address: "0.0.0.0".into(),
                process: None,
                allowed_from: vec![],
                risk: ExposureRisk::Safe,
                evidence: vec![],
            });
        }
    }
    Ok(ports)
}

fn parse_local_addr(local: &str) -> (String, u16) {
    if let Some((host, port_str)) = local.rsplit_once(':') {
        let port = port_str.parse().unwrap_or(0);
        let bind = if host.starts_with('[') {
            host.trim_matches(&['[', ']'][..]).to_string()
        } else {
            host.to_string()
        };
        (bind, port)
    } else {
        ("*".into(), 0)
    }
}

fn load_services_map() -> HashMap<u16, String> {
    let mut map = HashMap::new();
    if let Ok(content) = std::fs::read_to_string("/etc/services") {
        for line in content.lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 2 {
                continue;
            }
            let name = parts[0].to_string();
            if let Some(port_proto) = parts[1].split('/').next() {
                if let Ok(port) = port_proto.parse::<u16>() {
                    map.entry(port).or_insert(name);
                }
            }
        }
    }
    map
}

fn guess_service(port: u16) -> String {
    match port {
        22 => "ssh".into(),
        80 => "http".into(),
        443 => "https".into(),
        3306 => "mysql".into(),
        5432 => "postgresql".into(),
        6379 => "redis".into(),
        9090 => "metrics".into(),
        10250 => "kubelet".into(),
        _ => format!("port-{port}"),
    }
}

/// Whether the host firewall drops what no rule allows. Only ufw's rules are read well enough to rely on;
/// with any other backend a port listening publicly is treated as reachable.
fn filters_inbound(posture: &FirewallPosture) -> bool {
    posture.backend == FirewallBackend::Ufw
        && posture.enabled
        && matches!(posture.default_inbound.as_deref(), Some("deny" | "reject"))
}

pub fn enrich_port_exposure(ports: &mut [OpenPort], posture: &FirewallPosture, rules: &[FirewallRule]) {
    let filtered = filters_inbound(posture);
    for port in ports.iter_mut() {
        let public_bind = matches!(port.bind_address.as_str(), "0.0.0.0" | "*" | "::" | "");
        let loopback = port.bind_address.starts_with("127.") || port.bind_address.starts_with("::1");
        let allows: Vec<&FirewallRule> = rules
            .iter()
            .filter(|r| {
                matches!(r.action.as_str(), "allow" | "limit")
                    && r.direction == "inbound"
                    && rule_matches_port(r, port.port, &port.protocol)
            })
            .collect();
        let allowed_any = allows
            .iter()
            .flat_map(|r| &r.sources)
            .any(|s| s == "any" || s == "0.0.0.0/0" || s == "Anywhere");
        port.allowed_from = allows.iter().flat_map(|r| r.sources.clone()).collect();
        port.allowed_from.sort();
        port.allowed_from.dedup();
        if filtered && public_bind && port.allowed_from.is_empty() {
            port.allowed_from.push("Blocked by firewall".into());
        }
        let exposed = !loopback && (allowed_any || (public_bind && !filtered));
        port.risk = classify_port_risk(port.port, exposed);
        // SSH let through a default-deny firewall is how the host is administered: worth a look, not an alarm.
        if filtered && port.port == 22 && port.risk == ExposureRisk::Critical {
            port.risk = ExposureRisk::Warning;
        }
        if port.risk == ExposureRisk::Critical {
            port.evidence.push(format!(
                "{} port {} is exposed broadly",
                port.service_name, port.port
            ));
        }
    }
}

fn rule_matches_port(rule: &FirewallRule, port: u16, proto: &str) -> bool {
    if !matches!(rule.protocol.as_str(), "all" | "") && !proto.starts_with(rule.protocol.as_str()) {
        return false;
    }
    if rule.ports == "*" || rule.ports.is_empty() || rule.ports == proto {
        return true;
    }
    // `22`, `22/tcp`, `80,443` and `6000:6010`.
    let spec = rule.ports.split('/').next().unwrap_or("");
    spec.split(',').any(|part| match part.split_once(':') {
        Some((lo, hi)) => matches!((lo.parse::<u16>(), hi.parse::<u16>()), (Ok(lo), Ok(hi)) if (lo..=hi).contains(&port)),
        None => part.parse::<u16>() == Ok(port),
    })
}

pub fn classify_port_risk(port: u16, exposed: bool) -> ExposureRisk {
    if !exposed {
        ExposureRisk::Safe
    } else if matches!(port, 22 | 3306 | 5432 | 6379 | 27017 | 9200 | 10250 | 3389) {
        ExposureRisk::Critical
    } else if matches!(port, 6443 | 8080 | 9090 | 9100) {
        ExposureRisk::Warning
    } else {
        ExposureRisk::Safe
    }
}

pub fn ports_to_services(ports: &[OpenPort]) -> Vec<super::types::AllowedService> {
    ports
        .iter()
        .map(|p| {
            let allowed_from = if p.allowed_from.is_empty() {
                if p.bind_address == "0.0.0.0" || p.bind_address == "*" {
                    "Anywhere".into()
                } else {
                    "Internal".into()
                }
            } else {
                let mut uniq: Vec<String> = Vec::new();
                for s in &p.allowed_from {
                    if !uniq.iter().any(|u| u.eq_ignore_ascii_case(s)) {
                        uniq.push(s.clone());
                    }
                }
                let any_only = uniq
                    .iter()
                    .all(|s| matches!(s.as_str(), "any" | "0.0.0.0/0" | "Anywhere" | "*"));
                if any_only {
                    "Anywhere".into()
                } else {
                    uniq.join(", ")
                }
            };
            super::types::AllowedService {
                name: p.service_name.clone(),
                port: p.port,
                protocol: p.protocol.clone(),
                allowed_from,
                status: p.risk,
                recommendation: match p.risk {
                    ExposureRisk::Critical => Some(format!(
                        "Restrict {} to application subnet or admin network only",
                        p.service_name
                    )),
                    ExposureRisk::Warning => {
                        Some("Review whether this port should be public".into())
                    }
                    ExposureRisk::Safe => None,
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::firewall::types::StealthLevel;

    fn ufw(enabled: bool) -> FirewallPosture {
        FirewallPosture {
            enabled,
            backend: FirewallBackend::Ufw,
            profile: None,
            stealth_level: StealthLevel::Off,
            default_inbound: enabled.then(|| "deny".to_string()),
            default_outbound: None,
            backend_zone: None,
            status_line: None,
            drift_detected: false,
            last_changed: None,
        }
    }

    fn listening(port: u16, bind: &str) -> OpenPort {
        OpenPort {
            port,
            protocol: "tcp".into(),
            service_name: guess_service(port),
            bind_address: bind.into(),
            process: None,
            allowed_from: vec![],
            risk: ExposureRisk::Safe,
            evidence: vec![],
        }
    }

    fn allow(ports: &str, from: &str) -> FirewallRule {
        FirewallRule {
            id: ports.into(),
            direction: "inbound".into(),
            protocol: "tcp".into(),
            ports: ports.into(),
            sources: vec![from.into()],
            targets: vec![],
            action: "allow".into(),
            temporary: false,
            expires_at: None,
            description: None,
            scope: "host".into(),
            backend_ref: None,
        }
    }

    fn risks(posture: &FirewallPosture, rules: &[FirewallRule]) -> Vec<ExposureRisk> {
        let mut ports = vec![listening(22, "0.0.0.0"), listening(10250, "*"), listening(6443, "::"), listening(5432, "127.0.0.1")];
        enrich_port_exposure(&mut ports, posture, rules);
        ports.into_iter().map(|p| p.risk).collect()
    }

    #[test]
    fn a_default_deny_firewall_decides_what_is_exposed() {
        use ExposureRisk::{Critical, Safe, Warning};
        assert_eq!(risks(&ufw(false), &[]), [Critical, Critical, Warning, Safe]);
        assert_eq!(risks(&ufw(true), &[]), [Safe, Safe, Safe, Safe]);
        assert_eq!(risks(&ufw(true), &[allow("22", "0.0.0.0/0")]), [Warning, Safe, Safe, Safe]);
        assert_eq!(risks(&ufw(true), &[allow("6000:11000", "0.0.0.0/0")]), [Safe, Critical, Warning, Safe]);
        assert_eq!(risks(&ufw(true), &[allow("10250", "10.0.0.0/8")]), [Safe, Safe, Safe, Safe]);
        let nft = FirewallPosture { backend: FirewallBackend::Nftables, ..ufw(true) };
        assert_eq!(risks(&nft, &[]), [Critical, Critical, Warning, Safe]);
    }

    #[test]
    fn process_names_come_without_pids() {
        let line = r#"tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:* users:(("sshd",pid=4,fd=3),("systemd",pid=1,fd=141))   "#;
        assert_eq!(process_names(line).as_deref(), Some("sshd, systemd"));
        assert_eq!(process_names("udp UNCONN 0 0 0.0.0.0:8472 0.0.0.0:*"), None);
    }
}
