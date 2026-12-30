// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Adversarial tests for the apps reconcile loop: a simulated fleet driven through [`reconcile`].

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::db::testing::pool;

const A: Uuid = Uuid::from_u128(1);
const B: Uuid = Uuid::from_u128(2);
const C: Uuid = Uuid::from_u128(3);

#[derive(Default, Clone)]
struct Host {
    down: bool,
    refuses: bool,
    /// copy -> (name, state)
    containers: BTreeMap<Uuid, (String, String)>,
}

struct World {
    pool: DbPool,
    owner: String,
    hosts: BTreeMap<Uuid, Host>,
    starts: Starts,
    history: History,
    now: i64,
    cpus: u32,
    memory: i64,
    last: Actions,
}

impl World {
    async fn new(ids: &[Uuid], cpus: u32, memory: i64) -> World {
        let pool = pool().await;
        for (i, id) in ids.iter().enumerate() {
            crate::db::query(
                "INSERT INTO hosts (id, hostname, state, memory_total_mib, memory_used_mib) VALUES (?, ?, 'online', ?, 0)",
            )
            .bind(*id)
            .bind(format!("host{i}"))
            .bind(memory)
            .execute(&pool)
            .await
            .unwrap();
        }
        let owner = owner_id(&pool).await.unwrap();
        World {
            owner,
            hosts: ids.iter().map(|i| (*i, Host::default())).collect(),
            starts: Starts::default(),
            history: History::default(),
            now: 1000,
            cpus,
            memory,
            last: Actions::default(),
            pool,
        }
    }

    fn observe(&self) -> Vec<Observation> {
        self.hosts
            .iter()
            .filter(|(_, h)| !h.down)
            .map(|(id, h)| Observation {
                host_id: *id,
                cpu_count: self.cpus,
                memory_total_mib: self.memory as u64,
                containers: h
                    .containers
                    .iter()
                    .map(|(copy, (name, state))| Seen {
                        name: name.clone(),
                        copy_id: *copy,
                        owner: self.owner.clone(),
                        state: state.clone(),
                    })
                    .collect(),
            })
            .collect()
    }

    /// One look, then everything it asked for is carried out at once, the way `tick` does it.
    async fn tick(&mut self) {
        self.now += TICK_SECS as i64;
        let seen = self.observe();
        let actions = reconcile(&self.pool, &seen, &self.starts, &mut self.history, self.now)
            .await
            .expect("reconcile");
        for (host, name) in &actions.remove {
            let h = self.hosts.get_mut(host).unwrap();
            if !h.down {
                h.containers.retain(|_, (n, _)| n != name);
            }
        }
        for a in &actions.apply {
            let h = self.hosts.get_mut(&a.host_id).unwrap();
            if h.down || h.refuses || a.spec.image.starts_with("bad") {
                crate::db::query(
                    "UPDATE app_copies SET state = 'failed', last_error = ? WHERE id = ?",
                )
                .bind(format!("cannot start {}", a.spec.image))
                .bind(a.copy_id)
                .execute(&self.pool)
                .await
                .unwrap();
                *self.starts.failures.entry(a.copy_id).or_default() += 1;
            } else {
                h.containers
                    .insert(a.copy_id, (a.name.clone(), "running".into()));
                self.starts.failures.remove(&a.copy_id);
            }
        }
        self.last = actions;
    }

    async fn run(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.tick().await;
        }
    }

    async fn rows(&self) -> Vec<CopyRow> {
        crate::db::query_as(&format!("{COPY_SELECT} ORDER BY created_at, id"))
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    async fn apps(&self) -> Vec<AppRow> {
        crate::db::query_as(&format!("{APP_SELECT} ORDER BY project, name"))
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }

    async fn apply(&self, yaml: &str) -> (Uuid, i64) {
        upsert(&self.pool, &AppSpec::parse(yaml).expect("spec"))
            .await
            .unwrap()
    }

    fn running(&self) -> usize {
        self.hosts
            .values()
            .flat_map(|h| h.containers.values())
            .filter(|c| c.1 == "running")
            .count()
    }
}

