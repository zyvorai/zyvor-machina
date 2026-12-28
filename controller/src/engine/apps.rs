// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Apps: keep the wanted number of containers running across hosts.
//!
//! A row in `app_copies` is both a wanted container and its reservation of CPU and memory on one host. Every tick the
//! leader asks the hosts what runs, [`reconcile`] compares that with the rows, and [`spawn`] carries out the
//! differences. A container no row asks for is removed; a row whose container is gone is started again; a row on a
//! host that has been silent too long is dropped and placed elsewhere.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use machina_spec::AppSpec;
use uuid::Uuid;

use crate::db::DbPool;
use crate::state::AppState;

const TICK_SECS: u64 = 5;
/// With no apps the hosts are still asked now and then, to clear up after the last one was deleted.
const IDLE_EVERY: u64 = 12;
/// A host silent for this long loses its copies to other hosts.
const HOST_GRACE_SECS: i64 = 60;
/// A copy that ran this long starts its restart backoff from the beginning again.
const STABLE_SECS: i64 = 600;
const MAX_BACKOFF_SECS: i64 = 300;
/// Memory left unreserved on every host.
const HEADROOM_MIB: i64 = 256;
/// A VM's vCPU counts for a quarter of a core, since VMs are routinely overcommitted.
const VM_VCPU_MILLIS: i64 = 250;
const OBSERVE_TIMEOUT: Duration = Duration::from_secs(10);
/// Long enough to pull a large image.
const APPLY_TIMEOUT: Duration = Duration::from_secs(600);

pub const COPY_LABEL: &str = machina_agent::apps::COPY_LABEL;
pub const OWNER_LABEL: &str = machina_agent::apps::OWNER_LABEL;

/// What one host answered.
#[derive(Debug, Clone, Default)]
pub struct Observation {
    pub host_id: Uuid,
    pub cpu_count: u32,
    pub memory_total_mib: u64,
    pub containers: Vec<Seen>,
}

