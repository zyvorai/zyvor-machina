# Zyra Approvals

## Purpose

Changes Zyra has proposed that are waiting for a person to approve or deny.

## How to get there

- Route: `/platform/zyra/approvals`
- Search: press ⌘K (Ctrl+K) and type **Approvals**

## Notes

- Formerly documented under `/platform/zeus*` (except Security Center, which remains `/platform/zeus/security`).

## What you can do

- Approve / Deny.

**If it is empty:** No pending approvals.

**It worked when:** Queue empty after approve.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Review before you approve

Each pending action has a **What happens if I approve?** line. Expand it to see a verdict (safe to approve, review first, or hold), the declared and assessed risk, whether the change can be undone and how, the machine, host and application groups in reach, and checks to do first (for example "make sure a recent backup exists"). It reads your data and changes nothing; the declared risk is never lowered. Needs the operator role.

## Fleet digest

Under the queue, **Fleet digest** summarises the last 24 hours, 7 days or 30 days: hosts not online, open incidents, pending approvals, what Zyra executed, failed and had undone, what a person rejected, and budget alerts. Use it to start the day or to hand over a shift.

An admin can send it on a schedule: tick **Send this digest automatically**, choose daily or weekly and an hour (UTC), then **Save**. It goes to the notification channels and webhooks subscribed to `zyra.digest`, `zyra.*` or `*` (a new channel only receives `alert.*` until you add one). **Send now** sends one immediately.

## Related pages

- [Incidents](platform-zyra-incidents.md)
- [Tasks](../platform/platform-tasks.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