fn yaml(project: &str, replicas: u32, image: &str, cpu: &str, memory: &str) -> String {
    format!(
        "app: web\nproject: {project}\nimage: {image}\nreplicas: {replicas}\nresources: {{ cpu: {cpu}, memory: {memory} }}\n"
    )
}

fn web(replicas: u32, image: &str) -> String {
    yaml("default", replicas, image, "0.5", "256Mi")
}

fn ids(rows: &[CopyRow]) -> BTreeSet<Uuid> {
    rows.iter().map(|r| r.id).collect()
}

// ---- zero replicas, scale and spec changes ----

#[tokio::test]
async fn zero_replicas_from_the_start_places_nothing_and_has_no_status() {
    let mut w = World::new(&[A], 8, 8192).await;
    w.apply(&web(0, "nginx")).await;
    w.run(5).await;
    assert!(w.rows().await.is_empty());
    assert_eq!(w.apps().await[0].status_message, "");
}

#[tokio::test]
async fn scaling_to_zero_in_the_middle_of_a_rollout_removes_everything() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(3).await;
    w.apply(&web(3, "nginx:2")).await;
    w.run(2).await;
    assert_eq!(w.rows().await.len(), 4);
    w.apply(&web(0, "nginx:2")).await;
    w.run(2).await;
    assert!(w.rows().await.is_empty());
    assert_eq!(w.running(), 0);
    assert_eq!(w.apps().await[0].status_message, "");
}

#[tokio::test]
async fn a_second_new_version_during_a_rollout_converges() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(3).await;
    w.apply(&web(3, "nginx:2")).await;
    w.run(4).await;
    w.apply(&web(3, "nginx:3")).await;
    w.run(100).await;
    let rows = w.rows().await;
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.generation == 3));
    assert_eq!(w.running(), 3);
    assert_eq!(w.apps().await[0].status_message, "");
}

#[tokio::test]
async fn a_rollout_never_drops_below_the_wanted_count_when_there_is_room() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(3).await;
    w.apply(&web(3, "nginx:2")).await;
    for _ in 0..80 {
        w.tick().await;
        assert!(
            w.running() >= 3,
            "only {} running at {}",
            w.running(),
            w.now
        );
        assert!(w.rows().await.len() <= 4);
    }
    assert!(w.rows().await.iter().all(|r| r.generation == 2));
}

/// Docs: "apply the old file again" is how to roll back. The healthy copies already are that file.
#[tokio::test]
async fn reverting_a_failed_rollout_leaves_the_healthy_copies_alone() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(3).await;
    let healthy = ids(&w.rows().await);
    w.apply(&web(3, "bad:2")).await;
    w.run(10).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(100).await;
    assert_eq!(
        ids(&w.rows().await),
        healthy,
        "identical containers were replaced"
    );
}

/// Docs: "replaces copies one at a time" and "while the new version is unproven, old copies that stop are started again
/// as they were". Here the old containers are briefly down (engine restart, host reboot) when a bad version is applied.
#[tokio::test]
async fn copies_that_are_down_when_a_version_is_applied_are_not_all_moved_to_it_at_once() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(3).await;
    for h in w.hosts.values_mut() {
        for c in h.containers.values_mut() {
            c.1 = "exited".into();
        }
    }
    w.apply(&web(3, "bad:2")).await;
    w.run(20).await;
    let rows = w.rows().await;
    let new = rows.iter().filter(|r| r.generation == 2).count();
    assert!(
        new <= 1,
        "{new} of 3 copies are on the unproven version, {} running",
        w.running()
    );
}

