-- Default alert: a Kubernetes app with no ready pod.
INSERT OR IGNORE INTO alert_rules (id, name, metric, comparator, threshold, severity, cooldown_minutes, enabled)
VALUES (x'a1e47000000040008000000000000005', 'App down', 'apps_down', 'gt', 0, 'critical', 60, 1);
