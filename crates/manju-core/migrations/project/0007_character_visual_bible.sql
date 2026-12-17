-- Manju Studio Project Database - Migration v0007
-- Stage 9: Character Visual Bible (profiles, multi-looks, reference assets, revisions)

CREATE TABLE IF NOT EXISTS character_visual_profiles (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE RESTRICT,
    apparent_age TEXT NOT NULL DEFAULT '',
    gender_expression TEXT NOT NULL DEFAULT '',
    height TEXT NOT NULL DEFAULT '',
    body_type TEXT NOT NULL DEFAULT '',
    body_proportions TEXT NOT NULL DEFAULT '',
    temperament TEXT NOT NULL DEFAULT '',
    silhouette TEXT NOT NULL DEFAULT '',
    face_shape TEXT NOT NULL DEFAULT '',
    facial_features_json TEXT NOT NULL DEFAULT '{}',
    eyes_json TEXT NOT NULL DEFAULT '{}',
    hair_json TEXT NOT NULL DEFAULT '{}',
    body_details_json TEXT NOT NULL DEFAULT '{}',
    skin_tone TEXT NOT NULL DEFAULT '',
    distinctive_features_json TEXT NOT NULL DEFAULT '[]',
    color_palette_json TEXT NOT NULL DEFAULT '{}',
    fixed_traits_json TEXT NOT NULL DEFAULT '[]',
    variable_traits_json TEXT NOT NULL DEFAULT '[]',
    other_traits_json TEXT NOT NULL DEFAULT '{}',
    visual_style TEXT NOT NULL DEFAULT '',
    visual_description TEXT NOT NULL DEFAULT '',
    positive_prompt TEXT NOT NULL DEFAULT '',
    negative_prompt TEXT NOT NULL DEFAULT '',
    evidence_json TEXT NOT NULL DEFAULT '[]',
    locked_sections_json TEXT NOT NULL DEFAULT '{}',
    approval_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    is_locked INTEGER NOT NULL DEFAULT 0 CHECK (is_locked IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (project_id, character_id)
);

CREATE INDEX IF NOT EXISTS idx_cvp_project_status
    ON character_visual_profiles (project_id, approval_status);

CREATE TABLE IF NOT EXISTS character_visual_looks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE RESTRICT,
    look_name TEXT NOT NULL,
    look_type TEXT NOT NULL DEFAULT 'default',
    age_stage TEXT NOT NULL DEFAULT '',
    chapter_start INTEGER,
    chapter_end INTEGER,
    episode_start INTEGER,
    episode_end INTEGER,
    story_stage TEXT NOT NULL DEFAULT '',
    outfit TEXT NOT NULL DEFAULT '',
    hairstyle TEXT NOT NULL DEFAULT '',
    accessories_json TEXT NOT NULL DEFAULT '[]',
    footwear TEXT NOT NULL DEFAULT '',
    body_condition TEXT NOT NULL DEFAULT '',
    color_palette_json TEXT NOT NULL DEFAULT '{}',
    visual_description TEXT NOT NULL DEFAULT '',
    positive_prompt TEXT NOT NULL DEFAULT '',
    negative_prompt TEXT NOT NULL DEFAULT '',
    is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0, 1)),
    sort_order INTEGER NOT NULL DEFAULT 0,
    approval_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    is_locked INTEGER NOT NULL DEFAULT 0 CHECK (is_locked IN (0, 1)),
    version INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cvl_project ON character_visual_looks (project_id);
CREATE INDEX IF NOT EXISTS idx_cvl_character ON character_visual_looks (character_id, sort_order ASC);
CREATE INDEX IF NOT EXISTS idx_cvl_approval ON character_visual_looks (approval_status);

CREATE TABLE IF NOT EXISTS character_visual_assets (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE RESTRICT,
    look_id TEXT REFERENCES character_visual_looks(id) ON DELETE SET NULL,
    asset_type TEXT NOT NULL DEFAULT 'other'
        CHECK (asset_type IN (
            'portrait',
            'face_reference',
            'full_body_front',
            'full_body_side',
            'full_body_back',
            'turnaround',
            'expression',
            'costume',
            'detail',
            'color_reference',
            'pose_reference',
            'other'
        )),
    file_name TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    file_size INTEGER NOT NULL DEFAULT 0,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    sha256 TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    tags_json TEXT NOT NULL DEFAULT '[]',
    sort_order INTEGER NOT NULL DEFAULT 0,
    is_locked INTEGER NOT NULL DEFAULT 0 CHECK (is_locked IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cva_project ON character_visual_assets (project_id);
CREATE INDEX IF NOT EXISTS idx_cva_character ON character_visual_assets (character_id, sort_order ASC);
CREATE INDEX IF NOT EXISTS idx_cva_look ON character_visual_assets (look_id);
CREATE INDEX IF NOT EXISTS idx_cva_type ON character_visual_assets (asset_type);
CREATE INDEX IF NOT EXISTS idx_cva_sha256 ON character_visual_assets (sha256);

CREATE TABLE IF NOT EXISTS character_visual_revisions (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE RESTRICT,
    character_id TEXT NOT NULL REFERENCES characters(id) ON DELETE RESTRICT,
    look_id TEXT REFERENCES character_visual_looks(id) ON DELETE SET NULL,
    revision_number INTEGER NOT NULL,
    snapshot_json TEXT NOT NULL,
    change_source TEXT NOT NULL DEFAULT 'user',
    change_reason TEXT NOT NULL DEFAULT '',
    approval_status TEXT NOT NULL DEFAULT 'pending'
        CHECK (approval_status IN ('pending', 'approved', 'modified', 'rejected', 'conflict')),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cvr_char_rev
    ON character_visual_revisions (character_id, revision_number DESC);
