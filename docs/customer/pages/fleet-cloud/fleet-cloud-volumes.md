# Volumes

## Purpose

Create disks and attach them to instances.

## How to get there

- Route: `/fleet-cloud/volumes`
- Search: press ⌘K (Ctrl+K) and type **Volumes**

## What you can do

- Switch tabs or filter: Project.
- Create volume.
- Attach/Detach.
- Delete.
- Refresh.

**If it is empty:** No volumes in this project.

**It worked when:** Attached to instance.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Volume Snapshots](fleet-cloud-volume-snapshots.md)
- [Fleet Cloud Instances](fleet-cloud-instances.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
