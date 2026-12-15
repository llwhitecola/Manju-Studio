# AGENTS.md — Manju Studio 开发规范与协作契约

本文件定义 Manju Studio 仓库的架构红线、开发规范、代码命名约定、错误处理标准及阶段验证门槛。所有开发者与 AI 代理在本仓库中工作时必须严格遵守。

---

## 1. 项目定位与架构红线

Manju Studio 是一款 **Windows 本地优先的 AI 小说改编与漫剧剧本工作站**，采用 **Tauri 2 + Rust 后端 + React/TypeScript (WebView2) 前端 + SQLite (SQLx)** 架构。

### 绝对禁止（Hard Constraints）
1. **禁止引入 JS/Python 业务后端**：禁止引入 Electron、Node.js 运行时后端或独立 Node/Python HTTP 常驻服务。Node.js 仅用于前端开发构建与测试工具，不随应用发布。
2. **禁止前端直连底层资源**：React 前端不得直接读写数据库、操作任意本地文件系统、读取明文 API Key 或直接向 AI Provider 发起 HTTP 请求；所有业务操作必须经由类型化 Tauri `invoke` / `Channel` / `Event` 与 Rust 后端通信。
3. **禁止静默覆盖原著与已确认数据**：原始小说文件与段落永不可被 AI 覆盖；人工已确认（`approved`）的圣经条目、改编计划与剧本版本不得被自动任务或重新生成静默覆盖，重生成必须产生新版本或草稿。
4. **禁止明文落盘密钥**：API Key 必须通过 Rust 调用 Windows DPAPI（当前 Windows 用户作用域）加密保存于应用私有配置目录；SQLite 中仅存 `api_key_reference`；DPAPI 失败时严禁降级为明文存储；项目导出/备份严禁包含密钥。
5. **禁止静默云端回退**：纯本地模式（`local_only`）仅允许 loopback 地址，拒绝重定向至外部地址；本地模型不可用或云端调用失败时，禁止静默切换到其他云服务。
6. **禁止用假数据冒充功能**：所有界面按钮与业务流程必须连接真实 SQLite 存储与 Rust 业务逻辑（测试环境可使用受控 Mock Provider）。
7. **禁止跨阶段越界开发**：严格按照 `docs/DEVELOPMENT_PLAN.md` 分阶段实施，每次只完成当前阶段目标并提交独立 Git Commit；若发现需求冲突，必须先汇报再修改，不得擅自更改产品范围。

---

## 2. 仓库分层与职责边界

```text
manju-studio/
├── crates/manju-core/     # 纯 Rust 业务核心（不依赖 Tauri，可独立 cargo test）
├── src-tauri/             # Tauri 2 桌面壳、commands、AppState、Windows 平台层（DPAPI/路径/对话框）
├── src/                   # React + Vite + TypeScript 纯 UI 层
├── docs/                  # 架构、PRD、数据库、AI 管道、开发与测试文档
└── tests/fixtures/        # 自动化测试样本（TXT/EPUB/DOCX 与契约样例）
```

### 四层职责
| 层级 | 路径 | 允许职责 | 禁止职责 |
|---|---|---|---|
| **WebView 前端** | `src/` | 页面渲染、表单状态、Zustand UI 状态、Zod 边界校验、调用 `src/lib/ipc` | 业务逻辑计算、SQL 访问、文件 I/O、模型 HTTP 调用、持有密钥 |
| **Tauri 适配层** | `src-tauri/src/commands/` | 注册 `#[tauri::command]`、DTO 校验、权限与路径白名单检查、将调用委托给 `manju-core`、桥接 `Channel`/`Event` | 堆砌复杂领域逻辑、直接拼接 SQL |
| **Windows 平台层** | `src-tauri/src/platform/` | Windows DPAPI 加解密、应用与项目目录解析、符号链接/Reparse Point 规范化校验、系统对话框集成 | 暴露任意 shell/文件系统给前端 |
| **Rust 业务核心** | `crates/manju-core/` | 领域模型、SQLx 仓储与迁移、导入解析、AI Provider 与路由、持久化任务调度、分析/圣经/改编/剧本/审核/导出引擎 | 依赖 `tauri` crate 或 UI 状态 |

---

## 3. 代码命名规范

