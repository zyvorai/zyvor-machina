// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! App containers on this host, through the local Podman (or Docker) socket. Only containers labelled
//! `machina.app.copy` are ever listed or removed: containers a person started are left alone.

use std::collections::HashMap;

use tonic::Status;
use vessel_core::{ContainerStatus, ContainerSummary, ManagedSpec, VesselClient, VesselError};

use crate::pb::*;

/// Identifies the copy a container belongs to.
pub const COPY_LABEL: &str = "machina.app.copy";
/// Identifies the controller database that made it, so a second controller leaves it alone.
pub const OWNER_LABEL: &str = "machina.app.owner";

async fn engine() -> Result<VesselClient, Status> {
    VesselClient::connect_local(None)
        .await
        .map_err(|e| Status::unavailable(format!("no container engine: {e}")))
}

fn failed(e: VesselError) -> Status {
    Status::internal(e.to_string())
}

async fn find(engine: &VesselClient, name: &str) -> Result<Option<ContainerSummary>, Status> {
    Ok(engine
        .list_containers(true)
        .await
        .map_err(failed)?
        .into_iter()
        .find(|c| c.name == name))
}

fn state_name(status: &ContainerStatus) -> &'static str {
    match status {
        ContainerStatus::Created => "created",
        ContainerStatus::Running => "running",
        ContainerStatus::Paused => "paused",
        ContainerStatus::Restarting => "restarting",
        ContainerStatus::Removing => "removing",
        ContainerStatus::Exited => "exited",
        ContainerStatus::Dead => "dead",
        ContainerStatus::Unknown => "unknown",
    }
}

fn check(req: &ApplyContainerRequest) -> Result<(), Status> {
    if req.name.is_empty() || req.image.is_empty() || req.image.starts_with('-') {
        return Err(Status::invalid_argument("name and image are required"));
    }
    if !req.labels.contains_key(COPY_LABEL) || !req.labels.contains_key(OWNER_LABEL) {
        return Err(Status::invalid_argument(format!(
            "labels {COPY_LABEL} and {OWNER_LABEL} are required"
        )));
    }
    if req.cpu_millis == 0 || req.memory_mib == 0 {
        return Err(Status::invalid_argument(
            "cpu and memory limits are required",
        ));
    }
    Ok(())
}

pub async fn apply(req: ApplyContainerRequest) -> Result<ApplyContainerResponse, Status> {
    check(&req)?;
    let engine = engine().await?;
    if let Some(existing) = find(&engine, &req.name).await? {
        if existing.labels.get(COPY_LABEL) != req.labels.get(COPY_LABEL) {
            return Err(Status::already_exists(format!(
                "{} is in use by another container",
                req.name
            )));
        }
        if existing.status != ContainerStatus::Running {
            engine.start_container(&existing.id).await.map_err(failed)?;
        }
        return Ok(ApplyContainerResponse {});
    }
    let spec = ManagedSpec {
        name: req.name,
        image: req.image,
        command: req.command,
        env: req.env,
        cpu_millis: req.cpu_millis,
        memory_mib: req.memory_mib,
        labels: req.labels,
    };
    engine.run_managed(&spec).await.map_err(failed)?;
    Ok(ApplyContainerResponse {})
}

pub async fn remove(req: RemoveContainerRequest) -> Result<RemoveContainerResponse, Status> {
    let engine = engine().await?;
    let Some(existing) = find(&engine, &req.name).await? else {
        return Ok(RemoveContainerResponse {});
    };
    if !existing.labels.contains_key(COPY_LABEL) {
        return Err(Status::failed_precondition(format!(
            "{} is not an app container",
            req.name
        )));
    }
    engine
        .remove_container(&existing.id, true)
        .await
        .map_err(failed)?;
    Ok(RemoveContainerResponse {})
}

pub async fn list() -> Result<ListContainersResponse, Status> {
    let engine = engine().await?;
    let host = engine.host_info().await.map_err(failed)?;
    let containers = engine
        .list_containers(true)
        .await
        .map_err(failed)?
        .into_iter()
        .filter(|c| c.labels.contains_key(COPY_LABEL))
        .map(|c| ManagedContainer {
            state: state_name(&c.status).to_string(),
            name: c.name,
            labels: c.labels.into_iter().collect::<HashMap<_, _>>(),
        })
        .collect();
    Ok(ListContainersResponse {
        containers,
        cpu_count: host.cpus,
        memory_total_mib: host.memory_total / (1024 * 1024),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> ApplyContainerRequest {
        ApplyContainerRequest {
            name: "app-web-1".into(),
            image: "docker.io/library/nginx:alpine".into(),
            cpu_millis: 100,
            memory_mib: 64,
            labels: HashMap::from([
                (COPY_LABEL.to_string(), "c".to_string()),
                (OWNER_LABEL.to_string(), "o".to_string()),
            ]),
            ..Default::default()
        }
    }

    #[test]
    fn unlabelled_or_unlimited_containers_are_refused() {
        assert!(check(&request()).is_ok());
        let mut no_labels = request();
        no_labels.labels.clear();
        assert!(check(&no_labels).is_err());
        let mut no_limit = request();
        no_limit.memory_mib = 0;
        assert!(check(&no_limit).is_err());
        let mut flag = request();
        flag.image = "--privileged".into();
        assert!(check(&flag).is_err());
    }
}
