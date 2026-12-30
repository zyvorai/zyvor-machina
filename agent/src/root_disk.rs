// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

//! What `ApplyVm` may do with a VM's root disk.
//!
//! The rule: a file that already exists at the disk path is never deleted,
//! truncated or overwritten. It may hold a machine's data (this VM's, on shared
//! storage, or that of a deleted VM whose disks were kept).

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use machina_core::LibvirtError;

/// Why the controller is applying the VM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskIntent {
    /// An older controller, which does not say.
    Unspecified,
    /// The VM has never been defined anywhere.
    Create,
    /// The VM exists already (recovery, re-apply): its disk is its data.
    Reuse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootDisk {
    /// No disk at the path: build a new one (template or blank).
    Build,
    /// Define the VM on the disk that is there, without writing to it.
    Keep,
}

#[derive(Debug, Clone, Copy)]
pub struct Request<'a> {
    pub intent: DiskIntent,
    pub vm_name: &'a str,
    pub disk_path: &'a str,
    /// A domain of this name is already defined on this host.
    pub domain_exists: bool,
    /// The request would build the disk from a template image.
    pub from_template: bool,
    /// The request would run an OS installer onto the disk.
    pub runs_installer: bool,
}

pub fn plan(req: &Request<'_>) -> Result<RootDisk, LibvirtError> {
    // A defined VM is left alone, even when its disk is not at this path (renamed, cloned
    // or running on an overlay): a disk built here would not be its disk.
    if req.domain_exists {
        return Ok(RootDisk::Keep);
    }
    let path = Path::new(req.disk_path);
    let (vm, disk) = (req.vm_name, req.disk_path);
    // symlink_metadata, not exists(): an unreadable path or a stale NFS handle must not
    // read as "no disk here", and a dangling symlink is not a free name.
    let present = match fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(e) if e.kind() == ErrorKind::NotFound => false,
        Err(e) => {
            return Err(LibvirtError::Operation(format!(
                "cannot check for a disk at {disk}: {e}"
            )))
        }
    };
    if !present {
        return match req.intent {
            DiskIntent::Reuse => Err(LibvirtError::NotFound(format!(
                "disk of VM '{vm}' not found at {disk} on this host; not creating a new one in \
                 its place. Check that the storage holding it is mounted here"
            ))),
            DiskIntent::Create | DiskIntent::Unspecified => Ok(RootDisk::Build),
        };
    }
    if req.intent != DiskIntent::Reuse && (req.from_template || req.runs_installer) {
        let why = if req.intent == DiskIntent::Create {
            "it may belong to a deleted VM of the same name. Move or delete the file, or choose \
             another name"
        } else {
            "the controller did not say whether this VM is new. Upgrade the controller, or if the \
             VM really is new, move the file away"
        };
        return Err(LibvirtError::Invalid(format!(
            "a disk already exists at {disk} and no VM '{vm}' is defined on this host; it was \
             left untouched: {why}"
        )));
    }
    if !path.is_file() {
        return Err(LibvirtError::Invalid(format!(
            "disk path {disk} of VM '{vm}' is not a readable file"
        )));
    }
    let dependents = images_backed_by(path)?;
    if !dependents.is_empty() {
        let list: Vec<String> = dependents.iter().map(|p| p.display().to_string()).collect();
        return Err(LibvirtError::Invalid(format!(
            "{disk} is the backing file of {}: the current data of VM '{vm}' (restore point) or of \
             a linked clone is in there, and booting the base image would corrupt it. Define the \
             VM on the right image by hand",
            list.join(", ")
        )));
    }
    Ok(RootDisk::Keep)
}

