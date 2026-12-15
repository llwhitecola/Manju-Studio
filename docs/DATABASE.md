# Manju Studio — 数据库设计规范（DATABASE）

## 1. 双库隔离架构

Manju Studio 采用 **应用级 `app.db` + 每项目独立 `project.db`** 的双层 SQLite 架构：

- **`Config/app.db`**：保存项目索引列表、全局模型配置（`model_profiles`）、全局任务路由（`task_routes`）与软件全局设置（`app_settings`）。
- **`Projects/<project_id>/project.db`**：单本小说项目的唯一权威数据源，保存原著、章节、段落、FTS5 索引、分析结果、小说圣经、改编规划、分集剧本、连续性快照、质量审核、项目任务与 AI 调用日志。
- **跨库引用原则**：`project.db` 中涉及的 `provider_id` / `model_id` 为逻辑引用（无跨库外键）；`ai_runs` 保存执行时的非敏感配置快照（模型名、温度、上下文上限等），确保切换或删除全局模型配置后历史记录仍可读。

### 通用约束与 SQLite 连接初始化
每次打开 `app.db` 或 `project.db` 连接池时，必须在 SQLx `SqliteConnectOptions` 中强制启用：
- `PRAGMA foreign_keys = ON;`
- `PRAGMA journal_mode = WAL;`
- `PRAGMA synchronous = NORMAL;`
- `PRAGMA busy_timeout = 5000;`

启动自检：执行 `SELECT sqlite_compileoption_used('ENABLE_FTS5');` 并创建临时 `trigram` FTS5 验证，确保中文三字元组索引可用。

### 通用字段规范
- 所有主键：`id TEXT PRIMARY KEY`（UUID v4 字符串）。
- 时间字段：`created_at TEXT NOT NULL`、`updated_at TEXT NOT NULL`（UTC ISO 8601）。
- 审核状态枚举（CHECK 约束）：`pending` | `approved` | `modified` | `rejected` | `conflict`。
- 所有 JSON 列（`*_json`）在 Rust 仓储层写入前必须通过 `serde` 与 `jsonschema` 校验。

---

## 2. 应用库 `app.db` 表结构

迁移路径：`crates/manju-core/migrations/app/`

| 表名 | 核心字段与约束 | 说明 |
|---|---|---|
| `project_registry` | `id TEXT PK`, `name TEXT NOT NULL`, `description TEXT NOT NULL DEFAULT ''`, `root_path TEXT NOT NULL UNIQUE`, `status TEXT NOT NULL CHECK(status IN ('active','archived'))`, `last_opened_at TEXT`, `created_at TEXT NOT NULL`, `updated_at TEXT NOT NULL` | 全局项目目录索引，支持快速列表、搜索与迁移注册 |
| `model_profiles` | `id TEXT PK`, `name TEXT NOT NULL UNIQUE`, `provider_type TEXT NOT NULL CHECK(provider_type IN ('ollama','lm_studio','openai_compatible','openai','anthropic'))`, `base_url TEXT NOT NULL`, `api_path TEXT`, `model_name TEXT NOT NULL`, `api_key_reference TEXT`, `is_local INTEGER NOT NULL CHECK(is_local IN (0,1))`, `context_length INTEGER NOT NULL`, `max_output_tokens INTEGER NOT NULL`, `temperature REAL NOT NULL`, `timeout_secs INTEGER NOT NULL`, `max_concurrency INTEGER NOT NULL DEFAULT 1`, `capabilities_json TEXT NOT NULL`, `is_default INTEGER NOT NULL DEFAULT 0`, `enabled INTEGER NOT NULL DEFAULT 1`, `config_revision INTEGER NOT NULL DEFAULT 1`, `created_at`, `updated_at` | 仅存 `api_key_reference`，严禁存明文 API Key |
| `task_routes` | `task_type TEXT PK`, `model_profile_id TEXT NOT NULL REFERENCES model_profiles(id) ON DELETE RESTRICT`, `fallback_policy TEXT NOT NULL DEFAULT 'none'`, `config_revision INTEGER NOT NULL DEFAULT 1`, `updated_at TEXT NOT NULL` | 按 10 类任务分别路由模型 |
| `app_settings` | `key TEXT PK`, `value_json TEXT NOT NULL`, `updated_at TEXT NOT NULL` | 隐私策略（`local_only` / `hybrid` / `cloud_first`）、默认工作目录、语速配置、主题等 |

