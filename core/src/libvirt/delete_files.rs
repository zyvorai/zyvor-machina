// Copyright 2027 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! Files a VM leaves behind besides the disks its XML points at.
//!
//! After an external snapshot the domain points at a thin overlay, so removing "the disks"
//! left the original image, the snapshot's memory file and the cloud-init seed on the host.
//! A file is only listed here when this VM's own snapshot records name it, or it is the seed
//! Machina generated for this VM, and no other domain uses it. A shared base (golden) image
//! is never a domain's own disk source, so it is never listed.

use std::collections::{BTreeSet, HashMap, HashSet};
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
    /// Backing chain of the VM's disks, and what other domains use.
    chain: HashSet<String>,
    pub in_use: HashSet<String>,
}

/// What "delete with disks" would do, for the confirmation dialog.
#[derive(Debug, Default, serde::Serialize)]
pub struct DeletePreview {
    pub remove: Vec<PreviewFile>,
    pub keep: Vec<KeptFile>,
}

#[derive(Debug, serde::Serialize)]
pub struct PreviewFile {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, serde::Serialize)]
pub struct KeptFile {
    pub path: String,
    pub reason: &'static str,
}

/// `size_of` returns `None` for a file that does not exist.
fn describe(
    current_xml: &str,
    network_targets: &[String],
    extra: &ExtraFiles,
    size_of: impl Fn(&str) -> Option<u64>,
) -> DeletePreview {
    let current = file_disks(current_xml);
    let remove: BTreeSet<&str> = current
        .iter()
        .filter(|d| d.device == "disk")
        .map(|d| d.path.as_str())
        .chain(extra.files.iter().map(String::as_str))
        .filter(|p| !extra.in_use.contains(*p))
        .collect();

    let media: HashSet<&str> = current
        .iter()
        .filter(|d| d.device != "disk")
        .map(|d| d.path.as_str())
        .collect();
    let others: BTreeSet<&str> = media
        .iter()
        .copied()
        .chain(extra.chain.iter().map(String::as_str))
        .chain(current.iter().map(|d| d.path.as_str()))
        .filter(|p| !remove.contains(p))
        .collect();

    let mut keep: Vec<KeptFile> = others
        .into_iter()
        .map(|path| KeptFile {
            path: path.to_string(),
            reason: if extra.in_use.contains(path) {
                "used by another VM"
            } else if media.contains(path) {
                "CD / ISO image"
            } else {
                "base image this VM was built on"
            },
        })
        .collect();
    keep.extend(network_targets.iter().map(|target| KeptFile {
        path: format!("disk {target}"),
        reason: "network volume: remove it in its storage system",
    }));

    DeletePreview {
        remove: remove
            .into_iter()
            .filter_map(|path| {
                Some(PreviewFile {
                    path: path.to_string(),
                    size_bytes: size_of(path)?,
                })
            })
            .collect(),
        keep,
    }
}

