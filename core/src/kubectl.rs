// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Which program is `kubectl` on this host.
//!
//! Zyvor Kubeza ships no `kubectl` binary: its is `zkube kubectl`, against the server's own
//! cluster. A real `kubectl` on `PATH` still wins.

use std::path::Path;

/// Written by Kubeza (and K3s) on a server node.
const SERVER_KUBECONFIG: &str = "/etc/rancher/k3s/k3s.yaml";

fn choose(
    on_path: impl Fn(&str) -> bool,
    server_node: bool,
) -> (&'static str, &'static [&'static str]) {
    if !on_path("kubectl") && server_node && on_path("zkube") {
        ("zkube", &["kubectl"])
    } else {
        ("kubectl", &[])
    }
}

/// Program and leading arguments to run `kubectl` with.
pub fn program() -> (&'static str, &'static [&'static str]) {
    let path = std::env::var_os("PATH").unwrap_or_default();
    choose(
        |name| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()),
        Path::new(SERVER_KUBECONFIG).exists(),
    )
}

#[cfg(test)]
mod tests {
    use super::choose;

    #[test]
    fn a_real_kubectl_wins() {
        assert_eq!(choose(|_| true, true).0, "kubectl");
    }

    #[test]
    fn kubeza_server_without_kubectl_uses_zkube() {
        let got = choose(|n| n == "zkube", true);
        assert_eq!(got, ("zkube", ["kubectl"].as_slice()));
    }

    #[test]
    fn zkube_without_a_server_cluster_is_not_used() {
        assert_eq!(choose(|n| n == "zkube", false).0, "kubectl");
    }
}