#[derive(Debug, Clone)]
pub struct Seen {
    pub name: String,
    pub copy_id: Uuid,
    pub owner: String,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Apply {
    pub host_id: Uuid,
    pub copy_id: Uuid,
    pub name: String,
    pub spec: AppSpec,
}

#[derive(Debug, Default, PartialEq)]
pub struct Actions {
    pub apply: Vec<Apply>,
    /// (host, container name)
    pub remove: Vec<(Uuid, String)>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct AppRow {
    pub id: Uuid,
    pub project: String,
    pub name: String,
    pub spec_json: String,
    pub replicas: i64,
    pub generation: i64,
    pub status_message: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CopyRow {
    pub id: Uuid,
    pub app_id: Uuid,
    pub host_id: Uuid,
    pub generation: i64,
    pub spec_json: String,
    pub state: String,
    pub attempts: i64,
    pub next_retry_at: i64,
    pub last_seen_at: i64,
    pub running_since: i64,
    pub last_error: String,
}

pub const APP_SELECT: &str =
    "SELECT id, project, name, spec_json, replicas, generation, status_message FROM apps";
pub const COPY_SELECT: &str = "SELECT id, app_id, host_id, generation, spec_json, state, attempts, next_retry_at, \
     last_seen_at, running_since, last_error FROM app_copies";

/// Creates the app or changes it. A change to anything but the replica count starts a new generation, whose copies
/// replace the old ones one at a time.
pub async fn upsert(pool: &DbPool, spec: &AppSpec) -> anyhow::Result<(Uuid, i64)> {
    let json = serde_json::to_string(spec)?;
    let cpu = i64::from(spec.resources.cpu_millis().map_err(anyhow::Error::msg)?);
    let memory = spec.resources.memory_mib().map_err(anyhow::Error::msg)? as i64;
    let mut tx = crate::db::begin_write(pool).await?;
    let existing: Option<(Uuid, String, i64)> =
        crate::db::query_as("SELECT id, spec_json, generation FROM apps WHERE project = ? AND name = ?")
            .bind(&spec.project)
            .bind(&spec.app)
            .fetch_optional(&mut *tx)
            .await?;
    let out = match existing {
        Some((id, old, generation)) => {
            let changed = serde_json::from_str::<AppSpec>(&old).map_or(true, |o| o.template() != spec.template());
            let generation = generation + i64::from(changed);
            crate::db::query(
                "UPDATE apps SET spec_json = ?, replicas = ?, cpu_millis = ?, memory_mib = ?, generation = ?,
                 updated_at = CURRENT_TIMESTAMP WHERE id = ?",
            )
            .bind(&json)
            .bind(i64::from(spec.replicas))
            .bind(cpu)
            .bind(memory)
            .bind(generation)
            .bind(id)
            .execute(&mut *tx)
            .await?;
            (id, generation)
        }
        None => {
            let id = Uuid::new_v4();
            crate::db::query(
                "INSERT INTO apps (id, project, name, spec_json, replicas, cpu_millis, memory_mib, generation)
                 VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
            )
            .bind(id)
            .bind(&spec.project)
            .bind(&spec.app)
            .bind(&json)
            .bind(i64::from(spec.replicas))
            .bind(cpu)
            .bind(memory)
            .execute(&mut *tx)
            .await?;
            (id, 1)
        }
    };
    tx.commit().await?;
    Ok(out)
}

/// Forgets the app. Its containers are removed by the next tick, as no row asks for them any more.
pub async fn delete(pool: &DbPool, project: &str, name: &str) -> anyhow::Result<bool> {
    let mut tx = crate::db::begin_write(pool).await?;
    let id: Option<Uuid> = crate::db::query_scalar("SELECT id FROM apps WHERE project = ? AND name = ?")
        .bind(project)
        .bind(name)
        .fetch_optional(&mut *tx)
        .await?;
    let Some(id) = id else { return Ok(false) };
    crate::db::query("DELETE FROM app_copies WHERE app_id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    crate::db::query("DELETE FROM apps WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// This database's identity on the hosts. A controller only removes containers it made.
pub async fn owner_id(pool: &DbPool) -> anyhow::Result<String> {
    crate::db::query("INSERT INTO app_owner (id, owner) VALUES (1, ?) ON CONFLICT (id) DO NOTHING")
        .bind(Uuid::new_v4().to_string())
        .execute(pool)
        .await?;
    Ok(crate::db::query_scalar("SELECT owner FROM app_owner WHERE id = 1")
        .fetch_one(pool)
        .await?)
}

/// Memory that running VMs and app copies have asked for, on each host that has app copies.
pub async fn memory_committed_with_apps(pool: &DbPool) -> anyhow::Result<HashMap<Uuid, i64>> {
    let rows: Vec<(Uuid, i64)> = crate::db::query_as(
        "SELECT a.host_id, CAST(COALESCE(SUM(a.memory_mib), 0) AS INTEGER)
             + CAST((SELECT COALESCE(SUM(v.memory_mib), 0) FROM vms v
                     WHERE v.host_id = a.host_id AND v.desired_state = 'running') AS INTEGER)
         FROM app_copies a GROUP BY a.host_id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// What a host still has to give.
#[derive(Debug, Clone)]
pub struct HostRoom {
    pub host_id: Uuid,
    pub free_cpu_millis: i64,
    pub free_memory_mib: i64,
    /// Copies of the app being placed that are already there.
    pub own_copies: i64,
}

/// Among the hosts with room: the one with the fewest copies of this app, then the most free memory.
pub fn pick_host(rooms: &[HostRoom], cpu_millis: i64, memory_mib: i64) -> Option<Uuid> {
    rooms
        .iter()
        .filter(|r| r.free_cpu_millis >= cpu_millis && r.free_memory_mib >= memory_mib)
        .min_by_key(|r| (r.own_copies, -r.free_memory_mib, r.host_id))
        .map(|r| r.host_id)
}

/// Picks a host and records the reservation in one write transaction, so two placements cannot both take the last
/// free space. Returns `None` when no answering host has room.
async fn place(pool: &DbPool, app: &AppRow, hosts: &[Observation], now: i64) -> anyhow::Result<Option<CopyRow>> {
    let spec: AppSpec = serde_json::from_str(&app.spec_json)?;
    let cpu = i64::from(spec.resources.cpu_millis().map_err(anyhow::Error::msg)?);
    let memory = spec.resources.memory_mib().map_err(anyhow::Error::msg)? as i64;

    let mut tx = crate::db::begin_write(pool).await?;
    let still_wanted: Option<i64> = crate::db::query_scalar("SELECT replicas FROM apps WHERE id = ?")
        .bind(app.id)
        .fetch_optional(&mut *tx)
        .await?;
    let have: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM app_copies WHERE app_id = ?")
        .bind(app.id)
        .fetch_one(&mut *tx)
        .await?;
    if still_wanted.is_none_or(|wanted| have >= wanted) {
        return Ok(None);
    }

    let mut rooms = Vec::new();
    for h in hosts {
        let row: Option<(i64, i64)> = crate::db::query_as(
            "SELECT memory_used_mib, memory_total_mib FROM hosts
             WHERE id = ? AND state = 'online' AND maintenance_mode = FALSE AND schedulable = TRUE",
        )
        .bind(h.host_id)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((used, total)) = row else { continue };
        let total = if total > 0 { total } else { h.memory_total_mib as i64 };
        let (vm_memory, vm_vcpus): (i64, i64) = crate::db::query_as(
            "SELECT CAST(COALESCE(SUM(memory_mib), 0) AS INTEGER), CAST(COALESCE(SUM(vcpus), 0) AS INTEGER)
             FROM vms WHERE host_id = ? AND desired_state = 'running'",
        )
        .bind(h.host_id)
        .fetch_one(&mut *tx)
        .await?;
        let (app_memory, app_cpu): (i64, i64) = crate::db::query_as(
            "SELECT CAST(COALESCE(SUM(memory_mib), 0) AS INTEGER), CAST(COALESCE(SUM(cpu_millis), 0) AS INTEGER)
             FROM app_copies WHERE host_id = ?",
        )
        .bind(h.host_id)
        .fetch_one(&mut *tx)
        .await?;
        let own_copies: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM app_copies WHERE host_id = ? AND app_id = ?")
            .bind(h.host_id)
            .bind(app.id)
            .fetch_one(&mut *tx)
            .await?;
        rooms.push(HostRoom {
            host_id: h.host_id,
            free_cpu_millis: i64::from(h.cpu_count) * 1000 - app_cpu - vm_vcpus * VM_VCPU_MILLIS,
            // Reported use covers what the host really spends; requests cover what was promised but not yet used.
            free_memory_mib: total - used.max(vm_memory + app_memory) - HEADROOM_MIB,
            own_copies,
        });
    }
    let Some(host_id) = pick_host(&rooms, cpu, memory) else {
        return Ok(None);
    };
    let copy = CopyRow {
        id: Uuid::new_v4(),
        app_id: app.id,
        host_id,
        generation: app.generation,
        spec_json: serde_json::to_string(&spec.template())?,
        state: "pending".into(),
        attempts: 0,
        next_retry_at: 0,
        last_seen_at: now,
        running_since: 0,
        last_error: String::new(),
    };
    crate::db::query(
        "INSERT INTO app_copies (id, app_id, host_id, generation, spec_json, cpu_millis, memory_mib, state,
         attempts, next_retry_at, last_seen_at, running_since, last_error)
         VALUES (?, ?, ?, ?, ?, ?, ?, 'pending', 0, 0, ?, 0, '')",
    )
    .bind(copy.id)
    .bind(copy.app_id)
    .bind(copy.host_id)
    .bind(copy.generation)
    .bind(&copy.spec_json)
    .bind(cpu)
    .bind(memory)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(copy))
}

fn backoff(attempts: i64) -> i64 {
    (5i64 << attempts.clamp(0, 10)).min(MAX_BACKOFF_SECS)
}

fn container_name(app: &str, copy: Uuid) -> String {
    let id = copy.simple().to_string();
    format!("app-{app}-{}", &id[..12])
}

/// Marks a copy for starting and counts the attempt.
fn start(copy: &mut CopyRow, app: &AppRow, now: i64, actions: &mut Actions) -> anyhow::Result<()> {
    copy.attempts += 1;
    copy.next_retry_at = now + backoff(copy.attempts);
    actions.apply.push(Apply {
        host_id: copy.host_id,
        copy_id: copy.id,
        name: container_name(&app.name, copy.id),
        spec: serde_json::from_str(&copy.spec_json)?,
    });
    Ok(())
}

async fn drop_copy(pool: &DbPool, id: Uuid) -> anyhow::Result<()> {
    crate::db::query("DELETE FROM app_copies WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

async fn save_copy(pool: &DbPool, c: &CopyRow) -> anyhow::Result<()> {
    crate::db::query(
        "UPDATE app_copies SET state = ?, attempts = ?, next_retry_at = ?, last_seen_at = ?, running_since = ?,
         last_error = ? WHERE id = ?",
    )
    .bind(&c.state)
    .bind(c.attempts)
    .bind(c.next_retry_at)
    .bind(c.last_seen_at)
    .bind(c.running_since)
    .bind(&c.last_error)
    .bind(c.id)
    .execute(pool)
    .await?;
    Ok(())
}

/// Compares the rows with what the hosts answered, changes the rows, and says what to do on the hosts.
/// `busy` are copies with a start still under way.
pub async fn reconcile(
    pool: &DbPool,
    hosts: &[Observation],
    busy: &HashSet<Uuid>,
    now: i64,
) -> anyhow::Result<Actions> {
    let owner = owner_id(pool).await?;
    let mut actions = Actions::default();
    let apps: Vec<AppRow> = crate::db::query_as(APP_SELECT).fetch_all(pool).await?;

    for app in &apps {
        let rows: Vec<CopyRow> = crate::db::query_as(&format!("{COPY_SELECT} WHERE app_id = ? ORDER BY created_at, id"))
            .bind(app.id)
            .fetch_all(pool)
            .await?;
        let mut copies = Vec::with_capacity(rows.len());
        for mut c in rows {
            match hosts.iter().find(|h| h.host_id == c.host_id) {
                Some(host) => {
                    c.last_seen_at = now;
                    let seen = host.containers.iter().find(|s| s.copy_id == c.id && s.owner == owner);
                    match seen.map(|s| s.state.as_str()) {
                        Some("running") => {
                            c.state = "running".into();
                            c.last_error.clear();
                            if c.running_since == 0 {
                                c.running_since = now;
                            } else if now - c.running_since >= STABLE_SECS {
                                c.attempts = 0;
                            }
                        }
                        other => {
                            c.running_since = 0;
                            c.state = match other {
                                Some(state) => state.to_string(),
                                None => "pending".into(),
                            };
                            // "restarting" means the host's own restart policy is at work.
                            if other != Some("restarting") && !busy.contains(&c.id) && now >= c.next_retry_at {
                                start(&mut c, app, now, &mut actions)?;
                            }
                        }
                    }
                }
                None => {
                    // Silence from every host is more likely this controller's network than all the hosts.
                    if !hosts.is_empty() && now - c.last_seen_at > HOST_GRACE_SECS {
                        tracing::warn!(app = %app.name, host = %c.host_id, "host silent: moving a copy");
                        drop_copy(pool, c.id).await?;
                        continue;
                    }
                    c.state = "unknown".into();
                    c.running_since = 0;
                }
            }
            copies.push(c);
        }

        // A stale copy that is not running is no use to anyone: replace it now. Running stale copies are replaced
        // one at a time, and only while every copy is running, so a new version that fails stops the replacement.
        let mut gone: HashSet<Uuid> = copies
            .iter()
            .filter(|c| c.generation < app.generation && c.state != "running")
            .map(|c| c.id)
            .collect();
        let wanted = app.replicas.max(0) as usize;
        if gone.is_empty() && copies.len() == wanted && copies.iter().all(|c| c.state == "running") {
            gone.extend(copies.iter().find(|c| c.generation < app.generation).map(|c| c.id));
        }
        // Scale down: keep the running, current ones.
        let mut keep: Vec<&CopyRow> = copies.iter().filter(|c| !gone.contains(&c.id)).collect();
        keep.sort_by_key(|c| (c.state != "running", c.generation < app.generation));
        gone.extend(keep.iter().skip(wanted).map(|c| c.id));
        for id in &gone {
            drop_copy(pool, *id).await?;
        }
        actions.apply.retain(|a| !gone.contains(&a.copy_id));
        copies.retain(|c| !gone.contains(&c.id));
        for c in &copies {
            save_copy(pool, c).await?;
        }

        let mut message = String::new();
        for _ in copies.len()..wanted {
            match place(pool, app, hosts, now).await? {
                Some(mut c) => {
                    start(&mut c, app, now, &mut actions)?;
                    save_copy(pool, &c).await?;
                }
                None => {
                    let spec: AppSpec = serde_json::from_str(&app.spec_json)?;
                    message = format!(
                        "waiting: no answering host has {} CPU and {} memory free",
                        spec.resources.cpu, spec.resources.memory
                    );
                    break;
                }
            }
        }
        if message != app.status_message {
            crate::db::query("UPDATE apps SET status_message = ? WHERE id = ?")
                .bind(&message)
                .bind(app.id)
                .execute(pool)
                .await?;
        }
    }

    // Containers this controller made that no row asks for on that host.
    let wanted: Vec<(Uuid, Uuid)> = crate::db::query_as("SELECT id, host_id FROM app_copies")
        .fetch_all(pool)
        .await?;
    let wanted: HashSet<(Uuid, Uuid)> = wanted.into_iter().collect();
    for h in hosts {
        for s in h.containers.iter().filter(|s| s.owner == owner) {
            if !wanted.contains(&(s.copy_id, h.host_id)) {
                actions.remove.push((h.host_id, s.name.clone()));
            }
        }
    }
    Ok(actions)
}

async fn observe(host_id: Uuid, addr: String) -> Option<Observation> {
    let ask = async {
        let mut client = crate::agent_client::connect(&addr).await?;
        let res = client
            .list_containers(machina_agent::pb::ListContainersRequest {})
            .await?
            .into_inner();
        anyhow::Ok(res)
    };
    let res = match tokio::time::timeout(OBSERVE_TIMEOUT, ask).await {
        Ok(Ok(res)) => res,
        Ok(Err(e)) => {
            // Hosts without a container engine, or with an older agent, simply take no apps.
            tracing::debug!(host = %host_id, "apps: {e:#}");
            return None;
        }
        Err(_) => return None,
    };
    let containers = res
        .containers
        .into_iter()
        .filter_map(|c| {
            Some(Seen {
                copy_id: c.labels.get(COPY_LABEL)?.parse().ok()?,
                owner: c.labels.get(OWNER_LABEL)?.clone(),
                name: c.name,
                state: c.state,
            })
        })
        .collect();
    Some(Observation {
        host_id,
        cpu_count: res.cpu_count,
        memory_total_mib: res.memory_total_mib,
        containers,
    })
}

fn request(a: &Apply, owner: &str) -> anyhow::Result<machina_agent::pb::ApplyContainerRequest> {
    Ok(machina_agent::pb::ApplyContainerRequest {
        name: a.name.clone(),
        image: a.spec.image.clone(),
        command: a.spec.command.clone(),
        env: a.spec.env.iter().map(|(k, v)| format!("{k}={v}")).collect(),
        cpu_millis: a.spec.resources.cpu_millis().map_err(anyhow::Error::msg)?,
        memory_mib: a.spec.resources.memory_mib().map_err(anyhow::Error::msg)?,
        labels: HashMap::from([
            (COPY_LABEL.to_string(), a.copy_id.to_string()),
            (OWNER_LABEL.to_string(), owner.to_string()),
        ]),
    })
}

async fn host_addrs(pool: &DbPool) -> anyhow::Result<HashMap<Uuid, String>> {
    let rows: Vec<(Uuid, String)> = crate::db::query_as("SELECT id, agent_grpc_addr FROM hosts WHERE state = 'online'")
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().collect())
}

async fn tick(state: &AppState, busy: &Arc<Mutex<HashSet<Uuid>>>) -> anyhow::Result<()> {
    let addrs = host_addrs(&state.pool).await?;
    let asked = addrs.iter().map(|(id, addr)| observe(*id, addr.clone()));
    let hosts: Vec<Observation> = futures_util::future::join_all(asked).await.into_iter().flatten().collect();
    // Asking took a while; a controller that has since lost the lead must not act.
    if !state.leader.is_leader() {
        return Ok(());
    }
    let in_flight = busy.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let actions = reconcile(&state.pool, &hosts, &in_flight, chrono::Utc::now().timestamp()).await?;
    let owner = owner_id(&state.pool).await?;

    for (host_id, name) in actions.remove {
        let Some(addr) = addrs.get(&host_id).cloned() else { continue };
        tokio::spawn(async move {
            let call = async {
                let mut client = crate::agent_client::connect(&addr).await?;
                client
                    .remove_container(machina_agent::pb::RemoveContainerRequest { name: name.clone() })
                    .await?;
                anyhow::Ok(())
            };
            if let Err(e) = tokio::time::timeout(OBSERVE_TIMEOUT * 6, call).await.map_err(Into::into).and_then(|r| r) {
                tracing::warn!("apps: remove {name}: {e:#}"); // the next tick asks again
            }
        });
    }

    for apply in actions.apply {
        let Some(addr) = addrs.get(&apply.host_id).cloned() else { continue };
        let req = request(&apply, &owner)?;
        let (pool, busy, id) = (state.pool.clone(), busy.clone(), apply.copy_id);
        busy.lock().unwrap_or_else(|e| e.into_inner()).insert(id);
        tokio::spawn(async move {
            let call = async {
                let mut client = crate::agent_client::connect(&addr).await?;
                client.apply_container(req).await?;
                anyhow::Ok(())
            };
            let result = tokio::time::timeout(APPLY_TIMEOUT, call).await.map_err(Into::into).and_then(|r| r);
            if let Err(e) = result {
                tracing::warn!("apps: start {}: {e:#}", apply.name);
                let message: String = format!("{e:#}").chars().take(500).collect();
                if let Err(e) = crate::db::query("UPDATE app_copies SET state = 'failed', last_error = ? WHERE id = ?")
                    .bind(message)
                    .bind(id)
                    .execute(&pool)
                    .await
                {
                    tracing::warn!("apps: {e:#}");
                }
            }
            busy.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        });
    }
    Ok(())
}

pub fn spawn(state: AppState) {
    let busy = Arc::new(Mutex::new(HashSet::new()));
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(TICK_SECS));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut n: u64 = 0;
        loop {
            interval.tick().await;
            if !state.leader.is_leader() {
                continue;
            }
            n += 1;
            let apps: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM apps")
                .fetch_one(&state.pool)
                .await
                .unwrap_or(0);
            if apps == 0 && n % IDLE_EVERY != 0 {
                continue;
            }
            if let Err(e) = tick(&state, &busy).await {
                tracing::warn!("apps: {e:#}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::testing::pool;

    const A: Uuid = Uuid::from_u128(1);
    const B: Uuid = Uuid::from_u128(2);

    async fn seed(pool: &DbPool, hosts: &[Uuid], memory_mib: i64) {
        for (i, id) in hosts.iter().enumerate() {
            crate::db::query(
                "INSERT INTO hosts (id, hostname, state, memory_total_mib, memory_used_mib) VALUES (?, ?, 'online', ?, 0)",
            )
            .bind(*id)
            .bind(format!("host{i}"))
            .bind(memory_mib)
            .execute(pool)
            .await
            .unwrap();
        }
    }

    fn spec(replicas: u32, image: &str) -> AppSpec {
        AppSpec::parse(&format!(
            "app: web\nimage: {image}\nreplicas: {replicas}\nresources: {{ cpu: 0.5, memory: 256Mi }}\n"
        ))
        .unwrap()
    }

    fn empty(host_id: Uuid) -> Observation {
        Observation { host_id, cpu_count: 4, memory_total_mib: 8192, containers: Vec::new() }
    }

    /// The hosts as they look once every wanted container on them runs.
    async fn all_running(pool: &DbPool, hosts: &[Uuid]) -> Vec<Observation> {
        let owner = owner_id(pool).await.unwrap();
        let rows: Vec<CopyRow> = crate::db::query_as(COPY_SELECT).fetch_all(pool).await.unwrap();
        hosts
            .iter()
            .map(|h| Observation {
                containers: rows
                    .iter()
                    .filter(|r| r.host_id == *h)
                    .map(|r| Seen {
                        name: container_name("web", r.id),
                        copy_id: r.id,
                        owner: owner.clone(),
                        state: "running".into(),
                    })
                    .collect(),
                ..empty(*h)
            })
            .collect()
    }

    async fn tick_at(pool: &DbPool, hosts: &[Observation], now: i64) -> Actions {
        reconcile(pool, hosts, &HashSet::new(), now).await.unwrap()
    }

    async fn copies(pool: &DbPool) -> Vec<CopyRow> {
        crate::db::query_as(COPY_SELECT).fetch_all(pool).await.unwrap()
    }

    fn on(rows: &[CopyRow], host: Uuid) -> usize {
        rows.iter().filter(|r| r.host_id == host).count()
    }

    #[tokio::test]
    async fn copies_spread_across_hosts_and_stay_put() {
        let pool = pool().await;
        seed(&pool, &[A, B], 8192).await;
        upsert(&pool, &spec(3, "nginx")).await.unwrap();
        let first = tick_at(&pool, &[empty(A), empty(B)], 100).await;
        assert_eq!(first.apply.len(), 3);
        let rows = copies(&pool).await;
        assert_eq!((on(&rows, A).min(on(&rows, B)), on(&rows, A) + on(&rows, B)), (1, 3));
        let hosts = all_running(&pool, &[A, B]).await;
        assert_eq!(tick_at(&pool, &hosts, 105).await, Actions::default());
    }

    #[tokio::test]
    async fn a_dead_container_is_started_again_with_backoff() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        upsert(&pool, &spec(1, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        let mut hosts = all_running(&pool, &[A]).await;
        tick_at(&pool, &hosts, 105).await;
        hosts[0].containers[0].state = "exited".into();
        let restart = tick_at(&pool, &hosts, 200).await;
        assert_eq!(restart.apply.len(), 1);
        assert!(restart.remove.is_empty());
        // Too soon for another try.
        assert!(tick_at(&pool, &hosts, 201).await.apply.is_empty());
        assert_eq!(tick_at(&pool, &hosts, 200 + backoff(2)).await.apply.len(), 1);
    }

    #[tokio::test]
    async fn a_copy_being_started_is_left_alone() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        upsert(&pool, &spec(1, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        let busy: HashSet<Uuid> = copies(&pool).await.iter().map(|c| c.id).collect();
        let later = reconcile(&pool, &[empty(A)], &busy, 10_000).await.unwrap();
        assert!(later.apply.is_empty());
    }

    #[tokio::test]
    async fn a_silent_host_loses_its_copies_and_is_cleaned_up_when_it_returns() {
        let pool = pool().await;
        seed(&pool, &[A, B], 8192).await;
        upsert(&pool, &spec(2, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A), empty(B)], 100).await;
        let hosts = all_running(&pool, &[A, B]).await;
        tick_at(&pool, &hosts, 105).await;
        let only_a = vec![hosts[0].clone()];
        assert!(tick_at(&pool, &only_a, 105 + HOST_GRACE_SECS).await.apply.is_empty(), "still within the grace period");
        let moved = tick_at(&pool, &only_a, 106 + HOST_GRACE_SECS).await;
        assert_eq!(moved.apply.len(), 1);
        assert_eq!(moved.apply[0].host_id, A);
        // B comes back still running the container that was moved away.
        let back = vec![all_running(&pool, &[A]).await.remove(0), hosts[1].clone()];
        let cleanup = tick_at(&pool, &back, 300).await;
        assert_eq!(cleanup.remove, vec![(B, hosts[1].containers[0].name.clone())]);
    }

    #[tokio::test]
    async fn nothing_moves_when_every_host_is_silent() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        upsert(&pool, &spec(1, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        tick_at(&pool, &[], 10_000).await;
        assert_eq!(copies(&pool).await.len(), 1);
    }

    #[tokio::test]
    async fn reservations_stop_overcommitting() {
        let pool = pool().await;
        // Room for two copies of 256 MiB beside the headroom.
        seed(&pool, &[A], HEADROOM_MIB + 600).await;
        upsert(&pool, &spec(3, "nginx")).await.unwrap();
        assert_eq!(tick_at(&pool, &[empty(A)], 100).await.apply.len(), 2);
        let app: AppRow = crate::db::query_as(APP_SELECT).fetch_one(&pool).await.unwrap();
        assert!(app.status_message.contains("no answering host"), "{}", app.status_message);
    }

    #[tokio::test]
    async fn scaling_down_and_deleting_remove_containers() {
        let pool = pool().await;
        seed(&pool, &[A, B], 8192).await;
        upsert(&pool, &spec(3, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A), empty(B)], 100).await;
        let hosts = all_running(&pool, &[A, B]).await;
        let (_, generation) = upsert(&pool, &spec(1, "nginx")).await.unwrap();
        assert_eq!(generation, 1, "a new replica count is not a new version");
        assert_eq!(tick_at(&pool, &hosts, 105).await.remove.len(), 2);
        let hosts = all_running(&pool, &[A, B]).await;
        assert!(delete(&pool, "default", "web").await.unwrap());
        assert!(!delete(&pool, "default", "web").await.unwrap());
        assert_eq!(tick_at(&pool, &hosts, 110).await.remove.len(), 1);
    }

    #[tokio::test]
    async fn containers_of_another_controller_are_left_alone() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        let mut host = empty(A);
        host.containers.push(Seen {
            name: "app-other".into(),
            copy_id: Uuid::new_v4(),
            owner: "someone-else".into(),
            state: "running".into(),
        });
        assert!(tick_at(&pool, &[host], 100).await.remove.is_empty());
    }

    #[tokio::test]
    async fn a_new_version_replaces_one_at_a_time_and_stops_if_it_fails() {
        let pool = pool().await;
        seed(&pool, &[A, B], 8192).await;
        upsert(&pool, &spec(3, "nginx:1")).await.unwrap();
        tick_at(&pool, &[empty(A), empty(B)], 100).await;
        let hosts = all_running(&pool, &[A, B]).await;
        tick_at(&pool, &hosts, 105).await;
        assert_eq!(upsert(&pool, &spec(3, "nginx:2")).await.unwrap().1, 2);
        let step = tick_at(&pool, &hosts, 110).await;
        assert_eq!((step.apply.len(), step.remove.len()), (1, 1));
        assert_eq!(step.apply[0].spec.image, "nginx:2");
        // The new one never comes up: the two old copies keep running.
        let mut broken = all_running(&pool, &[A, B]).await;
        for h in &mut broken {
            let new: HashSet<Uuid> = copies(&pool).await.iter().filter(|c| c.generation == 2).map(|c| c.id).collect();
            h.containers.retain(|s| !new.contains(&s.copy_id));
        }
        for now in [115, 1000, 2000] {
            assert!(tick_at(&pool, &broken, now).await.remove.is_empty());
        }
        assert_eq!(copies(&pool).await.iter().filter(|c| c.generation == 1).count(), 2);
    }

    #[tokio::test]
    async fn vm_placement_counts_app_reservations() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        assert!(memory_committed_with_apps(&pool).await.unwrap().is_empty());
        upsert(&pool, &spec(2, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        assert_eq!(memory_committed_with_apps(&pool).await.unwrap().get(&A), Some(&512));
    }
}