---

## 3. 项目库 `project.db` 表结构

迁移路径：`crates/manju-core/migrations/project/`

### 3.1 项目与原著层（4 张表 + FTS5 虚表）
1. **`projects`**：`id`, `name`, `description`, `cover_path`, `source_title`, `adaptation_type`, `target_episode_duration` (默认 120), `min_episode_duration` (60), `max_episode_duration` (180), `fidelity_level`, `narrative_style`, `pacing`, `language`, `status`, `created_at`, `updated_at`。
2. **`source_documents`**：`id`, `project_id FK`, `file_name`, `file_type CHECK('txt','epub','docx')`, `original_path`, `stored_rel_path`, `content_hash` (SHA-256), `encoding`, `character_count`, `doc_version INTEGER NOT NULL DEFAULT 1`, `import_status`, `created_at`, `updated_at`。重新导入时创建新版本，旧证据不失效。
3. **`chapters`**：`id`, `project_id FK`, `document_id FK`, `chapter_number INTEGER NOT NULL`, `volume_number INTEGER`, `volume_title TEXT`, `title TEXT NOT NULL`, `content TEXT NOT NULL`, `word_count INTEGER NOT NULL`, `start_offset INTEGER NOT NULL`, `end_offset INTEGER NOT NULL`, `confidence REAL NOT NULL DEFAULT 1.0`, `is_ignored INTEGER NOT NULL DEFAULT 0`, `analysis_status TEXT NOT NULL DEFAULT 'pending'`, `created_at`, `updated_at`。
   - 索引：`idx_chapters_doc_order(document_id, chapter_number)`（支持手动重排，**不以 `title` 为唯一键**）。
4. **`source_segments`**：`id`, `chapter_id FK ON DELETE RESTRICT`, `segment_index INTEGER NOT NULL`, `content TEXT NOT NULL`, `start_offset INTEGER NOT NULL`, `end_offset INTEGER NOT NULL`, `embedding BLOB NULL`, `created_at`, `updated_at`。
   - 索引：`UNIQUE(chapter_id, segment_index)`。
   - **FTS5 虚表 `source_segments_fts`**：`CREATE VIRTUAL TABLE source_segments_fts USING fts5(segment_id UNINDEXED, chapter_id UNINDEXED, content, tokenize='trigram');`（可随时从 `source_segments` 重建）。

### 3.2 章节分析与小说圣经层（10 张表）
5. **`chapter_summaries`**：`id`, `chapter_id FK`, `summary`, `events_json`, `characters_json`, `locations_json`, `foreshadowing_json`, `world_info_json`, `props_json`, `model_id`, `analysis_version INTEGER NOT NULL`, `status`, `created_at`, `updated_at`。
6. **`characters`**：`id`, `project_id FK`, `name`, `gender`, `age`, `identity`, `description`, `personality`, `background`, `abilities`, `faction_id`, `motivation`, `goal`, `growth_arc`, `appearance`, `current_status`, `first_chapter_id`, `last_chapter_id`, `approval_status`, `created_at`, `updated_at`。
7. **`character_aliases`**：`id`, `character_id FK ON DELETE CASCADE`, `alias NOT NULL`, `source_chapter_id`, `confidence REAL NOT NULL`, `created_at`, `updated_at`。
   - 索引：`idx_character_aliases_alias(alias)`。
