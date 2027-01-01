// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Apps: keep the wanted number of containers running across hosts.
//!
//! A row in `app_copies` is both a wanted container and its reservation of CPU and memory on one host. Every tick the
//! leader asks the hosts what runs, [`reconcile`] compares that with the rows, and [`spawn`] carries out the
//! differences. A container no row asks for is removed; a row whose container is gone is started again; a row on a
//! host that has been silent too long, or that keeps failing to start it, is dropped and placed elsewhere.
//!
//! The decisions are plain functions ([`rollout_step`], [`host_gone`], [`should_move`], [`choose_host`]).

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
/// A longer pause than this between two looks at the hosts means this controller was not watching meanwhile.
const MAX_GAP_SECS: i64 = 30;
/// A copy of a new version must have been seen running for this long before the replacement goes on.
const ROLLOUT_STABLE_SECS: i64 = 60;
/// After this many failed starts in a row a copy is tried on another host.
const MOVE_AFTER_FAILURES: u32 = 3;
/// How long a host that a copy was moved away from is passed over for that app version.
const AVOID_SECS: i64 = 600;
/// A copy that ran this long starts its restart backoff from the beginning again.
const STABLE_SECS: i64 = 600;
const MAX_BACKOFF_SECS: i64 = 300;
/// Memory left unreserved on every host.
const HEADROOM_MIB: i64 = 256;
/// How much of a copy's error the app's status repeats.
const STATUS_ERROR_CHARS: usize = 200;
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

/// What the starts sent to the hosts are doing.
#[derive(Debug, Clone, Default)]
pub struct Starts {
    /// Copies with a start still under way.
    pub busy: HashSet<Uuid>,
    /// Failed starts in a row, by copy.
    pub failures: HashMap<Uuid, u32>,
}

/// What this controller remembers from watching the hosts. Held in memory only: a new leader starts over.
#[derive(Debug, Clone, Default)]
pub struct History {
    /// Since when the hosts have been watched without a break.
    since: i64,
    last_look: i64,
    /// (app, generation, host) to the time until which the host is passed over.
    avoid: HashMap<(Uuid, i64, Uuid), i64>,
}

impl History {
    /// Notes a look at the hosts. Watching starts over after a pause, and while no host answers, which is more
    /// likely this controller's network than all the hosts.
    fn look(&mut self, now: i64, any_answered: bool) {
        if !any_answered || self.last_look == 0 || now - self.last_look > MAX_GAP_SECS {
            self.since = now;
        }
        self.last_look = now;
        self.avoid.retain(|_, until| *until > now);
    }

