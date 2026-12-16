-- Forward-compatible migration: add 'unknown_outcome' (prevent silent duplicate billing after crash)
-- and 'skipped' (allow user to skip uncertain steps) to jobs and job_steps status CHECK constraints.

PRAGMA defer_foreign_keys = ON;

CREATE TABLE jobs_v2 (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    task_type TEXT NOT NULL,
    target_id TEXT,
    idempotency_key TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'paused', 'completed', 'failed', 'cancelled', 'unknown_outcome')),
    priority INTEGER NOT NULL DEFAULT 0,
    attempt INTEGER NOT NULL DEFAULT 0,
    max_attempts INTEGER NOT NULL DEFAULT 3,
    progress REAL NOT NULL DEFAULT 0.0 CHECK (progress >= 0.0 AND progress <= 1.0),
    current_step TEXT,
    input_json TEXT NOT NULL DEFAULT '{}',
    checkpoint_json TEXT,
    lease_until TEXT,
    heartbeat_at TEXT,
    last_error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

INSERT INTO jobs_v2 (
    id, project_id, task_type, target_id, idempotency_key, status,
    priority, attempt, max_attempts, progress, current_step, input_json,
    checkpoint_json, lease_until, heartbeat_at, last_error, created_at, updated_at
)
SELECT
    id, project_id, task_type, target_id, idempotency_key, status,
    priority, attempt, max_attempts, progress, current_step, input_json,
    checkpoint_json, lease_until, heartbeat_at, last_error, created_at, updated_at
FROM jobs;

CREATE TABLE job_steps_v2 (
    id TEXT PRIMARY KEY NOT NULL,
    job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    step_no INTEGER NOT NULL,
    step_type TEXT NOT NULL,
    target_ref TEXT,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'paused', 'completed', 'failed', 'cancelled', 'unknown_outcome', 'skipped')),
    input_hash TEXT,
    output_hash TEXT,
    output_ref TEXT,
    attempt INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE (job_id, step_no)
);

INSERT INTO job_steps_v2 (
    id, job_id, step_no, step_type, target_ref, status,
    input_hash, output_hash, output_ref, attempt, last_error, updated_at
)
SELECT
    id, job_id, step_no, step_type, target_ref, status,
    input_hash, output_hash, output_ref, attempt, last_error, updated_at
FROM job_steps;

DROP TABLE job_steps;
DROP TABLE jobs;

ALTER TABLE jobs_v2 RENAME TO jobs;
ALTER TABLE job_steps_v2 RENAME TO job_steps;

CREATE INDEX IF NOT EXISTS idx_jobs_sched ON jobs (status, priority DESC, created_at ASC);