### Rust（`crates/manju-core` & `src-tauri`）
- **Crate / 模块 / 文件**：`snake_case`（如 `chapter_parser.rs`、`story_bible.rs`）。
- **类型 / Trait / Enum**：`PascalCase`（如 `AiProvider`、`ApprovalStatus`、`ScriptVersion`）。
- **函数 / 变量 / 字段**：`snake_case`；Tauri command 函数统一加领域前缀（如 `project_create`、`novel_import_start`、`script_version_approve`）。
- **DTO 序列化**：跨 IPC 的结构体统一使用 `#[serde(rename_all = "camelCase")]` 并在 `docs/ARCHITECTURE.md` 及契约测试中保持与 TypeScript 一致；数据库实体字段与 SQL 列名保持 `snake_case`。
- **ID 与时间**：所有核心主键统一使用 UUID v4 字符串（`TEXT`）；所有时间戳统一使用 UTC ISO 8601 字符串（`YYYY-MM-DDTHH:MM:SS.fffZ`）。

### TypeScript / React（`src/`）
- **组件文件与组件名**：`PascalCase`（如 `ScriptEditorPage.tsx`、`EpisodeTimeline.tsx`）。
- **Hooks / 工具 / Store**：`camelCase`（如 `useProjectStore.ts`、`src/lib/ipc/projects.ts`）。
- **IPC 封装**：所有 `invoke` 调用必须集中在 `src/lib/ipc/` 下，禁止在页面组件中散落裸 `invoke("...")`。
- **类型定义**：IPC DTO 放置在 `src/lib/ipc/types.ts`（或按领域分文件），与 Rust DTO 严格对应。

### 数据库（SQLite / SQLx）
- 表名：复数 `snake_case`（如 `source_documents`、`character_relationships`）。
- 迁移文件：按应用库与项目库分离存放：
  - `crates/manju-core/migrations/app/0001_init.sql`
  - `crates/manju-core/migrations/project/0001_init.sql`
- 迁移只允许追加新编号文件，禁止修改已发布/已合并的旧迁移文件。

---

## 4. 错误处理与日志规范

### 错误分类（`thiserror`）
`manju-core` 统一定义结构化错误枚举 `ManjuError`，并在 Tauri 边界映射为可序列化的 `AppErrorDto`：
```rust
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppErrorDto {
    pub code: String,          // 稳定机器可读错误码，如 "VALIDATION_INVALID_PATH"、"PROVIDER_AUTH_FAILED"
    pub message: String,       // 面向用户的简体中文可读提示
    pub retryable: bool,       // 前端/调度器是否可重试
    pub details: Option<serde_json::Value>, // 脱敏后的定位信息（不含密钥与完整原文）
}
```

### 错误码前缀规范
- `VALIDATION_*`：参数、路径、Schema 或业务约束校验失败。
- `DB_*`：SQLite 事务、迁移、外键或约束冲突。
- `IMPORT_*`：编码识别、ZIP 安全限制、DRM 拒绝或文档解析错误。
- `PROVIDER_*`：网络连接、超时、429 限流、认证失败、能力不支持或结构化输出校验失败。
- `SECURITY_*`：DPAPI 失败、路径穿越、纯本地模式策略拦截。
- `JOB_*`：任务状态冲突、已取消、租约超时或断点损坏。
- `CONFLICT_*`：试图覆盖已确认数据或删除仍被引用的原著证据。

### 日志脱敏（`tracing`）
- 使用 `tracing` + `tracing-subscriber` 滚动写入应用日志目录。
- 严禁打印完整 API Key、Bearer Token、DPAPI 密文/明文或整章原著全文。
- 错误响应与日志仅记录哈希、章节 ID、段落 ID、token 计数和耗时等诊断信息。

---

## 5. 每阶段必检清单（Quality Gate）

每个开发阶段结束前，必须按顺序执行并通过以下检查（若当前环境缺少 Windows 实机或工具链，必须如实标注未执行项，不得虚报）：

1. **Rust 格式检查**：`cargo fmt --all -- --check`
2. **Rust 静态检查**：`cargo clippy --workspace --all-targets -- -D warnings`
3. **Rust 单元测试与集成测试**：`cargo test --workspace`
4. **前端类型检查**：`npm run typecheck`
5. **前端单元测试**：`npm run test`
6. **前端生产构建**：`npm run build`
7. **文档同步**：更新 `README.md` 与 `docs/DEVELOPMENT_PLAN.md` 中的阶段进展与验证记录。
8. **独立提交**：每个阶段形成清晰、可回滚的 Git Commit。

---

## 6. 工作流程提醒

- 先阅读本文件与 `docs/` 下对应规格文档，再动手编码。
- 所有新功能先定义 Rust 领域类型、DTO、数据库迁移与测试，再写实现与 UI。
- V1 范围严格限定在：**小说导入、小说解析、小说圣经、影视化改编、分集剧本、质量审核、导出与 Windows 发布**；不开发绘图、三视图、视频生成、配音、剪辑、云账号与协作。