    fn avoided(&self, app: Uuid, generation: i64) -> HashSet<Uuid> {
        self.avoid
            .keys()
            .filter(|k| k.0 == app && k.1 == generation)
            .map(|k| k.2)
            .collect()
    }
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
pub const COPY_SELECT: &str =
    "SELECT id, app_id, host_id, generation, spec_json, state, attempts, next_retry_at, \
     last_seen_at, running_since, last_error FROM app_copies";

/// Creates the app or changes it. A change to anything but the replica count starts a new generation, whose copies
/// replace the old ones one at a time. Copies already built as the new file asks join it, so going back to the
/// previous file leaves the copies still on it alone.
pub async fn upsert(pool: &DbPool, spec: &AppSpec) -> anyhow::Result<(Uuid, i64)> {
    let json = serde_json::to_string(spec)?;
    let cpu = i64::from(spec.resources.cpu_millis().map_err(anyhow::Error::msg)?);
    let memory = spec.resources.memory_mib().map_err(anyhow::Error::msg)? as i64;
    let mut tx = crate::db::begin_write(pool).await?;
    let existing: Option<(Uuid, String, i64)> = crate::db::query_as(
        "SELECT id, spec_json, generation FROM apps WHERE project = ? AND name = ?",
    )
    .bind(&spec.project)
    .bind(&spec.app)
    .fetch_optional(&mut *tx)
    .await?;
    let out = match existing {
        Some((id, old, generation)) => {
            let changed = serde_json::from_str::<AppSpec>(&old)
                .map_or(true, |o| o.template() != spec.template());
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
            if changed {
                adopt(&mut tx, id, &spec.template(), generation).await?;
            }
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

/// Moves the copies built from `template` into `generation`.
async fn adopt(
    tx: &mut sqlx::Transaction<'_, crate::db::Db>,
    app: Uuid,
    template: &AppSpec,
    generation: i64,
) -> anyhow::Result<()> {
    let copies: Vec<(Uuid, String)> =
        crate::db::query_as("SELECT id, spec_json FROM app_copies WHERE app_id = ?")
            .bind(app)
            .fetch_all(&mut **tx)
            .await?;
    for (id, spec) in copies {
        if serde_json::from_str::<AppSpec>(&spec).is_ok_and(|s| s.template() == *template) {
            crate::db::query("UPDATE app_copies SET generation = ? WHERE id = ?")
                .bind(generation)
                .bind(id)
                .execute(&mut **tx)
                .await?;
        }
    }
    Ok(())
}

/// Forgets the app. Its containers are removed by the next tick, as no row asks for them any more.
pub async fn delete(pool: &DbPool, project: &str, name: &str) -> anyhow::Result<bool> {
    let mut tx = crate::db::begin_write(pool).await?;
    let id: Option<Uuid> =
        crate::db::query_scalar("SELECT id FROM apps WHERE project = ? AND name = ?")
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
    Ok(
        crate::db::query_scalar("SELECT owner FROM app_owner WHERE id = 1")
            .fetch_one(pool)
            .await?,
    )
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

/// [`pick_host`], passing over the hosts in `avoid`. Unless `strict`, one of them is taken when no other has room.
pub fn choose_host(
    rooms: &[HostRoom],
    cpu_millis: i64,
    memory_mib: i64,
    avoid: &HashSet<Uuid>,
    strict: bool,
) -> Option<Uuid> {
    let others: Vec<HostRoom> = rooms
        .iter()
        .filter(|r| !avoid.contains(&r.host_id))
        .cloned()
        .collect();
    pick_host(&others, cpu_millis, memory_mib).or_else(|| {
        if strict {
            None
        } else {
            pick_host(rooms, cpu_millis, memory_mib)
        }
    })
}

/// Whether a host that did not answer has been silent long enough to lose its copies. The grace runs from the last
/// answer, or from when this controller started watching if that is later.
pub fn host_gone(last_seen_at: i64, watching_since: i64, now: i64) -> bool {
    now - last_seen_at.max(watching_since) > HOST_GRACE_SECS
}

/// Whether a copy has been seen running for long enough to count on.
fn stable(copy: &CopyRow, watching_since: i64, now: i64) -> bool {
    copy.state == "running" && now - copy.running_since.max(watching_since) >= ROLLOUT_STABLE_SECS
}

/// Whether a copy that its host keeps failing to start should be tried elsewhere.
pub fn should_move(state: &str, failed_starts: u32, busy: bool) -> bool {
    !busy
        && failed_starts >= MOVE_AFTER_FAILURES
        && !matches!(state, "running" | "restarting" | "unknown")
}

/// What to do about copies that are surplus or of an older version.
#[derive(Debug, Default, PartialEq)]
pub struct Step {
    /// Copies to remove now.
    pub drop: HashSet<Uuid>,
    /// Replace one more old copy.
    pub replace: bool,
}

/// A new version is brought in one copy at a time: one more old copy is replaced only while every copy of the new
/// version is stable (or there is none yet) and no host with a copy is silent. An old copy that is not running is
/// replaced first, but is otherwise left to be started again. While a new copy is not stable, one copy more than
/// `wanted` may exist: the one started beside the old.
pub fn rollout_step(
    copies: &[CopyRow],
    generation: i64,
    wanted: usize,
    watching_since: i64,
    now: i64,
) -> Step {
    let old = |c: &CopyRow| c.generation < generation;
    let any_old = copies.iter().any(old);
    let proven = copies
        .iter()
        .filter(|c| !old(c))
        .all(|c| stable(c, watching_since, now));
    let limit = if any_old && !proven && wanted > 0 {
        wanted + 1
    } else {
        wanted
    };
    // Surplus: keep the running ones, current before old.
    let mut keep: Vec<&CopyRow> = copies.iter().collect();
    keep.sort_by_key(|c| (c.state != "running", old(c)));
    let drop: HashSet<Uuid> = keep.iter().skip(limit).map(|c| c.id).collect();
    let replace = drop.is_empty()
        && proven
        && any_old
        && copies.len() == wanted
        // A silent host ("unknown") has its grace period like any other.
        && copies.iter().all(|c| c.state != "unknown");
    Step { drop, replace }
}

/// Why a copy is being placed.
#[derive(Debug, Clone, Copy)]
enum Place<'a> {
    /// The app has fewer copies than wanted.
    Missing,
    /// A new version, started beside the old copies before one of them is removed.
    Beside,
    /// A new version taking this old copy's reservation, for when there is no room for both.
    InsteadOf(&'a CopyRow),
    /// The same version again, on another host than the one failing to start it.
    MoveFrom(&'a CopyRow),
}

/// Picks a host and records the reservation in one write transaction, so two placements cannot both take the last
/// free space. A copy being replaced or moved loses its row in the same transaction, and only if the new one fits.
/// Returns `None` when no answering host has room.
async fn place(
    pool: &DbPool,
    app: &AppRow,
    hosts: &[Observation],
    how: Place<'_>,
    avoid: &HashSet<Uuid>,
    now: i64,
) -> anyhow::Result<Option<CopyRow>> {
    let (generation, spec): (i64, AppSpec) = match how {
        Place::MoveFrom(from) => (from.generation, serde_json::from_str(&from.spec_json)?),
        _ => (app.generation, serde_json::from_str(&app.spec_json)?),
    };
    let cpu = i64::from(spec.resources.cpu_millis().map_err(anyhow::Error::msg)?);
    let memory = spec.resources.memory_mib().map_err(anyhow::Error::msg)? as i64;
    let replaced = match how {
        Place::InsteadOf(old) | Place::MoveFrom(old) => {
            let old_spec: AppSpec = serde_json::from_str(&old.spec_json)?;
            let cpu = i64::from(
                old_spec
                    .resources
                    .cpu_millis()
                    .map_err(anyhow::Error::msg)?,
            );
            let memory = old_spec
                .resources
                .memory_mib()
                .map_err(anyhow::Error::msg)? as i64;
            Some((old.id, old.host_id, cpu, memory))
        }
        Place::Missing | Place::Beside => None,
    };

    let mut tx = crate::db::begin_write(pool).await?;
    let still_wanted: Option<i64> =
        crate::db::query_scalar("SELECT replicas FROM apps WHERE id = ?")
            .bind(app.id)
            .fetch_optional(&mut *tx)
            .await?;
    let have: i64 = crate::db::query_scalar("SELECT COUNT(*) FROM app_copies WHERE app_id = ?")
        .bind(app.id)
        .fetch_one(&mut *tx)
        .await?;
    let Some(wanted) = still_wanted else {
        return Ok(None);
    };
    let room_for_count = match how {
        Place::Missing => have < wanted,
        Place::Beside => have <= wanted,
        // One row goes as one comes.
        Place::InsteadOf(_) | Place::MoveFrom(_) => true,
    };
    if !room_for_count {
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
        let total = if total > 0 {
            total
        } else {
            h.memory_total_mib as i64
        };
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
        let own_copies: i64 = crate::db::query_scalar(
            "SELECT COUNT(*) FROM app_copies WHERE host_id = ? AND app_id = ?",
        )
        .bind(h.host_id)
        .bind(app.id)
        .fetch_one(&mut *tx)
        .await?;
        let mut room = HostRoom {
            host_id: h.host_id,
            free_cpu_millis: i64::from(h.cpu_count) * 1000 - app_cpu - vm_vcpus * VM_VCPU_MILLIS,
            // Reported use covers what the host really spends; requests cover what was promised but not yet used.
            free_memory_mib: total - used.max(vm_memory + app_memory) - HEADROOM_MIB,
            own_copies,
        };
        if let Some((_, _, old_cpu, old_memory)) = replaced.filter(|r| r.1 == h.host_id) {
            room.free_cpu_millis += old_cpu;
            room.free_memory_mib += old_memory;
            room.own_copies -= 1;
        }
        rooms.push(room);
    }
    let strict = matches!(how, Place::MoveFrom(_));
    let Some(host_id) = choose_host(&rooms, cpu, memory, avoid, strict) else {
        return Ok(None);
    };
    let copy = CopyRow {
        id: Uuid::new_v4(),
        app_id: app.id,
        host_id,
        generation,
        spec_json: serde_json::to_string(&spec.template())?,
        state: "pending".into(),
        attempts: 0,
        next_retry_at: 0,
        last_seen_at: now,
        running_since: 0,
        last_error: String::new(),
    };
    if let Some((old_id, ..)) = replaced {
        crate::db::query("DELETE FROM app_copies WHERE id = ?")
            .bind(old_id)
            .execute(&mut *tx)
            .await?;
    }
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

fn waiting(app: &AppRow) -> anyhow::Result<String> {
    let spec: AppSpec = serde_json::from_str(&app.spec_json)?;
    // A string such as "500m" would otherwise be shown with its JSON quotes.
    let cpu = match spec.resources.cpu.as_str() {
        Some(s) => s.to_string(),
        None => spec.resources.cpu.to_string(),
    };
    Ok(format!(
        "waiting: no answering host has {cpu} CPU and {} memory free",
        spec.resources.memory
    ))
}

/// What an app that is not settled is doing, or nothing once every wanted copy of this version runs.
fn progress(app: &AppRow, copies: &[CopyRow], wanted: usize) -> String {
    let updating = copies.iter().any(|c| c.generation < app.generation);
    let running = copies
        .iter()
        .filter(|c| c.generation >= app.generation && c.state == "running")
        .count()
        .min(wanted);
    let mut message = if updating {
        format!("updating: {running} of {wanted} copies on the new version")
    } else if running < wanted {
        format!("starting: {running} of {wanted} copies running")
    } else {
        return String::new();
    };
    let failed = copies
        .iter()
        .find(|c| c.state != "running" && !c.last_error.is_empty());
    if let Some(c) = failed {
        let error: String = c.last_error.chars().take(STATUS_ERROR_CHARS).collect();
        message.push_str(&format!("; last error: {error}"));
    }
    message
}

/// [`place`]s the new version in the stead of the first of `old` whose space lets it fit. Also returns that copy's id.
async fn place_instead(
    pool: &DbPool,
    app: &AppRow,
    hosts: &[Observation],
    old: &[CopyRow],
    avoid: &HashSet<Uuid>,
    now: i64,
) -> anyhow::Result<Option<(CopyRow, Option<Uuid>)>> {
    for c in old {
        if let Some(new) = place(pool, app, hosts, Place::InsteadOf(c), avoid, now).await? {
            return Ok(Some((new, Some(c.id))));
        }
    }
    Ok(None)
}

/// [`reconcile`] for one app.
#[allow(clippy::too_many_arguments)]
async fn reconcile_app(
    pool: &DbPool,
    app: &AppRow,
    owner: &str,
    hosts: &[Observation],
    starts: &Starts,
    history: &mut History,
    now: i64,
    actions: &mut Actions,
) -> anyhow::Result<()> {
    let rows: Vec<CopyRow> = crate::db::query_as(&format!(
        "{COPY_SELECT} WHERE app_id = ? ORDER BY created_at, id"
    ))
    .bind(app.id)
    .fetch_all(pool)
    .await?;
    let mut copies = Vec::with_capacity(rows.len());
    for mut c in rows {
        match hosts.iter().find(|h| h.host_id == c.host_id) {
            Some(host) => {
                c.last_seen_at = now;
                let seen = host
                    .containers
                    .iter()
                    .find(|s| s.copy_id == c.id && s.owner == owner);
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
                            // Here "unknown" means a silent host; an engine's own word for it must not read as that.
                            Some("unknown") => "unrecognized".into(),
                            Some(state) => state.to_string(),
                            None => "pending".into(),
                        };
                        // "restarting" means the host's own restart policy is at work.
                        if other != Some("restarting")
                            && !starts.busy.contains(&c.id)
                            && now >= c.next_retry_at
                        {
                            start(&mut c, app, now, actions)?;
                        }
                    }
                }
            }
            None => {
                // Silence from every host is more likely this controller's network than all the hosts.
                if !hosts.is_empty() && host_gone(c.last_seen_at, history.since, now) {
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

    let wanted = app.replicas.max(0) as usize;
    let step = rollout_step(&copies, app.generation, wanted, history.since, now);
    for id in &step.drop {
        drop_copy(pool, *id).await?;
    }
    actions.apply.retain(|a| !step.drop.contains(&a.copy_id));
    copies.retain(|c| !step.drop.contains(&c.id));
    for c in &copies {
        save_copy(pool, c).await?;
    }

    // Copies their host keeps failing to start are tried on another one, if another one has room.
    for slot in &mut copies {
        let c = slot.clone();
        let failed = starts.failures.get(&c.id).copied().unwrap_or(0);
        if !should_move(&c.state, failed, starts.busy.contains(&c.id)) {
            continue;
        }
        let mut avoid = history.avoided(app.id, c.generation);
        avoid.insert(c.host_id);
        if let Some(mut moved) = place(pool, app, hosts, Place::MoveFrom(&c), &avoid, now).await? {
            tracing::warn!(app = %app.name, host = %c.host_id, "starts keep failing: moving a copy");
            history
                .avoid
                .insert((app.id, c.generation, c.host_id), now + AVOID_SECS);
            actions.apply.retain(|a| a.copy_id != c.id);
            start(&mut moved, app, now, actions)?;
            save_copy(pool, &moved).await?;
            *slot = moved;
        }
    }

    let avoid = history.avoided(app.id, app.generation);
    let mut message = String::new();
    if step.replace {
        let (down, up): (Vec<CopyRow>, Vec<CopyRow>) = copies
            .iter()
            .filter(|c| c.generation < app.generation)
            .cloned()
            .partition(|c| c.state != "running");
        // A stopped old copy is the one to give way. Otherwise the new copy starts first, beside the old ones, and an
        // old one goes once the new one is stable. Without room for both, an old copy whose space lets the new one fit
        // goes first, but never a running one while another is stopped.
        let mut new = place_instead(pool, app, hosts, &down, &avoid, now).await?;
        if new.is_none() {
            new = place(pool, app, hosts, Place::Beside, &avoid, now)
                .await?
                .map(|c| (c, None));
        }
        if new.is_none() && down.is_empty() {
            new = place_instead(pool, app, hosts, &up, &avoid, now).await?;
        }
        match new {
            Some((mut c, replaced)) => {
                if let Some(id) = replaced {
                    copies.retain(|c| c.id != id);
                    actions.apply.retain(|a| a.copy_id != id);
                }
                start(&mut c, app, now, actions)?;
                save_copy(pool, &c).await?;
                copies.push(c);
            }
            None => message = waiting(app)?,
        }
    }
    for _ in copies.len()..wanted {
        match place(pool, app, hosts, Place::Missing, &avoid, now).await? {
            Some(mut c) => {
                start(&mut c, app, now, actions)?;
                save_copy(pool, &c).await?;
                copies.push(c);
            }
            None => {
                message = waiting(app)?;
                break;
            }
        }
    }
    // Having no room says more than the progress does.
    if message.is_empty() {
        message = progress(app, &copies, wanted);
    }
    if message != app.status_message {
        crate::db::query("UPDATE apps SET status_message = ? WHERE id = ?")
            .bind(&message)
            .bind(app.id)
            .execute(pool)
            .await?;
    }
    Ok(())
}

/// Compares the rows with what the hosts answered, changes the rows, and says what to do on the hosts.
pub async fn reconcile(
    pool: &DbPool,
    hosts: &[Observation],
    starts: &Starts,
    history: &mut History,
    now: i64,
) -> anyhow::Result<Actions> {
    let owner = owner_id(pool).await?;
    let mut actions = Actions::default();
    let apps: Vec<AppRow> = crate::db::query_as(APP_SELECT).fetch_all(pool).await?;
    // Only after the database answered, so that a database outage counts as not watching.
    history.look(now, !hosts.is_empty());

    for app in &apps {
        // One app that cannot be handled (an unreadable stored file, say) must not stop the others.
        if let Err(e) =
            reconcile_app(pool, app, &owner, hosts, starts, history, now, &mut actions).await
        {
            tracing::warn!(app = %app.name, project = %app.project, "apps: {e:#}");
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
    let rows: Vec<(Uuid, String)> =
        crate::db::query_as("SELECT id, agent_grpc_addr FROM hosts WHERE state = 'online'")
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().collect())
}

async fn tick(
    state: &AppState,
    starts: &Arc<Mutex<Starts>>,
    history: &mut History,
) -> anyhow::Result<()> {
    let addrs = host_addrs(&state.pool).await?;
    let asked = addrs.iter().map(|(id, addr)| observe(*id, addr.clone()));
    let hosts: Vec<Observation> = futures_util::future::join_all(asked)
        .await
        .into_iter()
        .flatten()
        .collect();
    // Asking took a while; a controller that has since lost the lead must not act.
    if !state.leader.is_leader() {
        return Ok(());
    }
    let snapshot = starts.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let actions = reconcile(
        &state.pool,
        &hosts,
        &snapshot,
        history,
        chrono::Utc::now().timestamp(),
    )
    .await?;
    let owner = owner_id(&state.pool).await?;

    for (host_id, name) in actions.remove {
        let Some(addr) = addrs.get(&host_id).cloned() else {
            continue;
        };
        tokio::spawn(async move {
            let call = async {
                let mut client = crate::agent_client::connect(&addr).await?;
                client
                    .remove_container(machina_agent::pb::RemoveContainerRequest {
                        name: name.clone(),
                    })
                    .await?;
                anyhow::Ok(())
            };
            if let Err(e) = tokio::time::timeout(OBSERVE_TIMEOUT * 6, call)
                .await
                .map_err(Into::into)
                .and_then(|r| r)
            {
                tracing::warn!("apps: remove {name}: {e:#}"); // the next tick asks again
            }
        });
    }

    for apply in actions.apply {
        let Some(addr) = addrs.get(&apply.host_id).cloned() else {
            continue;
        };
        let req = request(&apply, &owner)?;
        let (pool, starts, id) = (state.pool.clone(), starts.clone(), apply.copy_id);
        starts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .busy
            .insert(id);
        tokio::spawn(async move {
            let call = async {
                let mut client = crate::agent_client::connect(&addr).await?;
                client.apply_container(req).await?;
                anyhow::Ok(())
            };
            let result = tokio::time::timeout(APPLY_TIMEOUT, call)
                .await
                .map_err(Into::into)
                .and_then(|r| r);
            let failed = result.is_err();
            if let Err(e) = result {
                tracing::warn!("apps: start {}: {e:#}", apply.name);
                let message: String = format!("{e:#}").chars().take(500).collect();
                if let Err(e) = crate::db::query(
                    "UPDATE app_copies SET state = 'failed', last_error = ? WHERE id = ?",
                )
                .bind(message)
                .bind(id)
                .execute(&pool)
                .await
                {
                    tracing::warn!("apps: {e:#}");
                }
            }
            let mut now_starts = starts.lock().unwrap_or_else(|e| e.into_inner());
            now_starts.busy.remove(&id);
            if failed {
                *now_starts.failures.entry(id).or_default() += 1;
            } else {
                now_starts.failures.remove(&id);
            }
        });
    }
    Ok(())
}

pub fn spawn(state: AppState) {
    let starts = Arc::new(Mutex::new(Starts::default()));
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(TICK_SECS));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut n: u64 = 0;
        let mut history = History::default();
        loop {
            interval.tick().await;
            if !state.leader.is_leader() {
                history = History::default();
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
            if let Err(e) = tick(&state, &starts, &mut history).await {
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
        Observation {
            host_id,
            cpu_count: 4,
            memory_total_mib: 8192,
            containers: Vec::new(),
        }
    }

    /// The hosts as they look once every wanted container on them runs.
    async fn all_running(pool: &DbPool, hosts: &[Uuid]) -> Vec<Observation> {
        let owner = owner_id(pool).await.unwrap();
        let rows: Vec<CopyRow> = crate::db::query_as(COPY_SELECT)
            .fetch_all(pool)
            .await
            .unwrap();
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

    /// A controller that has been watching all along.
    fn watching(now: i64) -> History {
        History {
            since: 0,
            last_look: now,
            ..History::default()
        }
    }

    async fn tick_at(pool: &DbPool, hosts: &[Observation], now: i64) -> Actions {
        reconcile(pool, hosts, &Starts::default(), &mut watching(now), now)
            .await
            .unwrap()
    }

    fn row(n: u128, generation: i64, state: &str, running_since: i64) -> CopyRow {
        CopyRow {
            id: Uuid::from_u128(n),
            app_id: Uuid::nil(),
            host_id: A,
            generation,
            spec_json: String::new(),
            state: state.into(),
            attempts: 0,
            next_retry_at: 0,
            last_seen_at: 0,
            running_since,
            last_error: String::new(),
        }
    }

    async fn copies(pool: &DbPool) -> Vec<CopyRow> {
        crate::db::query_as(COPY_SELECT)
            .fetch_all(pool)
            .await
            .unwrap()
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
        assert_eq!(
            (on(&rows, A).min(on(&rows, B)), on(&rows, A) + on(&rows, B)),
            (1, 3)
        );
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
        assert_eq!(
            tick_at(&pool, &hosts, 200 + backoff(2)).await.apply.len(),
            1
        );
    }

    #[tokio::test]
    async fn a_copy_being_started_is_left_alone() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        upsert(&pool, &spec(1, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        let busy: HashSet<Uuid> = copies(&pool).await.iter().map(|c| c.id).collect();
        let starts = Starts {
            busy,
            ..Starts::default()
        };
        let later = reconcile(&pool, &[empty(A)], &starts, &mut watching(10_000), 10_000)
            .await
            .unwrap();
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
        assert!(
            tick_at(&pool, &only_a, 105 + HOST_GRACE_SECS)
                .await
                .apply
                .is_empty(),
            "still within the grace period"
        );
        let moved = tick_at(&pool, &only_a, 106 + HOST_GRACE_SECS).await;
        assert_eq!(moved.apply.len(), 1);
        assert_eq!(moved.apply[0].host_id, A);
        // B comes back still running the container that was moved away.
        let back = vec![all_running(&pool, &[A]).await.remove(0), hosts[1].clone()];
        let cleanup = tick_at(&pool, &back, 300).await;
        assert_eq!(
            cleanup.remove,
            vec![(B, hosts[1].containers[0].name.clone())]
        );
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
        let app: AppRow = crate::db::query_as(APP_SELECT)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(
            app.status_message.contains("no answering host"),
            "{}",
            app.status_message
        );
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
        // There is room, so the new copy starts before an old one goes.
        assert_eq!((step.apply.len(), step.remove.len()), (1, 0));
        assert_eq!(step.apply[0].spec.image, "nginx:2");
        // The new one never comes up: the old copies keep running.
        let mut broken = all_running(&pool, &[A, B]).await;
        for h in &mut broken {
            let new: HashSet<Uuid> = copies(&pool)
                .await
                .iter()
                .filter(|c| c.generation == 2)
                .map(|c| c.id)
                .collect();
            h.containers.retain(|s| !new.contains(&s.copy_id));
        }
        for now in [115, 1000, 2000] {
            assert!(tick_at(&pool, &broken, now).await.remove.is_empty());
        }
        assert_eq!(
            copies(&pool)
                .await
                .iter()
                .filter(|c| c.generation == 1)
                .count(),
            3
        );
    }

    async fn status(pool: &DbPool) -> String {
        let app: AppRow = crate::db::query_as(APP_SELECT)
            .fetch_one(pool)
            .await
            .unwrap();
        app.status_message
    }

    #[tokio::test]
    async fn the_status_follows_starting_failing_and_updating() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        upsert(&pool, &spec(1, "nginx:1")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        assert_eq!(status(&pool).await, "starting: 0 of 1 copies running");
        crate::db::query("UPDATE app_copies SET last_error = 'no such image'")
            .execute(&pool)
            .await
            .unwrap();
        tick_at(&pool, &[empty(A)], 101).await;
        assert_eq!(
            status(&pool).await,
            "starting: 0 of 1 copies running; last error: no such image"
        );
        let hosts = all_running(&pool, &[A]).await;
        tick_at(&pool, &hosts, 105).await;
        assert_eq!(status(&pool).await, "");
        upsert(&pool, &spec(1, "nginx:2")).await.unwrap();
        tick_at(&pool, &hosts, 110).await;
        assert_eq!(
            status(&pool).await,
            "updating: 0 of 1 copies on the new version"
        );
        let both = all_running(&pool, &[A]).await;
        tick_at(&pool, &both, 115).await;
        assert_eq!(
            status(&pool).await,
            "updating: 1 of 1 copies on the new version"
        );
        tick_at(&pool, &both, 115 + ROLLOUT_STABLE_SECS).await;
        assert_eq!(status(&pool).await, "");
    }

    #[tokio::test]
    async fn an_old_copy_goes_only_once_the_new_one_is_stable() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        upsert(&pool, &spec(1, "nginx:1")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        let hosts = all_running(&pool, &[A]).await;
        tick_at(&pool, &hosts, 105).await;
        upsert(&pool, &spec(1, "nginx:2")).await.unwrap();
        assert_eq!(tick_at(&pool, &hosts, 110).await.apply.len(), 1);
        let both = all_running(&pool, &[A]).await;
        assert!(tick_at(&pool, &both, 115).await.remove.is_empty());
        assert!(tick_at(&pool, &both, 114 + ROLLOUT_STABLE_SECS)
            .await
            .remove
            .is_empty());
        assert_eq!(
            tick_at(&pool, &both, 115 + ROLLOUT_STABLE_SECS)
                .await
                .remove
                .len(),
            1
        );
        let rows = copies(&pool).await;
        assert_eq!((rows.len(), rows[0].generation), (1, 2));
    }

    #[tokio::test]
    async fn without_room_for_both_the_old_copy_goes_first() {
        let pool = pool().await;
        seed(&pool, &[A], HEADROOM_MIB + 600).await;
        upsert(&pool, &spec(2, "nginx:1")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        let hosts = all_running(&pool, &[A]).await;
        tick_at(&pool, &hosts, 105).await;
        upsert(&pool, &spec(2, "nginx:2")).await.unwrap();
        let step = tick_at(&pool, &hosts, 110).await;
        assert_eq!((step.apply.len(), step.remove.len()), (1, 1));
        assert_eq!(copies(&pool).await.len(), 2);
    }

    #[tokio::test]
    async fn repeated_failed_starts_move_a_copy_to_another_host() {
        let pool = pool().await;
        seed(&pool, &[A, B], 8192).await;
        upsert(&pool, &spec(1, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A), empty(B)], 100).await;
        let first = copies(&pool).await.remove(0);
        let failures = HashMap::from([(first.id, MOVE_AFTER_FAILURES)]);
        let starts = Starts {
            failures,
            ..Starts::default()
        };
        // With no other host it stays and is tried again.
        let alone = reconcile(&pool, &[empty(A)], &starts, &mut watching(200), 200)
            .await
            .unwrap();
        assert_eq!((alone.apply.len(), alone.apply[0].copy_id), (1, first.id));
        let mut history = watching(400);
        let moved = reconcile(&pool, &[empty(A), empty(B)], &starts, &mut history, 400)
            .await
            .unwrap();
        assert_eq!(moved.apply.len(), 1);
        assert_ne!(moved.apply[0].host_id, first.host_id);
        assert_eq!(copies(&pool).await.len(), 1);
        assert_eq!(
            history.avoided(first.app_id, first.generation),
            HashSet::from([first.host_id])
        );
    }

    #[test]
    fn the_silent_host_grace_starts_over_when_watching_does() {
        let mut history = History::default();
        history.look(1000, true);
        assert!(!host_gone(100, history.since, 1000));
        history.look(1005, true);
        assert_eq!(history.since, 1000);
        assert!(!host_gone(100, history.since, 1000 + HOST_GRACE_SECS));
        assert!(host_gone(100, history.since, 1001 + HOST_GRACE_SECS));
        history.look(1006 + MAX_GAP_SECS, true);
        assert_eq!(history.since, 1006 + MAX_GAP_SECS, "a pause");
        history.look(1010 + MAX_GAP_SECS, false);
        assert_eq!(history.since, 1010 + MAX_GAP_SECS, "no host answered");
    }

    #[test]
    fn rollout_waits_for_stable_copies() {
        let old = |n| row(n, 1, "running", 10);
        let young = [old(1), old(2), row(3, 2, "running", 1000)];
        assert_eq!(rollout_step(&young, 2, 2, 0, 1001), Step::default());
        let ready = rollout_step(&young, 2, 2, 0, 1000 + ROLLOUT_STABLE_SECS);
        assert_eq!(ready.drop.len(), 1);
        assert!(!ready.drop.contains(&Uuid::from_u128(3)));
        // Unwatched time does not count.
        assert_eq!(rollout_step(&young, 2, 2, 5000, 5001), Step::default());
        // While the new version is unproven, a stopped old copy is restarted rather than replaced.
        let stopped = [row(1, 1, "exited", 0), row(3, 2, "exited", 0)];
        assert!(rollout_step(&stopped, 2, 2, 0, 1001).drop.is_empty());
        assert!(rollout_step(&[old(1), old(2)], 2, 2, 0, 1001).replace);
    }

    #[test]
    fn only_failing_copies_move() {
        assert!(should_move("pending", MOVE_AFTER_FAILURES, false));
        assert!(!should_move("pending", MOVE_AFTER_FAILURES - 1, false));
        assert!(!should_move("pending", MOVE_AFTER_FAILURES, true));
        assert!(!should_move("running", MOVE_AFTER_FAILURES, false));
    }

    #[tokio::test]
    async fn vm_placement_counts_app_reservations() {
        let pool = pool().await;
        seed(&pool, &[A], 8192).await;
        assert!(memory_committed_with_apps(&pool).await.unwrap().is_empty());
        upsert(&pool, &spec(2, "nginx")).await.unwrap();
        tick_at(&pool, &[empty(A)], 100).await;
        assert_eq!(
            memory_committed_with_apps(&pool).await.unwrap().get(&A),
            Some(&512)
        );
    }
}

#[cfg(test)]
#[path = "apps_adversarial_tests.rs"]
mod adversarial;