8. **`character_relationships`**：`id`, `project_id FK`, `source_character_id FK`, `target_character_id FK`, `relationship_type`, `description`, `valid_from_chapter INTEGER`, `valid_to_chapter INTEGER`, `source_evidence_id`, `approval_status`, `created_at`, `updated_at`。支持同一对人物在不同章节区间拥有不同关系记录。
9. **`world_rules`**：`id`, `project_id FK`, `category`, `title`, `description`, `scope`, `limitations`, `source_chapter_id`, `evidence_id`, `approval_status`, `created_at`, `updated_at`。
10. **`factions`**：`id`, `project_id FK`, `name`, `description`, `leader_character_id`, `parent_faction_id`, `source_chapter_id`, `approval_status`, `created_at`, `updated_at`。
11. **`locations`**（补充表）：`id`, `project_id FK`, `name`, `description`, `parent_location_id FK`, `source_chapter_id`, `approval_status`, `created_at`, `updated_at`。
12. **`props`**（补充表）：`id`, `project_id FK`, `name`, `description`, `owner_character_id FK`, `source_chapter_id`, `approval_status`, `created_at`, `updated_at`。
13. **`timeline_events`**：`id`, `project_id FK`, `title`, `description`, `story_time`, `narrative_order INTEGER NOT NULL`, `location_id FK`, `involved_characters_json`, `predecessor_event_id`, `successor_event_id`, `source_chapter_id`, `is_time_uncertain INTEGER NOT NULL DEFAULT 0`, `confidence REAL`, `approval_status`, `created_at`, `updated_at`。
14. **`foreshadowing`**：`id`, `project_id FK`, `title`, `description`, `first_chapter_id`, `expected_payoff_chapter_id`, `payoff_chapter_id`, `involved_characters_json`, `status CHECK('open','resolved','partial','uncertain','not_foreshadowing')`, `evidence_id`, `approval_status`, `created_at`, `updated_at`。

### 3.3 证据链与版本审计层（2 张表）
15. **`evidence_links`**：`id`, `project_id FK`, `source_type`, `source_id`, `target_type`, `target_id`, `evidence_type`, `quote TEXT NOT NULL`, `chapter_id FK ON DELETE RESTRICT`, `segment_id FK ON DELETE RESTRICT`, `is_verified INTEGER NOT NULL DEFAULT 0`, `confidence REAL`, `created_at`, `updated_at`。
    - 索引：`idx_evidence_target(target_type, target_id)`、`idx_evidence_segment(segment_id)`。
    - **完整性约束**：仓储层写入事务中必须核对 `quote` 确为 `source_segments.content` 的子串；未核实引用 `is_verified = 0`，严禁伪装为已确认事实；原著段落受 `ON DELETE RESTRICT` 保护，凡被引用均禁止删除。
16. **`entity_revisions`**（补充表）：`id`, `project_id FK`, `entity_type`, `entity_id`, `revision_no INTEGER NOT NULL`, `snapshot_json TEXT NOT NULL`, `approval_status`, `revision_note`, `created_at`；`UNIQUE(entity_type, entity_id, revision_no)`。记录圣经与改编核心实体的历史快照，支持回滚与对比。

### 3.4 影视化改编与剧本层（8 张表）
17. **`adaptation_plans`**：`id`, `project_id FK`, `title`, `adaptation_mode CHECK('faithful','balanced','creative')`, `summary`, `theme`, `main_conflict`, `protagonist_goal`, `main_antagonist`, `main_storyline`, `subplot_plan`, `turning_points_json`, `climax_design`, `ending_plan`, `revision INTEGER NOT NULL DEFAULT 1`, `approval_status`, `created_at`, `updated_at`。
18. **`adaptation_changes`**（补充表）：`id`, `project_id FK`, `adaptation_plan_id FK`, `change_type CHECK('keep','adjust','merge','remove')`, `description`, `rationale`, `source_chapter_ids_json`, `approval_status`, `created_at`, `updated_at`。
19. **`seasons`**：`id`, `project_id FK`, `adaptation_plan_id FK`, `season_number INTEGER NOT NULL`, `title`, `synopsis`, `core_conflict`, `episode_count`, `climax`, `ending_hook`, `bridge_to_next`, `approval_status`, `created_at`, `updated_at`；`UNIQUE(adaptation_plan_id, season_number)`。
20. **`episodes`**：`id`, `project_id FK`, `season_id FK`, `episode_number INTEGER NOT NULL`, `title`, `synopsis`, `core_conflict`, `climax`, `ending_hook`, `next_episode_impact`, `estimated_duration INTEGER NOT NULL DEFAULT 120`, `current_script_version_id`, `approved_script_version_id`, `needs_revalidation INTEGER NOT NULL DEFAULT 0`, `status`, `created_at`, `updated_at`；`UNIQUE(season_id, episode_number)`。
21. **`episode_beats`**：`id`, `episode_id FK ON DELETE CASCADE`, `beat_number INTEGER NOT NULL`, `beat_type`, `description`, `source_chapter_id`, `evidence_id`, `created_at`, `updated_at`；`UNIQUE(episode_id, beat_number)`。
22. **`script_versions`**：`id`, `episode_id FK`, `version_number INTEGER NOT NULL`, `content_json TEXT NOT NULL`, `generation_prompt`, `provider_id`, `model_id`, `estimated_duration INTEGER NOT NULL`, `revision_note`, `is_approved INTEGER NOT NULL DEFAULT 0`, `created_at`, `updated_at`；`UNIQUE(episode_id, version_number)`。
23. **`scenes`**：`id`, `episode_id FK`, `script_version_id FK ON DELETE CASCADE`, `scene_number INTEGER NOT NULL`, `location`, `time_description`, `scene_description`, `characters_json`, `estimated_duration INTEGER NOT NULL`, `content_json TEXT NOT NULL`, `created_at`, `updated_at`；**`UNIQUE(script_version_id, scene_number)`**（归属版本而非直接覆盖分集，确保重生成不覆盖已确认剧本）。
24. **`continuity_snapshots`**（补充表）：`id`, `project_id FK`, `episode_id FK`, `script_version_id FK`, `character_states_json`, `knowledge_json`, `open_threads_json`, `prop_states_json`, `created_at`。仅按已批准剧本版本生成，用于后续分集的连续性与防剧透控制。