#[tokio::test]
async fn a_rollout_over_stopped_copies_goes_one_at_a_time_and_finishes() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(3, "nginx:1")).await;
    w.run(3).await;
    for h in w.hosts.values_mut() {
        for c in h.containers.values_mut() {
            c.1 = "exited".into();
        }
    }
    w.apply(&web(3, "nginx:2")).await;
    w.tick().await;
    let new = w.rows().await.iter().filter(|r| r.generation == 2).count();
    assert_eq!(new, 1);
    w.run(100).await;
    let rows = w.rows().await;
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|r| r.generation == 2));
    assert_eq!(w.running(), 3);
}

#[tokio::test]
async fn stopped_copies_are_not_removed_for_a_version_that_fits_nowhere() {
    let mut w = World::new(&[A, B], 8, HEADROOM_MIB + 600).await;
    w.apply(&web(2, "nginx:1")).await;
    w.run(3).await;
    let old = ids(&w.rows().await);
    for h in w.hosts.values_mut() {
        for c in h.containers.values_mut() {
            c.1 = "exited".into();
        }
    }
    w.apply(&yaml("default", 2, "nginx:2", "0.5", "4Gi")).await;
    w.run(30).await;
    assert_eq!(ids(&w.rows().await), old);
    assert_eq!(w.running(), 2);
    assert!(w.apps().await[0].status_message.starts_with("waiting:"));
}

#[tokio::test]
async fn the_same_size_spelled_differently_is_not_a_new_version() {
    let w = World::new(&[A], 8, 8192).await;
    let mut got = Vec::new();
    for (cpu, memory) in [
        ("0.5", "1Gi"),
        ("500m", "1Gi"),
        ("0.50", "1024Mi"),
        ("'0.5'", "1Gi"),
    ] {
        got.push(w.apply(&yaml("default", 2, "nginx", cpu, memory)).await.1);
    }
    assert_eq!(
        got,
        vec![1, 1, 1, 1],
        "generation after each equivalent file"
    );
}

#[tokio::test]
async fn whole_cores_written_with_a_decimal_point_are_not_a_new_version() {
    let w = World::new(&[A], 8, 8192).await;
    w.apply(&yaml("default", 1, "nginx", "1", "1Gi")).await;
    assert_eq!(
        w.apply(&yaml("default", 1, "nginx", "1.0", "1Gi")).await.1,
        1
    );
}

// ---- no room ----

#[tokio::test]
async fn the_waiting_status_clears_after_scaling_back_down() {
    let mut w = World::new(&[A], 1, 8192).await;
    w.apply(&web(5, "nginx")).await;
    w.run(3).await;
    assert_eq!(w.rows().await.len(), 2);
    assert!(w.apps().await[0].status_message.starts_with("waiting:"));
    w.apply(&web(2, "nginx")).await;
    w.run(2).await;
    assert_eq!(w.apps().await[0].status_message, "");
}

#[tokio::test]
async fn the_waiting_status_reads_the_cpu_without_json_quotes() {
    let mut w = World::new(&[A], 1, 8192).await;
    w.apply(&yaml("default", 1, "nginx", "2000m", "256Mi"))
        .await;
    w.run(1).await;
    assert_eq!(
        w.apps().await[0].status_message,
        "waiting: no answering host has 2000m CPU and 256Mi memory free"
    );
}

#[tokio::test]
async fn a_version_that_fits_nowhere_leaves_the_old_one_running() {
    let mut w = World::new(&[A, B], 8, HEADROOM_MIB + 600).await;
    w.apply(&web(2, "nginx:1")).await;
    w.run(3).await;
    let old = ids(&w.rows().await);
    w.apply(&yaml("default", 2, "nginx:2", "0.5", "4Gi")).await;
    w.run(30).await;
    assert_eq!(ids(&w.rows().await), old);
    assert_eq!(w.running(), 2);
    assert!(w.apps().await[0].status_message.starts_with("waiting:"));
}

// ---- host flapping ----

