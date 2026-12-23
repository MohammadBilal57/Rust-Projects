-- Users -----------------------------------------------------------------
CREATE TABLE users (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email         TEXT NOT NULL UNIQUE,            -- stored lowercased by the API
    password_hash TEXT NOT NULL,
    plan          TEXT NOT NULL DEFAULT 'free' CHECK (plan IN ('free', 'pro', 'team')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Monitors --------------------------------------------------------------
CREATE TABLE monitors (
    id                   UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id              UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name                 TEXT NOT NULL,
    url                  TEXT NOT NULL,
    method               TEXT NOT NULL DEFAULT 'GET' CHECK (method IN ('GET', 'HEAD', 'POST')),
    expected_status      INT  NOT NULL DEFAULT 200 CHECK (expected_status BETWEEN 100 AND 599),
    timeout_ms           INT  NOT NULL DEFAULT 10000 CHECK (timeout_ms BETWEEN 1000 AND 30000),
    interval_s           INT  NOT NULL DEFAULT 300 CHECK (interval_s BETWEEN 30 AND 86400),
    enabled              BOOLEAN NOT NULL DEFAULT true,
    state                TEXT NOT NULL DEFAULT 'unknown' CHECK (state IN ('unknown', 'up', 'down')),
    consecutive_failures INT  NOT NULL DEFAULT 0,
    next_check_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX monitors_user_idx ON monitors (user_id);
-- The worker claims due monitors with this index (step 2).
CREATE INDEX monitors_due_idx ON monitors (next_check_at) WHERE enabled;

-- Raw check results -----------------------------------------------------
-- Partitioned by time so retention can be enforced by dropping partitions.
-- A DEFAULT partition catches everything for now; step 5 adds a job that
-- creates monthly partitions ahead of time and drops expired ones.
CREATE TABLE checks (
    monitor_id  UUID NOT NULL REFERENCES monitors(id) ON DELETE CASCADE,
    checked_at  TIMESTAMPTZ NOT NULL,
    ok          BOOLEAN NOT NULL,
    status_code INT,
    latency_ms  INT,
    error_kind  TEXT,                               -- timeout | dns | tls | connect | bad_status
    PRIMARY KEY (monitor_id, checked_at)
) PARTITION BY RANGE (checked_at);

CREATE TABLE checks_default PARTITION OF checks DEFAULT;

-- Incidents -------------------------------------------------------------
CREATE TABLE incidents (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    monitor_id  UUID NOT NULL REFERENCES monitors(id) ON DELETE CASCADE,
    started_at  TIMESTAMPTZ NOT NULL,
    resolved_at TIMESTAMPTZ,
    cause       TEXT
);

CREATE INDEX incidents_monitor_idx ON incidents (monitor_id, started_at DESC);
-- At most one open incident per monitor.
CREATE UNIQUE INDEX incidents_one_open_idx ON incidents (monitor_id) WHERE resolved_at IS NULL;
