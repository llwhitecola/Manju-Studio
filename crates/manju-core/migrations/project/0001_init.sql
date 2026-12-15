-- Manju Studio Project Database (project.db) - Initial Schema v0001
-- Single-project authoritative store. Foreign keys & WAL enforced on connection open.

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    cover_path TEXT,
    source_title TEXT NOT NULL DEFAULT '',
    adaptation_type TEXT NOT NULL DEFAULT 'AI 动漫漫剧',
    target_episode_duration INTEGER NOT NULL DEFAULT 120 CHECK (target_episode_duration BETWEEN 60 AND 180),
    min_episode_duration INTEGER NOT NULL DEFAULT 60 CHECK (min_episode_duration >= 30),
    max_episode_duration INTEGER NOT NULL DEFAULT 180 CHECK (max_episode_duration >= min_episode_duration),
    fidelity_level TEXT NOT NULL DEFAULT 'faithful' CHECK (fidelity_level IN ('faithful', 'balanced', 'creative')),
    narrative_style TEXT NOT NULL DEFAULT '连续剧集',
    pacing TEXT NOT NULL DEFAULT '中快节奏',
    language TEXT NOT NULL DEFAULT 'zh-CN',
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS source_documents (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    file_name TEXT NOT NULL,
    file_type TEXT NOT NULL CHECK (file_type IN ('txt', 'epub', 'docx')),
    original_path TEXT NOT NULL,
    stored_rel_path TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    encoding TEXT NOT NULL,
    character_count INTEGER NOT NULL DEFAULT 0,
    doc_version INTEGER NOT NULL DEFAULT 1,
    import_status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chapters (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    document_id TEXT NOT NULL REFERENCES source_documents(id) ON DELETE RESTRICT,
    chapter_number INTEGER NOT NULL,
    volume_number INTEGER,
    volume_title TEXT,
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    word_count INTEGER NOT NULL DEFAULT 0,
    start_offset INTEGER NOT NULL DEFAULT 0,
    end_offset INTEGER NOT NULL DEFAULT 0,
    confidence REAL NOT NULL DEFAULT 1.0,
    is_ignored INTEGER NOT NULL DEFAULT 0 CHECK (is_ignored IN (0, 1)),
    analysis_status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chapters_doc_order
    ON chapters (document_id, chapter_number);

CREATE TABLE IF NOT EXISTS source_segments (
    id TEXT PRIMARY KEY NOT NULL,
    chapter_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE RESTRICT,
    segment_index INTEGER NOT NULL,
    content TEXT NOT NULL,
    start_offset INTEGER NOT NULL DEFAULT 0,
    end_offset INTEGER NOT NULL DEFAULT 0,
    embedding BLOB,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (chapter_id, segment_index)
);

CREATE VIRTUAL TABLE IF NOT EXISTS source_segments_fts USING fts5(
    segment_id UNINDEXED,
    chapter_id UNINDEXED,
    content,
    tokenize = 'trigram'
);

CREATE TABLE IF NOT EXISTS chapter_summaries (
    id TEXT PRIMARY KEY NOT NULL,
    chapter_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE RESTRICT,
    summary TEXT NOT NULL,
    events_json TEXT NOT NULL DEFAULT '[]',
    characters_json TEXT NOT NULL DEFAULT '[]',
    locations_json TEXT NOT NULL DEFAULT '[]',
    foreshadowing_json TEXT NOT NULL DEFAULT '[]',
    world_info_json TEXT NOT NULL DEFAULT '[]',
    props_json TEXT NOT NULL DEFAULT '[]',
    model_id TEXT,
    analysis_version INTEGER NOT NULL DEFAULT 1,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS characters (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    gender TEXT,
    age TEXT,
    identity TEXT,
    description TEXT NOT NULL DEFAULT '',
    personality TEXT NOT NULL DEFAULT '',
    background TEXT NOT NULL DEFAULT '',
    abilities TEXT NOT NULL DEFAULT '',
    faction_id TEXT,
    motivation TEXT NOT NULL DEFAULT '',
    goal TEXT NOT NULL DEFAULT '',
    growth_arc TEXT NOT NULL DEFAULT '',
    appearance TEXT NOT NULL DEFAULT '',
    current_status TEXT NOT NULL DEFAULT '',
    first_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    last_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS character_aliases (
    id TEXT PRIMARY KEY NOT NULL,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    alias TEXT NOT NULL,
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    confidence REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_character_aliases_alias
    ON character_aliases (alias);

CREATE TABLE IF NOT EXISTS character_relationships (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    source_character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    target_character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    relationship_type TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    valid_from_chapter INTEGER,
    valid_to_chapter INTEGER,
    source_evidence_id TEXT,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS world_rules (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    category TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    scope TEXT NOT NULL DEFAULT '',
    limitations TEXT NOT NULL DEFAULT '',
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    evidence_id TEXT,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS factions (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    leader_character_id TEXT REFERENCES characters(id) ON DELETE SET NULL,
    parent_faction_id TEXT REFERENCES factions(id) ON DELETE SET NULL,
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS locations (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    parent_location_id TEXT REFERENCES locations(id) ON DELETE SET NULL,
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS props (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    owner_character_id TEXT REFERENCES characters(id) ON DELETE SET NULL,
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS timeline_events (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    story_time TEXT,
    narrative_order INTEGER NOT NULL DEFAULT 0,
    location_id TEXT REFERENCES locations(id) ON DELETE SET NULL,
    involved_characters_json TEXT NOT NULL DEFAULT '[]',
    predecessor_event_id TEXT REFERENCES timeline_events(id) ON DELETE SET NULL,
    successor_event_id TEXT REFERENCES timeline_events(id) ON DELETE SET NULL,
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    is_time_uncertain INTEGER NOT NULL DEFAULT 0 CHECK (is_time_uncertain IN (0, 1)),
    confidence REAL NOT NULL DEFAULT 1.0,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS foreshadowing (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    first_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    expected_payoff_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    payoff_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    involved_characters_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'resolved', 'partial', 'uncertain', 'not_foreshadowing')),
    evidence_id TEXT,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS evidence_links (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    source_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    evidence_type TEXT NOT NULL,
    quote TEXT NOT NULL,
    chapter_id TEXT NOT NULL REFERENCES chapters(id) ON DELETE RESTRICT,
    segment_id TEXT NOT NULL REFERENCES source_segments(id) ON DELETE RESTRICT,
    is_verified INTEGER NOT NULL DEFAULT 0 CHECK (is_verified IN (0, 1)),
    confidence REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_evidence_target ON evidence_links (target_type, target_id);
CREATE INDEX IF NOT EXISTS idx_evidence_segment ON evidence_links (segment_id);

CREATE TABLE IF NOT EXISTS entity_revisions (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    revision_no INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL,
    approval_status TEXT NOT NULL CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    revision_note TEXT,
    created_at TEXT NOT NULL,
    UNIQUE (entity_type, entity_id, revision_no)
);

CREATE TABLE IF NOT EXISTS adaptation_plans (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    title TEXT NOT NULL,
    adaptation_mode TEXT NOT NULL DEFAULT 'faithful' CHECK (adaptation_mode IN ('faithful', 'balanced', 'creative')),
    summary TEXT NOT NULL DEFAULT '',
    theme TEXT NOT NULL DEFAULT '',
    main_conflict TEXT NOT NULL DEFAULT '',
    protagonist_goal TEXT NOT NULL DEFAULT '',
    main_antagonist TEXT NOT NULL DEFAULT '',
    main_storyline TEXT NOT NULL DEFAULT '',
    subplot_plan TEXT NOT NULL DEFAULT '',
    turning_points_json TEXT NOT NULL DEFAULT '[]',
    climax_design TEXT NOT NULL DEFAULT '',
    ending_plan TEXT NOT NULL DEFAULT '',
    revision INTEGER NOT NULL DEFAULT 1,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS adaptation_changes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    adaptation_plan_id TEXT NOT NULL REFERENCES adaptation_plans(id) ON DELETE CASCADE,
    change_type TEXT NOT NULL CHECK (change_type IN ('keep', 'adjust', 'merge', 'remove')),
    description TEXT NOT NULL,
    rationale TEXT NOT NULL DEFAULT '',
    source_chapter_ids_json TEXT NOT NULL DEFAULT '[]',
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS seasons (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    adaptation_plan_id TEXT NOT NULL REFERENCES adaptation_plans(id) ON DELETE CASCADE,
    season_number INTEGER NOT NULL,
    title TEXT NOT NULL,
    synopsis TEXT NOT NULL DEFAULT '',
    core_conflict TEXT NOT NULL DEFAULT '',
    episode_count INTEGER NOT NULL DEFAULT 0,
    climax TEXT NOT NULL DEFAULT '',
    ending_hook TEXT NOT NULL DEFAULT '',
    bridge_to_next TEXT NOT NULL DEFAULT '',
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (adaptation_plan_id, season_number)
);

CREATE TABLE IF NOT EXISTS episodes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    season_id TEXT NOT NULL REFERENCES seasons(id) ON DELETE CASCADE,
    episode_number INTEGER NOT NULL,
    title TEXT NOT NULL,
    synopsis TEXT NOT NULL DEFAULT '',
    core_conflict TEXT NOT NULL DEFAULT '',
    climax TEXT NOT NULL DEFAULT '',
    ending_hook TEXT NOT NULL DEFAULT '',
    next_episode_impact TEXT NOT NULL DEFAULT '',
    estimated_duration INTEGER NOT NULL DEFAULT 120,
    current_script_version_id TEXT,
    approved_script_version_id TEXT,
    needs_revalidation INTEGER NOT NULL DEFAULT 0 CHECK (needs_revalidation IN (0, 1)),
    status TEXT NOT NULL DEFAULT 'draft',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (season_id, episode_number)
);

CREATE INDEX IF NOT EXISTS idx_episodes_season_order ON episodes (season_id, episode_number);

CREATE TABLE IF NOT EXISTS episode_beats (
    id TEXT PRIMARY KEY NOT NULL,
    episode_id TEXT NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    beat_number INTEGER NOT NULL,
    beat_type TEXT NOT NULL,
    description TEXT NOT NULL,
    source_chapter_id TEXT REFERENCES chapters(id) ON DELETE SET NULL,
    evidence_id TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (episode_id, beat_number)
);

CREATE TABLE IF NOT EXISTS script_versions (
    id TEXT PRIMARY KEY NOT NULL,
    episode_id TEXT NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    version_number INTEGER NOT NULL,
    content_json TEXT NOT NULL,
    generation_prompt TEXT,
    provider_id TEXT,
    model_id TEXT,
    estimated_duration INTEGER NOT NULL DEFAULT 0,
    revision_note TEXT,
    is_approved INTEGER NOT NULL DEFAULT 0 CHECK (is_approved IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (episode_id, version_number)
);

CREATE TABLE IF NOT EXISTS scenes (
    id TEXT PRIMARY KEY NOT NULL,
    episode_id TEXT NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    script_version_id TEXT NOT NULL REFERENCES script_versions(id) ON DELETE CASCADE,
    scene_number INTEGER NOT NULL,
    location TEXT NOT NULL DEFAULT '',
    time_description TEXT NOT NULL DEFAULT '',
    scene_description TEXT NOT NULL DEFAULT '',
    characters_json TEXT NOT NULL DEFAULT '[]',
    estimated_duration INTEGER NOT NULL DEFAULT 0,
    content_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (script_version_id, scene_number)
);

CREATE TABLE IF NOT EXISTS continuity_snapshots (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    episode_id TEXT NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    script_version_id TEXT NOT NULL REFERENCES script_versions(id) ON DELETE CASCADE,
    character_states_json TEXT NOT NULL DEFAULT '{}',
    knowledge_json TEXT NOT NULL DEFAULT '{}',
    open_threads_json TEXT NOT NULL DEFAULT '[]',
    prop_states_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS jobs (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    task_type TEXT NOT NULL,
    target_id TEXT,
    idempotency_key TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'paused', 'completed', 'failed', 'cancelled')),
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

CREATE INDEX IF NOT EXISTS idx_jobs_sched ON jobs (status, priority DESC, created_at ASC);

CREATE TABLE IF NOT EXISTS job_steps (
    id TEXT PRIMARY KEY NOT NULL,
    job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    step_no INTEGER NOT NULL,
    step_type TEXT NOT NULL,
    target_ref TEXT,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'running', 'paused', 'completed', 'failed', 'cancelled')),
    input_hash TEXT,
    output_hash TEXT,
    output_ref TEXT,
    attempt INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    updated_at TEXT NOT NULL,
    UNIQUE (job_id, step_no)
);

CREATE TABLE IF NOT EXISTS ai_runs (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    job_id TEXT REFERENCES jobs(id) ON DELETE SET NULL,
    task_type TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    model_id TEXT NOT NULL,
    model_snapshot_json TEXT NOT NULL DEFAULT '{}',
    input_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens INTEGER NOT NULL DEFAULT 0,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL,
    error_message TEXT,
    raw_output_path TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS ai_run_steps (
    id TEXT PRIMARY KEY NOT NULL,
    run_id TEXT NOT NULL REFERENCES ai_runs(id) ON DELETE CASCADE,
    step_number INTEGER NOT NULL,
    step_type TEXT NOT NULL,
    input_hash TEXT,
    output_hash TEXT,
    status TEXT NOT NULL,
    retry_count INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    finished_at TEXT
);

CREATE TABLE IF NOT EXISTS review_issues (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    episode_id TEXT NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
    script_version_id TEXT REFERENCES script_versions(id) ON DELETE SET NULL,
    scene_id TEXT REFERENCES scenes(id) ON DELETE SET NULL,
    issue_type TEXT NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('critical', 'high', 'medium', 'low')),
    description TEXT NOT NULL,
    suggestion TEXT NOT NULL DEFAULT '',
    evidence_id TEXT REFERENCES evidence_links(id) ON DELETE SET NULL,
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'accepted', 'ignored', 'resolved')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS prompt_templates (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    task_type TEXT NOT NULL,
    template TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
