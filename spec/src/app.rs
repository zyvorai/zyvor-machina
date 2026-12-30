// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! An app: a container image and how many copies of it should be running (`machinactl app apply -f app.yaml`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const APP_MAX_REPLICAS: u32 = 50;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AppSpec {
    pub app: String,
    #[serde(default = "default_project")]
    pub project: String,
    pub image: String,
    #[serde(default = "default_replicas")]
    pub replicas: u32,
    pub resources: AppResources,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub command: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// Ports the container listens on. Recorded only: nothing is published on the host yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<u16>,
}

/// What each copy asks for. The scheduler reserves it and the host enforces it as the limit.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AppResources {
    /// Cores (`0.5`, `2`) or millicores (`"500m"`).
    pub cpu: serde_json::Value,
    /// `"256Mi"` or `"2Gi"`.
    pub memory: String,
}

fn default_project() -> String {
    "default".into()
}

fn default_replicas() -> u32 {
    1
}

impl AppResources {
    pub fn cpu_millis(&self) -> Result<u32, String> {
        let bad = || {
            format!(
                "resources.cpu: expected cores such as 0.5 or \"500m\", got {}",
                self.cpu
            )
        };
        let millis = match &self.cpu {
            serde_json::Value::Number(n) => n.as_f64().ok_or_else(bad)? * 1000.0,
            serde_json::Value::String(s) => match s.strip_suffix('m') {
                Some(m) => m.parse::<u32>().map_err(|_| bad())? as f64,
                None => s.parse::<f64>().map_err(|_| bad())? * 1000.0,
            },
            _ => return Err(bad()),
        };
        if !(50.0..=64_000.0).contains(&millis) {
            return Err("resources.cpu: must be between 0.05 and 64 cores".into());
        }
        Ok(millis.round() as u32)
    }

    pub fn memory_mib(&self) -> Result<u64, String> {
        let bad = || {
            format!(
                "resources.memory: expected a size such as 256Mi or 2Gi, got {:?}",
                self.memory
            )
        };
        let (number, unit) = match (
            self.memory.strip_suffix("Mi"),
            self.memory.strip_suffix("Gi"),
        ) {
            (Some(n), _) => (n, 1),
            (_, Some(n)) => (n, 1024),
            _ => return Err(bad()),
        };
        let mib = number
            .parse::<u64>()
            .map_err(|_| bad())?
            .saturating_mul(unit);
        if !(16..=1024 * 1024).contains(&mib) {
            return Err("resources.memory: must be between 16Mi and 1024Gi".into());
        }
        Ok(mib)
    }
}

/// Lower-case letters, digits and inner hyphens: safe in a container name and, later, a DNS label.
fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}

impl AppSpec {
    /// Parses YAML or JSON and validates it.
    pub fn parse(text: &str) -> Result<Self, String> {
        let spec: AppSpec = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !valid_name(&self.app) {
            return Err("app: use 1-40 lower-case letters, digits or hyphens".into());
        }
        // "." and ".." are resolved away by HTTP clients, so such an app could not be read or deleted by name.
        if self.project.trim().is_empty()
            || matches!(self.project.as_str(), "." | "..")
            || self.project.len() > 64
            || self.project.chars().any(|c| c.is_control() || c == '/')
        {
            return Err(
                "project: must be 1-64 characters without '/', not blank, '.' or '..'".into(),
            );
        }
        if self.image.is_empty()
            || self.image.len() > 512
            || self.image.starts_with('-')
            || self
                .image
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(
                "image: must be an image reference such as docker.io/library/nginx:alpine".into(),
            );
        }
        if self.replicas > APP_MAX_REPLICAS {
            return Err(format!("replicas: at most {APP_MAX_REPLICAS}"));
        }
        self.resources.cpu_millis()?;
        self.resources.memory_mib()?;
        if self.ports.len() > 16 || self.ports.contains(&0) {
            return Err("ports: at most 16, each from 1 to 65535".into());
        }
        for key in self.env.keys() {
            let ok = key
                .bytes()
                .next()
                .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
                && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if !ok {
                return Err(format!("env: {key:?} is not a variable name"));
            }
        }
        Ok(())
    }

    /// Everything a running copy is built from: two specs with the same template differ only in how many copies run.
    /// Sizes are rewritten in one unit, so that `0.5` and `"500m"`, or `1Gi` and `1024Mi`, compare equal.
    pub fn template(&self) -> AppSpec {
        let mut resources = self.resources.clone();
        if let Ok(millis) = resources.cpu_millis() {
            resources.cpu = format!("{millis}m").into();
        }
        if let Ok(mib) = resources.memory_mib() {
            resources.memory = format!("{mib}Mi");
        }
        AppSpec {
            replicas: 0,
            resources,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YAML: &str = "app: web\nproject: shop\nimage: docker.io/library/nginx:alpine\nreplicas: 3\nresources: { cpu: 0.5, memory: 256Mi }\nports: [8080]\nenv: { DB_HOST: db }\n";

    #[test]
    fn parses_an_app_file() {
        let s = AppSpec::parse(YAML).unwrap();
        assert_eq!(
            (s.app.as_str(), s.project.as_str(), s.replicas),
            ("web", "shop", 3)
        );
        assert_eq!(s.resources.cpu_millis().unwrap(), 500);
        assert_eq!(s.resources.memory_mib().unwrap(), 256);
    }

    #[test]
    fn defaults_and_units() {
        let s =
            AppSpec::parse("app: a\nimage: x\nresources: { cpu: 250m, memory: 2Gi }\n").unwrap();
        assert_eq!((s.project.as_str(), s.replicas), ("default", 1));
        assert_eq!(s.resources.cpu_millis().unwrap(), 250);
        assert_eq!(s.resources.memory_mib().unwrap(), 2048);
    }

    #[test]
    fn refuses_what_it_cannot_honour() {
        let err = AppSpec::parse(&format!("{YAML}health: {{ http: /healthz }}\n")).unwrap_err();
        assert!(err.contains("health"), "{err}");
        for bad in [
            "app: Web\nimage: x\nresources: { cpu: 1, memory: 1Gi }",
            "app: a\nimage: '-x'\nresources: { cpu: 1, memory: 1Gi }",
            "app: a\nimage: x\nreplicas: 51\nresources: { cpu: 1, memory: 1Gi }",
            "app: a\nimage: x\nresources: { cpu: 0, memory: 1Gi }",
            "app: a\nimage: x\nresources: { cpu: 1, memory: 1024 }",
            "app: a\nimage: x\nresources: { cpu: 1, memory: 1Gi }\nenv: { '1X': y }",
            "app: a\nimage: x",
        ] {
            assert!(AppSpec::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn template_ignores_the_replica_count() {
        let a = AppSpec::parse(YAML).unwrap();
        let b = AppSpec {
            replicas: 5,
            ..a.clone()
        };
        assert_eq!(a.template(), b.template());
    }
}
