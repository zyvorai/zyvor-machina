# API keys

## Purpose

Keys for scripts and CI. A new key is shown once.

## How to get there

- Route: `/platform/api-keys`
- Search: press ⌘K (Ctrl+K) and type **API Keys**

## What you can do

- Create key.
- Rotate.
- Delete.

**If it is empty:** Create bearer for CI.

**It worked when:** machina_* key shown once.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Developer](platform-developer.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
