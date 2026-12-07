-- Default alert: a Kubernetes app with no ready pod.
INSERT INTO alert_rules (id, name, metric, comparator, threshold, severity, cooldown_minutes, enabled)
VALUES ('a1e47000-0000-4000-8000-000000000005', 'App down', 'apps_down', 'gt', 0, 'critical', 60, TRUE) ON CONFLICT (id) DO NOTHING;
