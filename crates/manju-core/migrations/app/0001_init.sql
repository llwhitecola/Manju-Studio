-- Manju Studio Application Database (app.db) - Initial Schema v0001
-- Foreign keys and WAL mode are enforced on every connection open in Rust.

CREATE TABLE IF NOT EXISTS project_registry (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    source_title TEXT NOT NULL DEFAULT '',
    root_path TEXT NOT NULL UNIQUE,
    adaptation_type TEXT NOT NULL DEFAULT 'AI 动漫漫剧',
    target_episode_duration INTEGER NOT NULL DEFAULT 120 CHECK (target_episode_duration BETWEEN 60 AND 180),
    fidelity_level TEXT NOT NULL DEFAULT 'faithful' CHECK (fidelity_level IN ('faithful', 'balanced', 'creative')),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    last_opened_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_project_registry_status_updated
    ON project_registry (status, updated_at DESC);

CREATE TABLE IF NOT EXISTS model_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    provider_type TEXT NOT NULL CHECK (provider_type IN ('ollama', 'lm_studio', 'openai_compatible', 'openai', 'anthropic')),
    base_url TEXT NOT NULL,
    api_path TEXT,
    model_name TEXT NOT NULL,
    api_key_reference TEXT,
    is_local INTEGER NOT NULL DEFAULT 1 CHECK (is_local IN (0, 1)),
    context_length INTEGER NOT NULL DEFAULT 8192 CHECK (context_length > 0),
    max_output_tokens INTEGER NOT NULL DEFAULT 2048 CHECK (max_output_tokens > 0),
    temperature REAL NOT NULL DEFAULT 0.3 CHECK (temperature >= 0.0 AND temperature <= 2.0),
    timeout_secs INTEGER NOT NULL DEFAULT 120 CHECK (timeout_secs > 0),
    max_concurrency INTEGER NOT NULL DEFAULT 1 CHECK (max_concurrency >= 1),
    capabilities_json TEXT NOT NULL DEFAULT '{}',
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    enabled INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    config_revision INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS task_routes (
    task_type TEXT PRIMARY KEY NOT NULL CHECK (task_type IN (
        'chapter_summary',
        'character_extraction',
        'relationship_extraction',
        'worldbuilding_analysis',
        'timeline_analysis',
        'foreshadowing_analysis',
        'adaptation_outline',
        'episode_outline',
        'episode_script',
        'quality_review'
    )),
    model_profile_id TEXT NOT NULL REFERENCES model_profiles(id) ON DELETE RESTRICT,
    fallback_policy TEXT NOT NULL DEFAULT 'none' CHECK (fallback_policy IN ('none')),
    config_revision INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY NOT NULL,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
