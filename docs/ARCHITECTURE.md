# Manju Studio — 总体技术架构设计（ARCHITECTURE）

## 1. 架构总览

Manju Studio 采用 **Tauri 2 + Rust 原生核心 + React/TypeScript (WebView2)** 桌面架构。所有业务状态、数据持久化、文档解析、AI 调用与任务调度均由 Rust 后端统一承担；前端仅负责深色专业工作台界面交互与状态呈现。

```text
┌─────────────────────────────────────────────────────────────────────┐
│ React + Vite + TypeScript + Tailwind + shadcn/ui + Zustand          │
│  ├── 20 个工作台页面 & 剧本编辑器                                     │
│  └── src/lib/ipc/ (Typed invoke() / Channel / Event 客户端 + Zod)    │
└───────────────────────────────┬─────────────────────────────────────┘
                                │ Tauri 2 IPC (Scoped Capabilities)
                                ▼
┌─────────────────────────────────────────────────────────────────────┐
│ Tauri 2 Shell (src-tauri)                                           │
│  ├── commands/    (参数校验、权限检查、DTO 转换、Channel/Event 桥接)    │
│  ├── app_state.rs (SQLite 连接池、任务调度器句柄、Provider Registry)    │
│  └── platform/    (Windows DPAPI、目录管理、安全路径校验、系统对话框)    │
└───────────────────────────────┬─────────────────────────────────────┘
                                │ Rust Library Call (Zero IPC Overhead)
                                ▼
┌─────────────────────────────────────────────────────────────────────┐
│ Rust Core Library (crates/manju-core) — 不依赖 Tauri，可独立测试       │
│  ├── domain/      (实体模型、DTO、错误码、ApprovalStatus 状态机)       │
│  ├── repository/  (SQLx AppDb / ProjectDb 仓储、FTS5、事务与迁移)      │
│  ├── import/      (TXT/EPUB/DOCX 安全解析、章节识别、段落切分)          │
│  ├── analysis/    (四层分析引擎、消歧合并、原文证据核验)                │
│  ├── bible/       (人物/关系/世界观/势力/时间线/伏笔服务)               │
│  ├── adaptation/  (改编总纲、季度规划、分集大纲服务)                    │
│  ├── script/      (Context Builder、剧本生成、时长估算、版本控制)       │
│  ├── review/      (多维质量审核引擎)                                   │
│  ├── retrieval/   (FTS5 trigram + LIKE 回退、可选向量检索接口)         │
│  ├── providers/   (AiProvider trait、Ollama/LM Studio/OpenAI、路由)    │
│  ├── jobs/        (SQLx 持久化调度器、Tokio Semaphore、取消与续跑)      │
│  └── export/      (TXT / Markdown / DOCX / JSON / 一致性备份恢复)       │
└──────────┬──────────────────┬──────────────────┬────────────────────┘
           ▼                  ▼                  ▼
   app.db & project.db   Local Project Dir   Local / Cloud AI APIs
   (SQLite WAL + FTS5)   (source/exports)    (reqwest + rustls)
```

---

## 2. 完整仓库目录设计

