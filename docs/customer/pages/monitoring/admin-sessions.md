# Web sessions

## Purpose

Who is signed in to the web console, with the option to revoke a session.

## How to get there

- Route: `/admin/sessions`
- Search: press ⌘K (Ctrl+K) and type **Web Sessions**

## What you can do

- Revoke (root only).

**If it is empty:** No active sessions.

**It worked when:** Session list matches logins.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [Audit Log](audit.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](../platform/platform.md)
- [Page index](../../PAGE_INDEX.md)