/// List what deleting `vm` together with its disks would remove and keep. Changes nothing.
pub fn preview(conn: &Connect, vm: &str) -> Result<DeletePreview, crate::LibvirtError> {
    let domain = super::domain::lookup_domain(conn, vm)?;
    let xml = domain.get_xml_desc(0).unwrap_or_default();
    Ok(describe(
        &xml,
        &super::domain::collect_network_disk_targets(&xml),
        &collect(conn, &domain, vm),
        |path| std::fs::metadata(path).ok().map(|m| m.len()),
    ))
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

/// `chain` is the backing chain of the VM's current disks; `in_use` is what other domains use;
/// `media` maps each attached CD image to its backing chain, itself first.
fn plan(
    vm: &str,
    current_xml: &str,
    snapshot_xmls: &[String],
    chain: &HashSet<String>,
    in_use: &HashSet<String>,
    media: &HashMap<String, Vec<String>>,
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

    // The platform agent writes `<vm>-cloud-init.iso` next to the disk (both keep the
    // old name when the VM is renamed); it is attached
    // as a CD, so it is not one of the disks. After a snapshot revert the CD is an overlay
    // on it, and only the snapshot's saved definition still names the ISO.
    let seed_iso = format!("{vm}-cloud-init.iso");
    let saved = snapshot_xmls
        .iter()
        .map(|snap| file_disks(section(snap, "<domain ", "</domain>")));
    for definition in std::iter::once(current.clone()).chain(saved) {
        for cd in definition.iter().filter(|d| d.device == "cdrom") {
            // After a revert the CD is an overlay on the ISO, and it stays one after the
            // snapshot records are gone, so the ISO is looked for down the backing chain.
            let layers = match media.get(&cd.path) {
                Some(chain) => chain.clone(),
                None => vec![cd.path.clone()],
            };
            for (depth, layer) in layers.iter().enumerate() {
                let p = Path::new(layer);
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let owner = name.strip_suffix("-cloud-init.iso");
                let next_to_its_disk = definition.iter().any(|d| {
                    let disk = Path::new(&d.path);
                    d.device == "disk"
                        && disk.parent() == p.parent()
                        && (name == seed_iso
                            || disk
                                .file_name()
                                .and_then(|n| n.to_str())
                                .and_then(|n| n.split('.').next())
                                == owner)
                });
                if owner.is_some() && next_to_its_disk {
                    files.extend(layers[..=depth].iter().cloned());
                }
            }
        }
    }

    // A generated seed this VM attaches is its own whatever it is called: a renamed VM
    // and a clone keep the seed under the old name. One another VM uses is left alone.
    let mut seed_dirs = BTreeSet::new();
    for path in &referenced {
        let p = Path::new(path);
        let (Some(dir), Some(name)) = (p.parent(), p.file_name().and_then(|n| n.to_str())) else {
            continue;
        };
        if !SEED_DIRS.iter().any(|d| Path::new(d) == dir) {
            continue;
        }
        let Some((owner, _)) = name.rsplit_once("-seed.") else {
            continue;
        };
        let iso = dir.join(format!("{owner}-seed.iso")).display().to_string();
        files.insert(path.clone());
        if !in_use.contains(path) && !in_use.contains(&iso) {
            seed_dirs.insert(dir.join(format!("{owner}-seed.d")).display().to_string());
        }
        files.insert(iso);
    }

    files.retain(|f| !in_use.contains(f));
    ExtraFiles {
        files: files.into_iter().collect(),
        seed_dirs: seed_dirs.into_iter().collect(),
        chain: chain.clone(),
        in_use: in_use.clone(),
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

/// Whether a CD or floppy image is an overlay on another file, or cannot be inspected.
pub(super) fn has_layered_media(domain_xml: &str) -> bool {
    file_disks(domain_xml)
        .iter()
        .filter(|d| d.device != "disk")
        .any(|d| backing_chain(&d.path).is_none_or(|layers| layers.len() > 1))
}

/// Whether `xml` attaches a cloud-init seed Machina generated under `vm`'s name.
fn uses_seed_of(xml: &str, vm: &str) -> bool {
    let prefix = format!("{}-seed.", seed_file_name(vm));
    file_disks(xml).iter().any(|disk| {
        let path = Path::new(&disk.path);
        path.parent()
            .is_some_and(|dir| SEED_DIRS.iter().any(|seed| Path::new(seed) == dir))
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with(&prefix))
    })
}

/// A VM still using the seed files a new VM called `vm` would write. A renamed VM and a
/// clone of a deleted VM keep the seed under the old name.
pub(super) fn seed_owner(conn: &Connect, vm: &str) -> Option<String> {
    conn.list_all_domains(0)
        .unwrap_or_default()
        .iter()
        .find(|domain| uses_seed_of(&domain.get_xml_desc(0).unwrap_or_default(), vm))
        .and_then(|domain| domain.get_name().ok())
}

/// The VMs among `others` (name, backing chain of one of its disks) that read through one of
/// `paths`. The first entry of a chain is the disk itself and does not count.
fn backed_by(others: &[(String, Vec<String>)], paths: &HashSet<String>) -> Vec<String> {
    others
        .iter()
        .filter(|(_, chain)| chain.iter().skip(1).any(|image| paths.contains(image)))
        .map(|(name, _)| name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Refuse `action` when another VM's disk is a linked clone of one of `vm`'s disks: writing
/// to, or removing, a backing file corrupts every image built on it. With `whole_chain` the
/// files under the current disks count too (merging a snapshot writes into them).
pub(super) fn refuse_if_backing_others(
    conn: &Connect,
    domain: &Domain,
    vm: &str,
    action: &str,
    whole_chain: bool,
) -> Result<(), crate::LibvirtError> {
    let mut paths = HashSet::new();
    for disk in file_disks(&domain.get_xml_desc(0).unwrap_or_default()) {
        if disk.device != "disk" {
            continue;
        }
        if whole_chain {
            paths.extend(backing_chain(&disk.path).unwrap_or_default());
        }
        paths.insert(disk.path);
    }
    let mut others = Vec::new();
    for other in conn.list_all_domains(0).unwrap_or_default() {
        let Ok(name) = other.get_name() else { continue };
        if name == vm {
            continue;
        }
        for disk in file_disks(&other.get_xml_desc(0).unwrap_or_default()) {
            if disk.device == "disk" {
                others.extend(backing_chain(&disk.path).map(|chain| (name.clone(), chain)));
            }
        }
    }
    let dependents = backed_by(&others, &paths);
    if dependents.is_empty() {
        return Ok(());
    }
    Err(crate::LibvirtError::Invalid(format!(
        "Cannot {action} VM '{vm}': linked clone(s) {} are built on its disk and would be \
         corrupted. Delete them first, or replace them with full clones.",
        dependents.join(", ")
    )))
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

    let media: HashMap<String, Vec<String>> = file_disks(&current_xml)
        .into_iter()
        .filter(|d| d.device == "cdrom")
        .filter_map(|d| backing_chain(&d.path).map(|layers| (d.path, layers)))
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

    plan(vm, &current_xml, &snapshot_xmls, &chain, &in_use, &media)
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
            &HashMap::new(),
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
    fn preview_lists_what_goes_and_says_why_the_rest_stays() {
        let extra = run(
            &["/img/vm1.1700", "/img/vm1.qcow2", "/img/golden.qcow2"],
            &["/img/golden.qcow2"],
        );
        let shown = describe(CURRENT, &["vdb".to_string()], &extra, |p| {
            (!p.ends_with("vm1.s1")).then_some(10)
        });
        let removed: Vec<&str> = shown.remove.iter().map(|f| f.path.as_str()).collect();
        assert!(removed.contains(&"/img/vm1.1700") && removed.contains(&"/img/vm1.qcow2"));
        // A file that is already gone is not listed.
        assert!(!removed.contains(&"/img/vm1.s1"));
        let kept: Vec<(&str, &str)> = shown
            .keep
            .iter()
            .map(|f| (f.path.as_str(), f.reason))
            .collect();
        assert!(kept.contains(&("/img/golden.qcow2", "used by another VM")));
        assert!(kept.iter().any(|(path, _)| *path == "disk vdb"));
    }

    #[test]
    fn removes_only_its_own_agent_seed_iso() {
        let xml = |iso: &str| {
            format!(
                "<domain><devices>
                 <disk type='file' device='disk'><source file='/img/web.qcow2'/><target dev='vda'/></disk>
                 <disk type='file' device='cdrom'><source file='{iso}'/><target dev='sda'/></disk>
                 </devices></domain>"
            )
        };
        let files = |iso: &str, in_use: &[&str]| {
            plan(
                "web",
                &xml(iso),
                &[],
                &set(&[]),
                &set(in_use),
                &HashMap::new(),
            )
            .files
        };
        assert_eq!(
            files("/img/web-cloud-init.iso", &[]),
            ["/img/web-cloud-init.iso"]
        );
        assert!(files("/img/web-cloud-init.iso", &["/img/web-cloud-init.iso"]).is_empty());
        assert!(files("/img/db-cloud-init.iso", &[]).is_empty());
        assert!(files("/isos/web-cloud-init.iso", &[]).is_empty());
        assert!(files("/img/installer.iso", &[]).is_empty());
    }

    #[test]
    fn removes_the_agent_seed_iso_after_a_snapshot_revert() {
        let current = "<domain type='kvm'><devices>
          <disk type='file' device='disk'><source file='/img/web.1700'/><target dev='vda'/></disk>
          <disk type='file' device='cdrom'><source file='/img/web-cloud-init.1700'/><target dev='sda'/></disk>
        </devices></domain>";
        let snapshot = "<domainsnapshot><name>s1</name>
          <disks>
            <disk name='vda' snapshot='external' type='file'><source file='/img/web.1700'/></disk>
            <disk name='sda' snapshot='external' type='file'><source file='/img/web-cloud-init.1700'/></disk>
          </disks>
          <domain type='kvm'><devices>
            <disk type='file' device='disk'><source file='/img/web.qcow2'/><target dev='vda'/></disk>
            <disk type='file' device='cdrom'><source file='/img/web-cloud-init.iso'/><target dev='sda'/></disk>
          </devices></domain>
        </domainsnapshot>";
        let files = |in_use: &[&str]| {
            plan(
                "web",
                current,
                &[snapshot.to_string()],
                &set(&["/img/web.qcow2"]),
                &set(in_use),
                &HashMap::new(),
            )
            .files
        };
        assert!(files(&[]).iter().any(|f| f == "/img/web-cloud-init.iso"));
        assert!(!files(&["/img/web-cloud-init.iso"])
            .iter()
            .any(|f| f == "/img/web-cloud-init.iso"));
    }

    #[test]
    fn removes_the_cd_overlay_a_revert_left_once_the_snapshot_is_gone() {
        let xml = "<domain type='kvm'><devices>
          <disk type='file' device='disk'><source file='/img/web.1700'/><target dev='vda'/></disk>
          <disk type='file' device='cdrom'><source file='/img/web-cloud-init.1700'/><target dev='sda'/></disk>
        </devices></domain>";
        let media = HashMap::from([(
            "/img/web-cloud-init.1700".to_string(),
            vec![
                "/img/web-cloud-init.1700".to_string(),
                "/img/web-cloud-init.iso".to_string(),
            ],
        )]);
        let files =
            |vm: &str, in_use: &[&str]| plan(vm, xml, &[], &set(&[]), &set(in_use), &media).files;
        assert_eq!(
            files("web", &[]),
            ["/img/web-cloud-init.1700", "/img/web-cloud-init.iso"]
        );
        // An ISO another VM still reads stays; this VM's own layer over it goes.
        assert_eq!(
            files("web", &["/img/web-cloud-init.iso"]),
            ["/img/web-cloud-init.1700"]
        );
    }

    #[test]
    fn a_disk_another_vm_uses_is_kept() {
        let extra = run(&["/img/vm1.1700"], &["/img/vm1.1700"]);
        let shown = describe(CURRENT, &[], &extra, |_| Some(10));
        assert!(!shown.remove.iter().any(|f| f.path == "/img/vm1.1700"));
        assert!(shown
            .keep
            .iter()
            .any(|f| f.path == "/img/vm1.1700" && f.reason == "used by another VM"));
    }

    #[test]
    fn sees_a_seed_still_attached_under_an_old_name() {
        assert!(uses_seed_of(CURRENT, "vm1"));
        assert!(!uses_seed_of(CURRENT, "vm"));
        assert!(!uses_seed_of(CURRENT, "vm10"));
        let elsewhere = CURRENT.replace("/var/lib/machina/cloud-init/", "/isos/");
        assert!(!uses_seed_of(&elsewhere, "vm1"));
    }

    #[test]
    fn finds_the_vms_built_on_a_disk() {
        let chain = |items: &[&str]| items.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let others = vec![
            (
                "linked".to_string(),
                chain(&["/img/linked.qcow2", "/img/vm1.qcow2"]),
            ),
            ("shared".to_string(), chain(&["/img/vm1.qcow2"])),
            ("unrelated".to_string(), chain(&["/img/other.qcow2"])),
        ];
        assert_eq!(backed_by(&others, &set(&["/img/vm1.qcow2"])), ["linked"]);
    }

    #[test]
    fn removes_the_seed_a_renamed_vm_kept_under_its_old_name() {
        let extra = plan(
            "renamed",
            CURRENT,
            &[],
            &HashSet::new(),
            &HashSet::new(),
            &HashMap::new(),
        );
        assert!(extra
            .files
            .iter()
            .any(|f| f == "/var/lib/machina/cloud-init/vm1-seed.iso"));
        assert_eq!(
            extra.seed_dirs,
            vec!["/var/lib/machina/cloud-init/vm1-seed.d"]
        );
    }

    #[test]
    fn leaves_a_seed_another_vm_uses() {
        let used = set(&["/var/lib/machina/cloud-init/vm1-seed.iso"]);
        let xml = CURRENT.replace("vm1-seed.1700", "vm1-seed.iso");
        let extra = plan("vm10", &xml, &[], &HashSet::new(), &used, &HashMap::new());
        assert!(extra.files.is_empty() && extra.seed_dirs.is_empty());
    }

    #[test]
    fn removes_the_agent_seed_iso_of_a_renamed_vm() {
        let xml = "<domain><devices>
          <disk type='file' device='disk'><source file='/img/web.qcow2'/><target dev='vda'/></disk>
          <disk type='file' device='cdrom'><source file='/img/web-cloud-init.iso'/><target dev='sda'/></disk>
        </devices></domain>";
        let extra = plan(
            "shop",
            xml,
            &[],
            &HashSet::new(),
            &HashSet::new(),
            &HashMap::new(),
        );
        assert_eq!(extra.files, ["/img/web-cloud-init.iso"]);
    }
}