```text
manju-studio/
├── AGENTS.md                        # 开发规范、红线与质量门槛
├── README.md                        # 项目总览与环境说明
├── .gitignore
├── Cargo.toml                       # Cargo Workspace 根配置
├── Cargo.lock                       # 锁定依赖版本（V0.1 生成）
├── package.json                     # 前端构建与测试脚本（仅开发期使用）
├── tsconfig.json
├── vite.config.ts
├── tailwind.config.ts
├── docs/
│   ├── PRD.md                       # 产品需求文档
│   ├── ARCHITECTURE.md              # 总体架构与 IPC/安全规范
│   ├── DATABASE.md                  # 双库 Schema、索引与迁移规范
│   ├── AI_PIPELINE.md               # AI Provider、路由、RAG 与任务调度
│   ├── DEVELOPMENT_PLAN.md          # V0.1～V1.0 分阶段开发计划
│   └── TEST_PLAN.md                 # 测试策略与 Windows 验收清单
├── src/                             # React + TypeScript 前端（仅 UI）
│   ├── main.tsx
│   ├── app/                         # 路由、主布局（侧边栏/顶栏/底部任务栏）
│   ├── features/                    # 按业务领域组织的 20 个页面与组件
│   │   ├── dashboard/
│   │   ├── projects/
│   │   ├── import/
│   │   ├── reader/
│   │   ├── analysis/
│   │   ├── bible/
│   │   ├── adaptation/
│   │   ├── script-editor/
│   │   ├── review/
│   │   ├── models/
│   │   ├── tasks/
│   │   ├── export/
│   │   └── settings/
│   ├── components/                  # shadcn/ui 基础组件与通用业务组件
│   ├── stores/                      # Zustand UI 状态（当前项目、侧栏、草稿态）
│   └── lib/
│       └── ipc/                     # 类型化 Tauri invoke / Channel / Event 封装
├── src-tauri/                       # Tauri 2 桌面应用壳
│   ├── Cargo.toml
│   ├── tauri.conf.json              # 窗口、CSP、NSIS 打包配置
│   ├── capabilities/
│   │   └── default.json             # 最小权限 capability 定义
│   ├── icons/                       # Windows 应用图标
│   └── src/
│       ├── main.rs
│       ├── lib.rs                   # Tauri Builder 与命令注册
│       ├── app_state.rs             # 全局共享状态（AppDb、ProjectPools、Scheduler）
│       ├── commands/                # 按模块拆分的 Tauri commands
│       │   ├── mod.rs
│       │   ├── project.rs
│       │   ├── import.rs
│       │   ├── reader.rs
│       │   ├── model.rs
│       │   ├── job.rs
│       │   ├── analysis.rs
│       │   ├── bible.rs
│       │   ├── adaptation.rs
│       │   ├── script.rs
│       │   ├── review.rs
│       │   └── export.rs
│       └── platform/                # Windows 平台适配层
│           ├── mod.rs
│           ├── dpapi.rs             # Windows DPAPI 密钥加解密
│           ├── paths.rs             # 应用根目录/项目目录规范化与安全检查
│           └── logging.rs           # tracing 脱敏滚动日志初始化
├── crates/
│   └── manju-core/                  # 纯 Rust 业务核心（零 Tauri 依赖）
│       ├── Cargo.toml
│       ├── migrations/
│       │   ├── app/                 # app.db 迁移脚本
│       │   └── project/             # project.db 迁移脚本
│       ├── src/
│       │   ├── lib.rs
│       │   ├── error.rs             # ManjuError 与错误码定义
│       │   ├── domain/
│       │   ├── repository/
│       │   ├── import/
│       │   ├── analysis/
│       │   ├── bible/
│       │   ├── adaptation/
│       │   ├── script/
│       │   ├── review/
│       │   ├── retrieval/
│       │   ├── providers/
│       │   ├── jobs/
│       │   └── export/
│       └── tests/                   # Rust 集成测试与契约测试
└── tests/
    └── fixtures/                    # TXT/EPUB/DOCX 样本与 Schema 契约样例
```

### 运行期用户数据目录结构（Windows）
用户首次启动可自定义数据根目录（默认 `D:\ManjuStudio` 或用户选定目录）：
```text
ManjuStudio/
├── Config/
│   ├── app.db                       # 应用级数据库（项目索引、模型配置、任务路由、全局设置）
│   └── secrets/                     # DPAPI 加密后的密钥密文文件（按 api_key_reference 索引）
├── Logs/                            # 脱敏滚动日志文件
├── Models/                          # 可选本地词表/缓存目录
├── Backups/<project_uuid>/           # 独立的一致性备份与迁出的旧版备份
└── Projects/
    └── <project_uuid>/
        ├── project.db               # 项目唯一权威数据库（SQLite WAL）
        ├── source/                  # 原始导入小说（只读留存，永不覆盖）
        ├── analysis/                # 可选导出的分析报告副本
        ├── bible/                   # 可选导出的圣经副本
        ├── adaptation/              # 可选导出的改编副本
        ├── scripts/                 # 可选导出的剧本副本
        ├── exports/                 # 用户主动导出的 TXT/MD/DOCX/JSON
        ├── cache/                   # 可重建的临时缓存
        └── backups/                 # 兼容旧版的项目内备份目录
```

