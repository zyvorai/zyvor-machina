// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

// Developer ecosystem — schema export for Terraform + SDK (Phase 30).

use machina_spec::VirtualMachine;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct DeveloperOverview {
    pub openapi_url: String,
    pub sdk_typescript: SdkPackageInfo,
    pub terraform: TerraformInfo,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SdkPackageInfo {
    pub path: String,
    pub version: String,
    pub install: String,
    pub resources: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerraformInfo {
    pub provider_source: String,
    pub examples_path: String,
    pub resources: Vec<TerraformResourceSchema>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TerraformResourceSchema {
    pub name: String,
    pub kind: String,
    pub api_path: String,
    pub attributes: Vec<String>,
}

// What is listed here must exist: web/src/utils/developerListings.test.ts checks it against sdk/typescript and
// terraform/provider.
pub fn overview() -> DeveloperOverview {
    DeveloperOverview {
        openapi_url: "/api/v1/openapi.json".into(),
        sdk_typescript: SdkPackageInfo {
            path: "sdk/typescript".into(),
            version: "0.1.0".into(),
            install: "cd sdk/typescript && npm install && npm run build".into(),
            resources: [
                "health",
                "listHosts",
                "listVms",
                "listTemplates",
                "createVm",
                "developerOverview",
                "observabilityOverview",
                "operationsOverview",
                "executeRunbook",
            ]
            .map(String::from)
            .to_vec(),
        },
        terraform: TerraformInfo {
            provider_source: "zyvor/machina".into(),
            examples_path: "terraform/provider/README.md".into(),
            resources: terraform_schemas(),
        },
        summary:
            "TypeScript SDK and Terraform provider for the /api/v1 API, built from this repository."
                .into(),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VmExportBundle {
    pub vm_id: String,
    pub vm_name: String,
    pub terraform: String,
    pub ansible_role: String,
    pub cloud_init: String,
    pub domain_xml: String,
}

pub async fn export_vm_bundle(
    pool: &crate::db::DbPool,
    agent_addr: &str,
    vm_id: uuid::Uuid,
) -> anyhow::Result<VmExportBundle> {
    // Inventory rows may have empty/`{}` spec_json (imported/libvirt-synced VMs).
    // Fall back to columnar vcpus/memory/project so IaC export still works.
    let row: (String, Option<String>, i32, i64, serde_json::Value) =
        crate::db::query_as("SELECT name, project, vcpus, memory_mib, spec_json FROM vms WHERE id = ?")
            .bind(vm_id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| anyhow::anyhow!("vm {} not found", vm_id))?;
    let (name, project_col, vcpus_col, memory_col, spec_val) = row;

    let (vcpus, memory_mib, project, cloud_init) = match serde_json::from_value::<VirtualMachine>(
        spec_val,
    ) {
        Ok(vm) => {
            let cloud_init = vm
                    .spec
                    .cloud_init
                    .as_ref()
                    .map(|c| {
                        format!(
                            "#cloud-config\nusers:\n  - name: {}\n    ssh_authorized_keys:\n      - {}\n",
                            c.user,
                            c.ssh_pubkey.as_deref().unwrap_or("")
                        )
                    })
                    .unwrap_or_else(|| "#cloud-config\n# (no cloud-init in spec)\n".into());
            (
                vm.total_vcpus(),
                vm.memory_mib().unwrap_or(memory_col as u64),
                vm.metadata
                    .project
                    .unwrap_or_else(|| project_col.unwrap_or_else(|| "default".into())),
                cloud_init,
            )
        }
        Err(_) => (
            vcpus_col.max(1) as u32,
            memory_col.max(128) as u64,
            project_col.unwrap_or_else(|| "default".into()),
            "#cloud-config\n# (no cloud-init in spec)\n".into(),
        ),
    };

    let mut client = crate::agent_client::connect(agent_addr).await?;
    let domain_xml = crate::agent_client::get_domain_xml(&mut client, &name).await?;
    let terraform = format!(
        r#"resource "machina_vm" "{name}" {{
  name         = "{name}"
  vcpus        = {vcpus}
  memory       = "{memory_mib}Mi"
  desired_state = "running"
  project      = "{project}"
}}
"#
    );

    let ansible_role = format!(
        r#"- name: Configure {name}
  hosts: localhost
  tasks:
    - name: Ensure VM is registered in Machina
      debug:
        msg: "Deploy via machina-controller POST /api/v1/vms"
"#
    );

    Ok(VmExportBundle {
        vm_id: vm_id.to_string(),
        vm_name: name,
        terraform,
        ansible_role,
        cloud_init,
        domain_xml,
    })
}

/// Zip bundle with terraform.tf, ansible, cloud-init, domain.xml, and manifest.json.
pub async fn export_vm_bundle_zip(
    pool: &crate::db::DbPool,
    agent_addr: &str,
    vm_id: uuid::Uuid,
) -> anyhow::Result<(String, Vec<u8>)> {
    let bundle = export_vm_bundle(pool, agent_addr, vm_id).await?;
    let name = bundle.vm_name.clone();
    let manifest = serde_json::to_string_pretty(&bundle)?;
    let files = [
        ("terraform.tf".into(), bundle.terraform.into_bytes()),
        ("ansible-role.txt".into(), bundle.ansible_role.into_bytes()),
        ("cloud-init.txt".into(), bundle.cloud_init.into_bytes()),
        ("domain.xml".into(), bundle.domain_xml.into_bytes()),
        ("manifest.json".into(), manifest.into_bytes()),
    ];
    let buf = crate::zip_write::deflated_zip(files)?;
    Ok((name, buf))
}

fn schema(name: &str, kind: &str, api_path: &str, attributes: &[&str]) -> TerraformResourceSchema {
    TerraformResourceSchema {
        name: name.into(),
        kind: kind.into(),
        api_path: api_path.into(),
        attributes: attributes.iter().map(|a| a.to_string()).collect(),
    }
}

pub fn terraform_schemas() -> Vec<TerraformResourceSchema> {
    vec![
        schema(
            "machina_vm",
            "resource",
            "POST /api/v1/vms",
            &[
                "id",
                "name",
                "project",
                "vcpus",
                "memory",
                "disk_size",
                "storage_class",
                "network",
                "host_id",
                "tags",
                "desired_state",
                "observed_state",
                "guest_ip",
                "template",
                "cloud_init_user",
                "ssh_public_key",
                "user_data",
            ],
        ),
        schema(
            "machina_hosts",
            "data",
            "GET /api/v1/hosts",
            &["hosts", "id", "hostname", "address", "state", "vm_count"],
        ),
        schema(
            "machina_templates",
            "data",
            "GET /api/v1/templates",
            &[
                "project",
                "templates",
                "id",
                "name",
                "version",
                "ref",
                "os_family",
                "category",
                "description",
                "cloud_init",
            ],
        ),
        schema(
            "machina_vms",
            "data",
            "GET /api/v1/vms",
            &[
                "project",
                "vms",
                "id",
                "name",
                "observed_state",
                "vcpus",
                "memory_mib",
                "guest_ip",
            ],
        ),
    ]
}
