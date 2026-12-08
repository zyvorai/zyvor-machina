# Webhooks

## Purpose

Send events to your own endpoints and check the deliveries.

## How to get there

- Route: `/platform/webhooks`
- Search: press ⌘K (Ctrl+K) and type **Webhooks**

## What you can do

- Add endpoint.
- Delete.
- View deliveries.

**If it is empty:** No webhook endpoints.

**It worked when:** Delivery succeeds.

If the page stays empty, check the daemon (`/api/v1/health`), the libvirt connection, and whether the feature needs Fleet Cloud or the platform controller.

## Related pages

- [API keys](platform-api-keys.md)
- [Platform events](platform-events.md)
- [Getting Started](../../getting-started.md)
- [Dashboard](../core/home.md)
- [Overview](platform.md)
- [Page index](../../PAGE_INDEX.md)
