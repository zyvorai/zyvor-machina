// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Files a VM leaves behind besides the disks its XML points at.
//!
//! After an external snapshot the domain points at a thin overlay, so removing "the disks"
//! left the original image, the snapshot's memory file and the cloud-init seed on the host.
//! A file is only listed here when this VM's own snapshot records name it, or it is the seed
//! Machina generated for this VM, and no other domain uses it. A shared base (golden) image
//! is never a domain's own disk source, so it is never listed.

use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::process::Command;

use virt::connect::Connect;
use virt::domain::Domain;
use virt::domain_snapshot::DomainSnapshot;

use crate::xml;

/// Where [`super::cloud_init`] writes NoCloud seeds.
pub(super) const SEED_DIRS: [&str; 3] = [
    "/data/iso/machina-cloud-init",
    "/var/lib/machina/cloud-init",
    "/var/tmp/machina-cloud-init",
];

/// A file-backed `<disk>` of a domain definition.
#[derive(Debug, Clone, PartialEq)]
struct FileDisk {
    target: String,
    device: String,
    path: String,
}

#[derive(Debug, Default)]
pub(super) struct ExtraFiles {
    pub files: Vec<String>,
    /// Generated `<vm>-seed.d` directories (user-data may hold a password).
    pub seed_dirs: Vec<String>,
}

/// `<disk>` elements, keeping a self-closing `<disk .../>` separate from the one after it.
fn disk_elements(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find("<disk") {
        let tail = &rest[start..];
        let Some(open_end) = tail.find('>') else {
            break;
        };
        if !matches!(tail[5..].chars().next(), Some(' ' | '>' | '/' | '\n')) {
            rest = &tail[5..];
            continue;
        }
        let end = if tail[..open_end].ends_with('/') {
            open_end + 1
        } else {
            match tail.find("</disk>") {
                Some(close) => close + "</disk>".len(),
                None => break,
            }
        };
        out.push(tail[..end].to_string());
        rest = &tail[end..];
    }
    out
}

fn file_disks(domain_xml: &str) -> Vec<FileDisk> {
    disk_elements(domain_xml)
        .iter()
        .filter_map(|block| {
            // `<source>` precedes `<backingStore>`, so this is the disk's own file.
            let own = block.split("<backingStore").next().unwrap_or(block);
            Some(FileDisk {
                target: xml::extract_attr(block, "target", "dev")?,
                device: xml::extract_attr(own, "disk", "device").unwrap_or_default(),
                path: xml::extract_attr(own, "source", "file").filter(|p| !p.is_empty())?,
            })
        })
        .collect()
}

/// The section of a `<domainsnapshot>` between `<tag ...>` and `</tag>`.
fn section<'a>(source: &'a str, open: &str, close: &str) -> &'a str {
    let Some(start) = source.find(open) else {
        return "";
    };
    let tail = &source[start..];
    tail.find(close).map_or("", |end| &tail[..end])
}

fn seed_file_name(vm: &str) -> String {
    super::cloud_init::sanitize_vm_name_for_file(vm)
}

/// `chain` is the backing chain of the VM's current disks; `in_use` is what other domains use.
fn plan(
    vm: &str,
    current_xml: &str,
    snapshot_xmls: &[String],
    chain: &HashSet<String>,
    in_use: &HashSet<String>,
) -> ExtraFiles {
    let current = file_disks(current_xml);
    let targets: HashSet<&str> = current.iter().map(|d| d.target.as_str()).collect();
    let mut referenced: BTreeSet<String> = current.iter().map(|d| d.path.clone()).collect();
    let mut files = BTreeSet::new();

    for snap in snapshot_xmls {
        let own_disks = section(snap, "<disks>", "</disks>");
        let before = file_disks(section(snap, "<domain ", "</domain>"));
        for block in disk_elements(own_disks) {
            if xml::extract_attr(&block, "disk", "snapshot").as_deref() != Some("external") {
                continue;
            }
            let Some(target) = xml::extract_attr(&block, "disk", "name") else {
                continue;
            };
            if !targets.contains(target.as_str()) {
                continue;
            }
            if let Some(overlay) = xml::extract_attr(&block, "source", "file") {
                referenced.insert(overlay.clone());
                files.insert(overlay);
            }
            for disk in before.iter().filter(|d| d.target == target) {
                referenced.insert(disk.path.clone());
                if disk.device == "disk" && chain.contains(&disk.path) {
                    files.insert(disk.path.clone());
                }
            }
        }
        if let Some(memory) = xml::extract_attr(snap, "memory", "file") {
            files.insert(memory);
        }
    }

    let prefix = format!("{}-seed.", seed_file_name(vm));
    let mut seed_dirs = BTreeSet::new();
    for path in &referenced {
        let p = Path::new(path);
        let (Some(dir), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else {
            continue;
        };
        if !SEED_DIRS.iter().any(|d| Path::new(d) == dir) || !name.starts_with(&prefix) {
            continue;
        }
        files.insert(path.clone());
        files.insert(dir.join(format!("{prefix}iso")).display().to_string());
        seed_dirs.insert(dir.join(format!("{prefix}d")).display().to_string());
    }

    files.retain(|f| !in_use.contains(f));
    ExtraFiles {
        files: files.into_iter().collect(),
        seed_dirs: seed_dirs.into_iter().collect(),
    }
}

/// `path` and every image it is backed by, or `None` when `qemu-img` cannot tell.
fn backing_chain(path: &str) -> Option<Vec<String>> {
    let out = Command::new("qemu-img")
        .args(["info", "-U", "--backing-chain", "--output=json", "--", path])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let images: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).ok()?;
    Some(
        images
            .iter()
            .filter_map(|i| i.get("filename")?.as_str().map(str::to_string))
            .collect(),
    )
}

