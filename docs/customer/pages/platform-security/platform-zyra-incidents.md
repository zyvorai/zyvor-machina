# Incidents

## Purpose

Open incidents, with their runbooks and pending approvals.

## How to get there

- Route: `/platform/zyra/incidents`
- Search: press ⌘K (Ctrl+K) and type **Incidents**

## Notes

- Formerly documented under `/platform/zeus*` (except Security Center, which remains `/platform/zeus/security`).

## What you can do

- Open approvals.
- Runbook.

**It worked when:** Incident advanced/closed.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Draft a postmortem

On an open or closed incident, **Draft postmortem** downloads a Markdown file: severity, status, detection window, summary, impact, root cause, a timeline and the Zyra actions proposed in that window. Anything the platform does not know is stated as missing, not filled in. Read it and edit it before you share it.

## Related pages

- [Zyra Approvals](platform-zyra-approvals.md)
- [Security Operations Center](../platform/platform-soc.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