#[tokio::test]
async fn a_host_that_answers_within_every_grace_period_keeps_its_copies() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(2, "nginx")).await;
    w.run(3).await;
    let before = ids(&w.rows().await);
    for i in 0..300 {
        w.hosts.get_mut(&B).unwrap().down = i % 11 != 10;
        w.tick().await;
    }
    assert_eq!(ids(&w.rows().await), before);
}

#[tokio::test]
async fn a_host_that_goes_and_returns_repeatedly_leaves_no_extra_containers() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(4, "nginx")).await;
    w.run(3).await;
    for _ in 0..8 {
        w.hosts.get_mut(&B).unwrap().down = true;
        w.run(20).await;
        assert_eq!(w.rows().await.len(), 4);
        w.hosts.get_mut(&B).unwrap().down = false;
        w.run(3).await;
        assert_eq!(w.running(), 4);
    }
}

#[tokio::test]
async fn a_rollout_finishes_after_the_only_other_host_dies_in_the_middle() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(4, "nginx:1")).await;
    w.run(3).await;
    w.apply(&web(4, "nginx:2")).await;
    w.run(20).await;
    w.hosts.get_mut(&B).unwrap().down = true;
    w.run(120).await;
    let rows = w.rows().await;
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.generation == 2 && r.host_id == A));
    assert_eq!(w.apps().await[0].status_message, "");
}

// ---- failed starts and moves ----

#[tokio::test]
async fn a_copy_is_not_bounced_back_to_a_host_that_just_failed_it() {
    let mut w = World::new(&[A, B, C], 8, 8192).await;
    for h in w.hosts.values_mut() {
        h.refuses = true;
    }
    w.apply(&web(1, "nginx")).await;
    let mut visited: Vec<(i64, Uuid)> = Vec::new();
    for _ in 0..100 {
        w.tick().await;
        let rows = w.rows().await;
        assert_eq!(rows.len(), 1);
        if visited.last().map(|v| v.1) != Some(rows[0].host_id) {
            visited.push((w.now, rows[0].host_id));
        }
    }
    for (i, (t, h)) in visited.iter().enumerate() {
        for (t2, h2) in &visited[i + 1..] {
            // h was left at the time of the next visit; it may not be chosen again for AVOID_SECS.
            let left = visited[i + 1].0;
            assert!(
                h != h2 || t2 - left >= AVOID_SECS,
                "{t} {h} revisited at {t2}: {visited:?}"
            );
        }
    }
}

#[tokio::test]
async fn the_last_error_goes_once_the_copy_runs() {
    let mut w = World::new(&[A], 8, 8192).await;
    w.hosts.get_mut(&A).unwrap().refuses = true;
    w.apply(&web(1, "nginx")).await;
    w.run(2).await;
    assert!(w.apps().await[0].status_message.contains("last error"));
    w.hosts.get_mut(&A).unwrap().refuses = false;
    w.run(80).await;
    assert_eq!(w.apps().await[0].status_message, "");
    assert_eq!(w.rows().await[0].last_error, "");
}

/// The agent reports `unknown` for engine states it does not map (Podman "stopping", for one). The controller uses the
/// same word for a silent host.
#[tokio::test]
async fn a_container_in_an_unmapped_state_still_moves_after_failed_starts() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    w.apply(&web(1, "nginx")).await;
    w.run(2).await;
    let first = w.rows().await[0].host_id;
    let h = w.hosts.get_mut(&first).unwrap();
    h.refuses = true;
    for c in h.containers.values_mut() {
        c.1 = "unknown".into();
    }
    w.run(200).await;
    assert_ne!(
        w.rows().await[0].host_id,
        first,
        "attempts: {}",
        w.rows().await[0].attempts
    );
}

// ---- names across projects, delete and re-create ----