---

## 3. Tauri 2 IPC 通信与契约规范

### 3.1 通信模式分工
| 机制 | 用途 | 约束 |
|---|---|---|
| `invoke(command, args)` | 请求/响应型操作（CRUD、查询、触发长任务返回 `jobId`） | 全部经 `src/lib/ipc/` 封装；返回 `Result<T, AppErrorDto>` |
| `tauri::ipc::Channel<T>` | 绑定单次调用的流式输出（AI 流式预览、大文件导入进度） | 仅作实时预览与进度反馈，正式数据落库以 SQLite 为准 |
| `app.emit(event, payload)` | 广播全局状态变化（`job:status_changed`、`project:backup_done`） | 前端窗口重载后必须重新通过 `invoke` 拉取 SQLite 真值 |

### 3.2 命令命名与核心命令清单
统一采用 `<domain>_<action>` 命名风格：
- **项目**：`project_list`, `project_create`, `project_get`, `project_update`, `project_duplicate`, `project_archive`, `project_delete`, `project_backup`, `project_restore`
- **导入与阅读**：`novel_import_preview`, `novel_import_commit`, `novel_import_cancel`, `chapter_list`, `chapter_get_segments`, `chapter_split`, `chapter_merge`, `chapter_reorder`, `novel_search`
- **模型与隐私**：`model_profile_list`, `model_profile_upsert`, `model_profile_delete`, `model_profile_test`, `model_profile_list_remote_models`, `task_route_get_all`, `task_route_update`, `privacy_policy_get`, `privacy_policy_update`
- **任务调度**：`job_list`, `job_get`, `job_pause`, `job_resume`, `job_cancel`, `job_retry`
- **分析与圣经**：`analysis_dispatch_preview`, `analysis_start`（可指定单章）, `bible_characters_list`, `bible_entity_upsert`, `bible_entity_set_approval`, `bible_evidence_resolve`
- **改编与剧本**：`adaptation_generate_plan`, `adaptation_generate_episodes`, `script_generate_episode`, `script_save_draft`, `script_approve_version`, `script_diff_versions`, `script_estimate_duration`
- **审核与导出**：`review_target_get`, `review_run_episode`, `review_issues_list`, `review_issue_update_status`, `export_generate`

逐章分析先通过 `analysis_dispatch_preview` 获取模型、接收地址、配置版本及章节发送范围。远程请求由用户确认后，`analysis_start`、`job_resume` 或 `job_retry` 携带 `confirmationKey`。启动执行前重新核对实际路由与内容范围。`job:execution_error` 携带项目 ID 和 `AppErrorDto`。

`review_run_episode` 返回实际剧本版本、跳过 AI 检查的原因和该版本的问题记录。`review_target_get` 与导出共用默认版本规则。`review_issues_list` 支持按 `scriptVersionId` 查询。

### 3.3 文本偏移与编码约定
- Rust 与 SQLite 内部统一使用 **UTF-8 字节偏移**（并保证落在 `str::is_char_boundary` 边界），同时以 `segment_id` 作为主证据定位键。
- 返回前端高亮定位时，优先返回 `segment_id` + 段落内 UTF-16 代码单元偏移，避免 JavaScript UTF-16 字符串索引与 Rust UTF-8 字节索引错位。

---

## 4. Tauri 2 安全设计与最小权限

1. **Capabilities 最小权限**：
   - `src-tauri/capabilities/default.json` 仅授予 `core:default` 与受限的对话框权限（`dialog:allow-open` / `dialog:allow-save`）。
   - **禁止**开启通用 `shell`、`fs` 任意路径读写或 `http` 前端插件权限；所有文件读写和 HTTP 请求均在 Rust 侧完成并受策略约束。
