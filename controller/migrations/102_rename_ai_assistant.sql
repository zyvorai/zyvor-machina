-- The assistant formerly stored as "zyra" is now "ai": carry existing rows over.

UPDATE ai_actions SET source = 'ai' || substr(source, 5) WHERE source LIKE 'zyra%';
UPDATE ai_actions SET requested_by = 'ai' WHERE requested_by = 'zyra'
    AND NOT EXISTS (SELECT 1 FROM users WHERE username = 'zyra');
UPDATE ai_actions SET label = 'AI recommendation' WHERE label = 'Zyra recommendation';

UPDATE audit_logs SET action = 'ai.' || substr(action, 6) WHERE action LIKE 'zyra.%';
UPDATE audit_logs SET resource_type = 'ai' WHERE resource_type = 'zyra';

UPDATE events SET message = REPLACE(message, 'zyra.action.', 'ai.action.') WHERE message LIKE '%zyra.action.%';

-- Subscriptions. "zyra.*" only ever matched the fleet digest, while "ai.*" would also match
-- other ai.* events, so it becomes "ai.digest".
UPDATE webhooks SET events = REPLACE(REPLACE(REPLACE(REPLACE(events,
    '"zyra.*"', '"ai.digest"'), '"zyra*"', '"ai.digest"'), '"zyra"', '"ai.digest"'), '"zyra.', '"ai.')
    WHERE events LIKE '%"zyra%';
UPDATE notification_channels SET events = REPLACE(REPLACE(REPLACE(REPLACE(events,
    '"zyra.*"', '"ai.digest"'), '"zyra*"', '"ai.digest"'), '"zyra"', '"ai.digest"'), '"zyra.', '"ai.')
    WHERE events LIKE '%"zyra%';

-- Deliveries still waiting to be sent, and their history.
UPDATE webhook_deliveries SET event_kind = 'ai.digest', body = REPLACE(body, 'zyra.digest', 'ai.digest')
    WHERE event_kind = 'zyra.digest';
UPDATE channel_deliveries SET event_kind = 'ai.digest', body = REPLACE(body, 'zyra.digest', 'ai.digest'),
    subject = REPLACE(subject, 'zyra.digest', 'ai.digest')
    WHERE event_kind = 'zyra.digest';