#[tokio::test]
async fn the_same_name_in_two_projects_stays_two_apps() {
    let mut w = World::new(&[A, B], 8, 8192).await;
    let (a, _) = w.apply(&yaml("one", 2, "nginx", "0.5", "256Mi")).await;
    let (b, _) = w.apply(&yaml("two", 2, "redis", "0.5", "256Mi")).await;
    assert_ne!(a, b);
    w.run(3).await;
    let names: BTreeSet<String> = w
        .hosts
        .values()
        .flat_map(|h| h.containers.values().map(|c| c.0.clone()))
        .collect();
    assert_eq!(names.len(), 4);
    assert!(delete(&w.pool, "one", "web").await.unwrap());
    w.run(2).await;
    assert_eq!(w.running(), 2);
    assert!(w.rows().await.iter().all(|r| r.app_id == b));
}

#[tokio::test]
async fn an_app_deleted_and_applied_again_between_ticks_replaces_the_containers() {
    let mut w = World::new(&[A], 8, 8192).await;
    w.apply(&web(2, "nginx")).await;
    w.run(3).await;
    let old = ids(&w.rows().await);
    delete(&w.pool, "default", "web").await.unwrap();
    w.apply(&web(2, "nginx")).await;
    w.run(2).await;
    let have: BTreeSet<Uuid> = w.hosts[&A].containers.keys().copied().collect();
    assert_eq!(have, ids(&w.rows().await));
    assert!(have.is_disjoint(&old));
}

/// One app whose stored spec this build cannot read (for instance written by a newer controller) should not stop the rest.
#[tokio::test]
async fn one_unreadable_app_does_not_stop_the_others() {
    let mut w = World::new(&[A], 8, 8192).await;
    w.apply(&yaml("a-first", 1, "nginx", "0.5", "256Mi")).await;
    w.apply(&yaml("b-second", 1, "nginx", "0.5", "256Mi")).await;
    crate::db::query("UPDATE apps SET spec_json = '{}' WHERE project = 'a-first'")
        .execute(&w.pool)
        .await
        .unwrap();
    let seen = w.observe();
    let out = reconcile(&w.pool, &seen, &Starts::default(), &mut w.history, 2000).await;
    assert!(out.is_ok(), "{:?}", out.err());
}

// ---- random chaos ----

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % n
    }
}