/// Read what must be removed with the VM. Call before undefining: that drops snapshot records.
pub(super) fn collect(conn: &Connect, domain: &Domain, vm: &str) -> ExtraFiles {
    let current_xml = domain.get_xml_desc(0).unwrap_or_default();
    let snapshot_xmls: Vec<String> = domain
        .list_all_snapshots(0)
        .unwrap_or_default()
        .iter()
        .filter_map(|s: &DomainSnapshot| s.get_xml_desc(0).ok())
        .collect();

    let mut chain: HashSet<String> = file_disks(&current_xml)
        .iter()
        .filter(|d| d.device == "disk")
        .filter_map(|d| backing_chain(&d.path))
        .flatten()
        .collect();

    let mut in_use = HashSet::new();
    match conn.list_all_domains(0) {
        Ok(domains) => {
            for other in domains {
                if other.get_name().is_ok_and(|n| n == vm) {
                    continue;
                }
                for disk in file_disks(&other.get_xml_desc(0).unwrap_or_default()) {
                    match backing_chain(&disk.path) {
                        Some(images) => in_use.extend(images),
                        // Unknown backing files: do not remove any base image.
                        None if disk.device == "disk" => chain.clear(),
                        None => {}
                    }
                    in_use.insert(disk.path);
                }
            }
        }
        Err(e) => {
            tracing::warn!("cannot list domains, keeping snapshot and seed files of '{vm}': {e}");
            return ExtraFiles::default();
        }
    }

    plan(vm, &current_xml, &snapshot_xmls, &chain, &in_use)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CURRENT: &str = "<domain type='kvm'><devices>
      <disk type='file' device='disk'><source file='/img/vm1.1700'/>
        <backingStore type='file'><source file='/img/vm1.qcow2'/></backingStore>
        <target dev='hda'/></disk>
      <disk type='file' device='cdrom'><source file='/var/lib/machina/cloud-init/vm1-seed.1700'/>
        <target dev='sda'/></disk>
    </devices></domain>";

    const SNAPSHOT: &str = "<domainsnapshot><name>s1</name>
      <memory snapshot='external' file='/img/vm1-s1-mem.save'/>
      <disks>
        <disk name='vdz' snapshot='no'/>
        <disk name='hda' snapshot='external' type='file'><source file='/img/vm1.s1'/></disk>
        <disk name='sda' snapshot='external' type='file'><source file='/var/lib/machina/cloud-init/vm1-seed.s1'/></disk>
      </disks>
      <domain type='kvm'><devices>
        <disk type='file' device='disk'><source file='/img/vm1.qcow2'/>
          <backingStore type='file'><source file='/img/golden.qcow2'/></backingStore>
          <target dev='hda'/></disk>
        <disk type='file' device='cdrom'><source file='/var/lib/machina/cloud-init/vm1-seed.iso'/>
          <target dev='sda'/></disk>
      </devices></domain>
    </domainsnapshot>";

    fn set(items: &[&str]) -> HashSet<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn run(chain: &[&str], in_use: &[&str]) -> ExtraFiles {
        plan(
            "vm1",
            CURRENT,
            &[SNAPSHOT.to_string()],
            &set(chain),
            &set(in_use),
        )
    }

    #[test]
    fn removes_what_the_snapshot_left_but_never_the_golden_base() {
        let extra = run(
            &["/img/vm1.1700", "/img/vm1.qcow2", "/img/golden.qcow2"],
            &[],
        );
        for path in [
            "/img/vm1.qcow2",
            "/img/vm1.s1",
            "/img/vm1-s1-mem.save",
            "/var/lib/machina/cloud-init/vm1-seed.iso",
            "/var/lib/machina/cloud-init/vm1-seed.1700",
        ] {
            assert!(extra.files.iter().any(|f| f == path), "missing {path}");
        }
        assert!(!extra.files.iter().any(|f| f.contains("golden")));
        assert_eq!(
            extra.seed_dirs,
            vec!["/var/lib/machina/cloud-init/vm1-seed.d"]
        );
    }

    #[test]
    fn keeps_a_base_another_domain_uses_or_outside_the_chain() {
        let used = run(&["/img/vm1.qcow2"], &["/img/vm1.qcow2"]);
        assert!(!used.files.iter().any(|f| f == "/img/vm1.qcow2"));
        let unknown = run(&[], &[]);
        assert!(!unknown.files.iter().any(|f| f == "/img/vm1.qcow2"));
    }

    #[test]
    fn leaves_another_vms_seed_alone() {
        let xml = CURRENT.replace("vm1-seed", "vm10-seed");
        let extra = plan("vm1", &xml, &[], &HashSet::new(), &HashSet::new());
        assert!(extra.files.is_empty() && extra.seed_dirs.is_empty());
    }
}
