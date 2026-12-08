# Daemon Jobs

## Purpose

Long-running work on this host, such as downloads and image builds.

## How to get there

- Route: `/jobs`
- Search: press ⌘K (Ctrl+K) and type **Daemon Jobs**

## What you can do

- Switch tabs or filter: Job list.
- Refresh.
- Open job.
- Create VM link.

**If it is empty:** No jobs yet.

**It worked when:** Job succeeded.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Create new guest VM](../core/create.md)
- [Disk Images](../infrastructure/disk-images.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