/// Backing file named in a qcow2 header; `None` for anything else.
fn qcow2_backing(path: &Path) -> std::io::Result<Option<PathBuf>> {
    use std::io::{Seek, SeekFrom};
    let mut f = fs::File::open(path)?;
    let mut head = [0u8; 20];
    if f.read_exact(&mut head).is_err() || &head[..4] != b"QFI\xfb" {
        return Ok(None);
    }
    let offset = u64::from_be_bytes(head[8..16].try_into().unwrap_or_default());
    let len = u32::from_be_bytes(head[16..20].try_into().unwrap_or_default()) as usize;
    // The format limits the name to 1023 bytes.
    if offset == 0 || len == 0 || len > 1023 {
        return Ok(None);
    }
    f.seek(SeekFrom::Start(offset))?;
    let mut name = vec![0u8; len];
    f.read_exact(&mut name)?;
    Ok(Some(PathBuf::from(
        String::from_utf8_lossy(&name).into_owned(),
    )))
}

/// qcow2 images next to `disk` that use it as their backing file.
fn images_backed_by(disk: &Path) -> Result<Vec<PathBuf>, LibvirtError> {
    let fail = |e: std::io::Error| {
        LibvirtError::Operation(format!(
            "cannot check for overlays of {}: {e}",
            disk.display()
        ))
    };
    let target = disk.canonicalize().map_err(fail)?;
    let Some(dir) = disk.parent() else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(fail)? {
        let path = entry.map_err(fail)?.path();
        if path.extension().is_none_or(|x| x != "qcow2") || !path.is_file() {
            continue;
        }
        // An image we cannot read is not evidence either way; skipping it keeps one bad
        // file in a shared pool from blocking every recovery.
        let Ok(Some(backing)) = qcow2_backing(&path) else {
            continue;
        };
        // Relative backing names are relative to the image; join() keeps absolute ones.
        if dir.join(backing).canonicalize().is_ok_and(|b| b == target) {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

/// Build a disk at `disk_path` without ever replacing what is there. `build` writes a
/// private file next to it, which is only then moved to the real name.
pub fn create_new(
    disk_path: &str,
    build: impl FnOnce(&str) -> Result<(), LibvirtError>,
) -> Result<(), LibvirtError> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let partial = format!("{disk_path}.partial-{}-{nanos}", std::process::id());
    let result = build(&partial).and_then(|()| {
        // Claim the name atomically (fails if anything, including a symlink, is there),
        // then replace our own empty claim with the finished image.
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(disk_path)
            .map_err(|e| {
                LibvirtError::Operation(format!(
                    "a file appeared at {disk_path} while the disk was built; left untouched: {e}"
                ))
            })?;
        fs::rename(&partial, disk_path).map_err(|e| {
            let _ = fs::remove_file(disk_path);
            LibvirtError::Operation(format!("move new disk to {disk_path}: {e}"))
        })
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &[u8] = b"a machine's data";

    fn req<'a>(intent: DiskIntent, disk: &'a str) -> Request<'a> {
        Request {
            intent,
            vm_name: "web",
            disk_path: disk,
            domain_exists: false,
            from_template: true,
            runs_installer: false,
        }
    }

    fn tmp() -> (tempfile::TempDir, String) {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("web.qcow2").to_string_lossy().into_owned();
        (d, p)
    }

    /// A minimal qcow2 header naming `backing`.
    fn overlay(path: &Path, backing: &str) {
        let mut b = vec![0u8; 112];
        b[..4].copy_from_slice(b"QFI\xfb");
        b[8..16].copy_from_slice(&112u64.to_be_bytes());
        b[16..20].copy_from_slice(&(backing.len() as u32).to_be_bytes());
        b.extend_from_slice(backing.as_bytes());
        fs::write(path, b).unwrap();
    }

    #[test]
    fn recovery_keeps_the_existing_disk() {
        let (_d, disk) = tmp();
        fs::write(&disk, DATA).unwrap();
        for from_template in [true, false] {
            let mut r = req(DiskIntent::Reuse, &disk);
            r.from_template = from_template;
            assert_eq!(plan(&r).unwrap(), RootDisk::Keep);
        }
        assert_eq!(fs::read(&disk).unwrap(), DATA);
    }

    #[test]
    fn recovery_without_the_disk_fails_and_creates_nothing() {
        let (d, disk) = tmp();
        let err = plan(&req(DiskIntent::Reuse, &disk)).unwrap_err();
        assert!(err.to_string().contains("not found"), "{err}");
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_leftover_disk_is_refused_and_left_alone_unless_reuse_was_asked_for() {
        let (_d, disk) = tmp();
        fs::write(&disk, DATA).unwrap();
        for intent in [DiskIntent::Create, DiskIntent::Unspecified] {
            assert!(plan(&req(intent, &disk)).is_err());
            let mut r = req(intent, &disk);
            r.from_template = false;
            r.runs_installer = true;
            assert!(plan(&r).is_err());
        }
        assert_eq!(fs::read(&disk).unwrap(), DATA);
    }

    #[test]
    fn an_untemplated_apply_still_uses_a_disk_that_is_there() {
        let (_d, disk) = tmp();
        fs::write(&disk, DATA).unwrap();
        for intent in [DiskIntent::Create, DiskIntent::Unspecified] {
            let mut r = req(intent, &disk);
            r.from_template = false;
            assert_eq!(plan(&r).unwrap(), RootDisk::Keep);
        }
    }

    #[test]
    fn a_new_vm_gets_a_new_disk() {
        let (_d, disk) = tmp();
        for intent in [DiskIntent::Create, DiskIntent::Unspecified] {
            assert_eq!(plan(&req(intent, &disk)).unwrap(), RootDisk::Build);
        }
    }

    #[test]
    fn a_defined_domain_is_never_given_a_disk() {
        let (_d, disk) = tmp();
        for intent in [
            DiskIntent::Create,
            DiskIntent::Reuse,
            DiskIntent::Unspecified,
        ] {
            let mut r = req(intent, &disk);
            r.domain_exists = true;
            assert_eq!(plan(&r).unwrap(), RootDisk::Keep);
        }
    }

    #[test]
    fn a_base_image_with_overlays_is_not_booted() {
        let (d, disk) = tmp();
        fs::write(&disk, DATA).unwrap();
        for backing in [disk.as_str(), "web.qcow2"] {
            let top = d.path().join("web-vda.rp-1.qcow2");
            overlay(&top, backing);
            let err = plan(&req(DiskIntent::Reuse, &disk)).unwrap_err();
            assert!(err.to_string().contains("web-vda.rp-1.qcow2"), "{err}");
            fs::remove_file(top).unwrap();
        }
        overlay(&d.path().join("other.qcow2"), "elsewhere.qcow2");
        assert_eq!(
            plan(&req(DiskIntent::Reuse, &disk)).unwrap(),
            RootDisk::Keep
        );
    }

    #[test]
    fn a_dangling_symlink_is_not_a_free_name() {
        let (d, disk) = tmp();
        std::os::unix::fs::symlink(d.path().join("unmounted/web.qcow2"), &disk).unwrap();
        for intent in [DiskIntent::Create, DiskIntent::Reuse] {
            assert!(plan(&req(intent, &disk)).is_err());
        }
        assert!(create_new(&disk, |p| {
            fs::write(p, b"new").unwrap();
            Ok(())
        })
        .is_err());
        assert!(fs::symlink_metadata(&disk).unwrap().is_symlink());
    }

    #[test]
    fn create_new_writes_the_disk() {
        let (d, disk) = tmp();
        create_new(&disk, |p| {
            fs::write(p, b"new").unwrap();
            Ok(())
        })
        .unwrap();
        assert_eq!(fs::read(&disk).unwrap(), b"new");
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
    }

    #[test]
    fn create_new_never_replaces_a_file_that_appeared_meanwhile() {
        let (d, disk) = tmp();
        let err = create_new(&disk, |p| {
            fs::write(&disk, DATA).unwrap();
            fs::write(p, b"new").unwrap();
            Ok(())
        });
        assert!(err.is_err());
        assert_eq!(fs::read(&disk).unwrap(), DATA);
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_failed_build_leaves_nothing() {
        let (d, disk) = tmp();
        let err = create_new(&disk, |p| {
            fs::write(p, b"half").unwrap();
            Err(LibvirtError::Operation("convert failed".into()))
        });
        assert!(err.is_err());
        assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
    }
}