### 3.5 调度、AI 审计、质量审核与模板层（6 张表）
25. **`jobs`**（补充表）：`id`, `project_id FK`, `task_type`, `target_id`, `idempotency_key TEXT NOT NULL UNIQUE`, `status CHECK('pending','running','paused','completed','failed','cancelled')`, `priority INTEGER NOT NULL DEFAULT 0`, `attempt INTEGER NOT NULL DEFAULT 0`, `max_attempts INTEGER NOT NULL DEFAULT 3`, `progress REAL NOT NULL DEFAULT 0.0`, `current_step TEXT`, `input_json TEXT NOT NULL`, `checkpoint_json`, `lease_until TEXT`, `heartbeat_at TEXT`, `last_error TEXT`, `created_at`, `updated_at`。
    - 索引：`idx_jobs_sched(status, priority DESC, created_at ASC)`。
26. **`job_steps`**（补充表）：`id`, `job_id FK ON DELETE CASCADE`, `step_no INTEGER NOT NULL`, `step_type`, `target_ref`, `status`, `input_hash`, `output_hash`, `output_ref`, `attempt INTEGER NOT NULL DEFAULT 0`, `last_error`, `updated_at`；`UNIQUE(job_id, step_no)`。
27. **`ai_runs`**：`id`, `project_id FK`, `job_id`, `task_type`, `provider_id`, `model_id`, `model_snapshot_json`, `input_tokens`, `output_tokens`, `duration_ms`, `status`, `error_message`, `raw_output_path`, `created_at`。记录每次实际模型网络调用（与 `jobs` 一对多）。
28. **`ai_run_steps`**：`id`, `run_id FK ON DELETE CASCADE`, `step_number INTEGER NOT NULL`, `step_type`, `input_hash`, `output_hash`, `status`, `retry_count`, `started_at`, `finished_at`。
29. **`review_issues`**：`id`, `project_id FK`, `episode_id FK`, `script_version_id`, `scene_id`, `issue_type`, `severity CHECK('critical','high','medium','low')`, `description`, `suggestion`, `evidence_id`, `status CHECK('open','accepted','ignored','resolved')`, `created_at`, `updated_at`。
30. **`prompt_templates`**：`id`, `project_id`, `name`, `task_type`, `template`, `version INTEGER NOT NULL`, `is_default INTEGER NOT NULL DEFAULT 0`, `created_at`, `updated_at`。

---

## 4. 迁移与一致性备份规范

1. **版本化迁移**：使用 `sqlx::migrate!("./migrations/app")` 与 `sqlx::migrate!("./migrations/project")` 在打开数据库时自动执行前向迁移；已合并迁移严禁篡改。
2. **安全备份**：严禁在 WAL 模式下直接复制 `project.db` 而忽略 `-wal`/`-shm` 文件。备份必须使用 `VACUUM INTO '<backup_db_path>'`（或先关闭连接并执行 `PRAGMA wal_checkpoint(TRUNCATE)`）生成自包含的一致性快照，再与 `source/` 等必要目录一起打包为备份包，并写入 SHA-256 校验清单。
3. **备份安全边界**：项目备份包**绝不包含** `app.db` 中的密钥引用或 `Config/secrets/` 下的 DPAPI 密文；迁移到新电脑后仅需重新配置 AI 模型 API Key。
