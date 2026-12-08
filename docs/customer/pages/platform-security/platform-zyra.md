# Zyra Assistant

## Purpose

Zyra AI assistant for Machina operations.

## How to get there

- Route: `/platform/zyra`
- Search: press ⌘K (Ctrl+K) and type **Zyra AI**

## Notes

- Formerly documented under `/platform/zeus*` (except Security Center, which remains `/platform/zeus/security`).

## What you can do

- Switch tabs or filter: Fleet / Graph Brain / Memory / Security / Knowledge (?tab=).
- Open Firewall.
- Register BMC.
- Run runbooks.
- Open apps.

**If it is empty:** No bare-metal → register BMC.

**It worked when:** Tab data loads; sensors enrolled.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Configure Zyra](platform-zyra-configure.md)
- [Security Center](platform-zeus-security.md)
- [Incidents](platform-zyra-incidents.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
