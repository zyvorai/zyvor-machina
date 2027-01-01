-- Changes the assistant has proposed and that wait for the requester to confirm them.
CREATE TABLE IF NOT EXISTS assistant_plans (
    id UUID PRIMARY KEY,
    username TEXT NOT NULL,
    steps TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    expires_at BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
