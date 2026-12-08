# Configure Zyra

## Purpose

Zyra's settings: air-gapped mode, memory and prompts.

## How to get there

- Route: `/platform/zyra/configure`
- Search: press ⌘K (Ctrl+K) and type **Configure Zyra**

## Notes

- Formerly documented under `/platform/zeus*` (except Security Center, which remains `/platform/zeus/security`).

## What you can do

- Save air-gap.
- Enable memory.
- Save prompt.

**It worked when:** Settings saved.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Zyra Assistant](platform-zyra.md)
- [AI Providers](../platform/platform-ai-providers.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
