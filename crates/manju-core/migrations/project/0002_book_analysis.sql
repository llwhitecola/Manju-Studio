-- Manju Studio Project Database - Migration v0002
-- Adds whole-book synthesis storage table for Stage 4 Layer 4 analysis.

CREATE TABLE IF NOT EXISTS book_analyses (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    synopsis TEXT NOT NULL DEFAULT '',
    core_theme TEXT NOT NULL DEFAULT '',
    main_storyline TEXT NOT NULL DEFAULT '',
    subplots_json TEXT NOT NULL DEFAULT '[]',
    character_arcs_json TEXT NOT NULL DEFAULT '[]',
    world_overview TEXT NOT NULL DEFAULT '',
    faction_dynamics TEXT NOT NULL DEFAULT '',
    turning_points_json TEXT NOT NULL DEFAULT '[]',
    climax_analysis TEXT NOT NULL DEFAULT '',
    ending_analysis TEXT NOT NULL DEFAULT '',
    foreshadowing_overview_json TEXT NOT NULL DEFAULT '[]',
    model_id TEXT,
    analysis_version INTEGER NOT NULL DEFAULT 1,
    approval_status TEXT NOT NULL DEFAULT 'pending' CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