/// `CHAOS_SEEDS` sets how many runs; the default keeps CI fast.
///
/// Random scaling, new versions, reverts, deletes, dead containers, silent and refusing hosts. After every tick the
/// bounds must hold; once the chaos stops the fleet must settle.
async fn chaos(
    seed: u64,
    ids_: &[Uuid],
    cpus: u32,
    memory: i64,
    max_replicas: u64,
) -> Result<(), String> {
    let mut rng = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15));
    let mut w = World::new(ids_, cpus, memory).await;
    let projects = ["p1", "p2"];
    let images = ["nginx:1", "nginx:2", "nginx:3", "bad:1"];
    let mut log = Vec::new();
    for p in projects {
        w.apply(&yaml(p, 2, "nginx:1", "0.5", "256Mi")).await;
    }
    for step in 0..250 {
        let p = projects[rng.below(2) as usize];
        let h = ids_[rng.below(ids_.len() as u64) as usize];
        match rng.below(14) {
            0 => {
                let n = rng.below(max_replicas + 1) as u32;
                let i = images[rng.below(4) as usize];
                w.apply(&yaml(p, n, i, "0.5", "256Mi")).await;
                log.push(format!("{step} apply {p} x{n} {i}"));
            }
            1 => {
                let host = w.hosts.get_mut(&h).unwrap();
                host.down = !host.down;
                log.push(format!("{step} down={} {h}", host.down));
            }
            2 => {
                let host = w.hosts.get_mut(&h).unwrap();
                host.refuses = !host.refuses;
                log.push(format!("{step} refuses={} {h}", host.refuses));
            }
            3 => {
                let host = w.hosts.get_mut(&h).unwrap();
                let state = ["exited", "restarting", "created", "dead"][rng.below(4) as usize];
                for c in host.containers.values_mut() {
                    if rng.below(2) == 0 {
                        c.1 = state.into();
                    }
                }
                log.push(format!("{step} {state} {h}"));
            }
            4 if rng.below(5) == 0 => {
                delete(&w.pool, p, "web").await.unwrap();
                log.push(format!("{step} delete {p}"));
            }
            5 => w.now += rng.below(700) as i64,
            _ => {}
        }
        w.tick().await;
        let fail = |what: String| {
            Err(format!(
                "seed {seed} step {step}: {what}\n{}",
                log.join("\n")
            ))
        };
        let rows = w.rows().await;
        for app in w.apps().await {
            let have = rows.iter().filter(|r| r.app_id == app.id).count() as i64;
            if have > app.replicas + 1 {
                return fail(format!(
                    "{} has {have} rows for {} replicas",
                    app.project, app.replicas
                ));
            }
        }
        for id in ids_ {
            let n = rows.iter().filter(|r| r.host_id == *id).count() as i64;
            if n * 256 > memory - HEADROOM_MIB || n * 500 > i64::from(cpus) * 1000 {
                return fail(format!("host {id} is over-reserved with {n} copies"));
            }
        }
        for a in &w.last.apply {
            if !rows
                .iter()
                .any(|r| r.id == a.copy_id && r.host_id == a.host_id)
            {
                return fail(format!("start for a copy with no row: {}", a.name));
            }
        }
    }
    for h in w.hosts.values_mut() {
        h.down = false;
        h.refuses = false;
    }
    for p in projects {
        w.apply(&yaml(
            p,
            (max_replicas / 2).max(1) as u32,
            "nginx:9",
            "0.5",
            "256Mi",
        ))
        .await;
    }
    w.run(600).await;
    let rows = w.rows().await;
    let settled = rows.iter().all(|r| r.state == "running")
        && w.apps().await.iter().all(|a| {
            let mine: Vec<_> = rows.iter().filter(|r| r.app_id == a.id).collect();
            a.status_message.is_empty()
                && mine.len() as i64 == a.replicas
                && mine.iter().all(|r| r.generation == a.generation)
        });
    let on_hosts: BTreeSet<(Uuid, Uuid)> = w
        .hosts
        .iter()
        .flat_map(|(h, v)| v.containers.keys().map(move |c| (*c, *h)))
        .collect();
    let wanted: BTreeSet<(Uuid, Uuid)> = rows.iter().map(|r| (r.id, r.host_id)).collect();
    if !settled || on_hosts != wanted {
        let apps: Vec<_> = w
            .apps()
            .await
            .iter()
            .map(|a| {
                (
                    a.project.clone(),
                    a.replicas,
                    a.generation,
                    a.status_message.clone(),
                )
            })
            .collect();
        return Err(format!(
            "seed {seed} did not settle: apps {apps:?}, rows {:?}, {} containers\n{}",
            rows.iter()
                .map(|r| (r.generation, r.state.clone(), r.attempts))
                .collect::<Vec<_>>(),
            on_hosts.len(),
            log.join("\n")
        ));
    }
    Ok(())
}

fn seeds() -> u64 {
    std::env::var("CHAOS_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4)
}

#[tokio::test]
async fn chaos_with_ample_room_stays_in_bounds_and_settles() {
    for seed in 0..seeds() {
        if let Err(e) = chaos(seed, &[A, B, C], 16, 16384, 6).await {
            panic!("{e}");
        }
    }
}

/// Room for exactly the eight copies the two apps can want: rollouts must take the old copy's place.
#[tokio::test]
async fn chaos_with_no_spare_room_stays_in_bounds_and_settles() {
    for seed in 0..seeds() {
        if let Err(e) = chaos(seed, &[A, B], 2, 8192, 4).await {
            panic!("{e}");
        }
    }
}