2. **严格 CSP**：
   - 仅允许加载打包后的本地资源（`default-src 'self'`），禁止远程脚本、内联执行与外部 iframe；不启用远程网页 IPC。
3. **路径与文件安全**：
   - 导入文件必须来自用户通过系统对话框选中的路径；项目写入严格限制在规范化后的项目根目录内。
   - Rust 平台层通过 `dunce::canonicalize` / Windows Reparse Point 检查阻止路径穿越（`..`）和符号链接逃逸。
4. **不可信文档防护（EPUB / DOCX）**：
   - 限制 ZIP 解压总大小、单文件大小、最大条目数与压缩比（防 Zip Bomb）。
   - 拒绝包含路径穿越的 ZIP 条目、禁用 XML 外部实体（XXE）、忽略宏/脚本/远程资源引用。
   - 提示词模板中将原著文本严格隔离在数据定界块内，防止 Prompt Injection。
5. **凭据与网络隔离**：
   - API Key 通过 Windows DPAPI（`CryptProtectData` / `CryptUnprotectData`，当前用户作用域）加密存于 `Config/secrets/<ref>.bin`。
   - 前端只能提交新密钥（只写）或查看掩码状态（`hasKey: true`），永不返回明文密钥。
   - `local_only` 模式下，HTTP 客户端校验目标主机必须为 `127.0.0.1` / `::1` / `localhost`，并禁用跨主机重定向；HTTPS 默认启用 `rustls` 证书校验。

---

## 5. 异步并发与资源隔离

- **Tokio 运行时**：管理 SQLx 异步连接池、AI HTTP 流式请求与任务调度器。
- **CPU 密集隔离**：TXT 编码检测、EPUB/DOCX 解压解析、DOCX 导出与大规模索引构建一律放入 `tokio::task::spawn_blocking`，并通过并发信号量限制峰值内存。
- **短事务原则**：禁止在持有 SQLite 写事务期间等待网络响应；模型调用在事务外执行，校验通过后再开短事务原子写入产物并推进步骤状态。
- **取消语义**：使用 `tokio_util::sync::CancellationToken` 贯穿导入任务、AI 请求与调度器；取消时立即中断在途 HTTP 请求且不提交已取消步骤的产物。

---

## 6. 主要技术风险与缓解策略

| 风险 | 影响 | 缓解策略 |
|---|---|---|
| Windows 工具链依赖（MSVC + WebView2 + SQLx 编译） | 本地编译或打包失败 | 先在 Windows 锁定 `Cargo.lock` 与 `package-lock.json`；离线安装包打包前实机验证 WebView2 分发策略 |
| SQLite FTS5 `trigram` 与中文短词（1~2 字人名） | 2 字人物名无法命中 trigram 索引 | 启动时自检 `fts5` 与 `trigram` 支持；查询长度 `< 3` 个 Unicode 字符时自动回退参数化 `LIKE` + `character_aliases` 精确索引 |
| 本地小模型 JSON 结构化输出不稳定 | 解析失败、字段缺失或幻觉引用 | 优先使用 Provider 原生结构化输出；失败时执行有限次（≤2）带错误诊断的修复重试；强制通过 `serde` + `jsonschema` + 原文引用核验后才落库 |
| 50 万字小说内存与 UI 渲染压力 | 界面卡顿或 OOM | 后端流式分块入库；前端章节与段落分页按需加载；Context Builder 按 Token 预算动态裁剪 |
| 并发写 SQLite 触发 `SQLITE_BUSY` | 任务或自动保存报错 | 开启 WAL 模式与 `busy_timeout(5000)`；按项目单写池或串行化短事务提交 |
| 异常断电/强制退出导致任务状态卡在 `running` | 续跑失败或重复调用 | 引入 `lease_until` 与 `heartbeat_at`，重启启动时自动回收过期租约任务为 `pending` 供安全重试 |
