# Manju Studio

> **AI 小说改编与漫剧剧本工作站** — Windows 本地优先的长篇小说知识工程与连续短篇漫剧剧本创作软件（V1.0.2）

## 项目简介

Manju Studio 将用户导入的 **TXT / EPUB / DOCX** 长篇小说（10 万～50 万字，架构支持进一步扩展）转化为结构化本地知识库，通过分层 AI 分析、人工审核确认与可控改编，生成每集 1～3 分钟的标准化连续 AI 漫剧分集剧本。

核心工作流：

```text
小说导入 → 章节解析 → 全书分析 → 小说圣经 → 影视化改编 → 季度规划 → 分集大纲 → 分集剧本 → 质量审核 → 导出
```

### 核心特性（V1.0）
- **本地优先与项目隔离**：应用级 `app.db` + 每项目独立 `project.db`（SQLite WAL），支持独立迁移、一致性备份与恢复。
- **原著可追溯（Evidence Chain）**：人物设定、世界观规则、时间线、伏笔、改编决定与审核问题均关联原著章节与段落证据；原始小说与已确认内容禁止被 AI 静默覆盖。
- **分层长文本分析与持久化调度**：基于 Rust Tokio + SQLx 的持久化任务调度器，支持断点续跑、暂停、取消、单章重跑与指数退避重试。
- **混合 AI 模型管理与隐私控制**：支持 Ollama、LM Studio、OpenAI 兼容接口；支持纯本地 / 混合 / 云端优先模式；API Key 经 Windows DPAPI 加密存储。
- **专业漫剧剧本工作台**：基于上下文打包（Context Builder）与知情范围防剧透控制生成 60～180 秒分集剧本，支持多版本对比、时长精细估算、质量审核与 TXT / Markdown / DOCX / JSON 导出。

---

## 技术栈

| 层级 | 技术选型 |
|---|---|
| 桌面壳 | Tauri 2 + Microsoft Edge WebView2 (Windows x64) |
| 前端 | React + Vite + TypeScript + Tailwind CSS + shadcn/ui + Zustand |
| 后端 | Rust stable (MSVC) + Tokio + tokio-util |
| 数据库 | SQLite + SQLx（WAL、外键、FTS5 trigram + LIKE 回退） |
| 文档解析与导出 | `encoding_rs`、`chardetng`、`zip`、`quick-xml`、`docx-rs` |
| AI 与安全 | `reqwest` (rustls)、`jsonschema`、Windows DPAPI、`tracing` |
| 测试与打包 | `cargo test`、`clippy`、Vitest、Playwright、Tauri CLI + NSIS |

---

## 文档导航

- [AGENTS.md](./AGENTS.md) — 仓库架构红线、编码与错误处理规范、质量门槛
- [docs/PRD.md](./docs/PRD.md) — 产品需求文档（功能模块、界面清单与验收标准）
- [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) — 总体技术架构、目录结构、IPC 契约与安全设计
- [docs/DATABASE.md](./docs/DATABASE.md) — 双库设计（`app.db` + `project.db`）、核心表结构、索引与迁移规范
- [docs/AI_PIPELINE.md](./docs/AI_PIPELINE.md) — AI Provider 接口、模型路由、四层分析、RAG Context Builder 与持久化调度
- [docs/DEVELOPMENT_PLAN.md](./docs/DEVELOPMENT_PLAN.md) — V0.1～V1.0 分阶段开发任务书与进度追踪
- [docs/TEST_PLAN.md](./docs/TEST_PLAN.md) — 单元测试、集成测试、契约测试、性能基准与 Windows 实机验收计划
- [docs/USER_MANUAL.md](./docs/USER_MANUAL.md) — V1.0 用户使用手册
- [CHANGELOG.md](./CHANGELOG.md) — V0.1～V1.0 更新日志
- [docs/KNOWN_ISSUES.md](./docs/KNOWN_ISSUES.md) — 已知问题与 V1.0 范围说明

---

## 开发环境要求（Windows 10/11 x64）

- **Rustup + Rust stable**（`x86_64-pc-windows-msvc` 工具链）
- **Visual Studio Build Tools**（包含“使用 C++ 的桌面开发”工作负载与 Windows SDK）
- **Node.js LTS**（仅用于前端构建、Vitest 与 Playwright，不随应用发布）
- **Microsoft Edge WebView2 Runtime**（Windows 11 默认内置）
- **Git**

---

## 开发与验证命令

```powershell
# 构建 Windows x64 NSIS 安装包
npm run tauri build

# 启动 Tauri 2 Windows 开发模式
npm run tauri dev

# Rust 质量检查与测试
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 前端类型检查、单元测试与构建
npm run typecheck
npm run test
npm run build
```

---

## 当前开发状态

1.0.2 审查修订完善了备份恢复、逐章分析的发送确认与暂停续跑、导入版本隔离，以及剧本定稿和质量审核。备份默认保存在数据根目录的 `Backups/<项目 ID>/`，删除项目时会先迁出旧版项目内的备份。质量审核与导出均优先选用已批准版本。 发布构建已通过原生 WebView2 的备份恢复、暂停续跑和保存并批准验收，并生成 Windows x64 NSIS 安装包。

- [x] **Stage 0（Prompt 0）**：项目规范、总体技术架构、数据库设计、AI 管道、开发计划与测试计划文档已完成。
- [x] **Stage 1（V0.1）**：Tauri 2 + React 基础框架、双 SQLite 库（`app.db` + 独立 `project.db`）与 SQLx 迁移、项目管理（创建/读取/修改/自动保存/归档/复制/二次确认删除）、项目 8 子目录自动创建、滚动日志与 5 个工作台页面已完成并通过 Windows 实机启动验证。
- [x] **Stage 2（V0.2）**：TXT（`encoding_rs` + `chardetng` + 手动覆盖）、DOCX（OOXML）、EPUB（Spine/TOC/DRM 拒绝/ZIP 安全上限）解析、带置信度的章节与卷名识别、两阶段预览确认与可取消后台入库、章节新建/重命名/忽略/拆分/合并/重排、分页阅读器及 FTS5 `trigram` + 短词 `LIKE` 全文检索已完成，并通过 10 万字 TXT / 30 万字 DOCX / 50 万字 EPUB 自动化压测。
- [x] **Stage 3（V0.3）**：AI Provider 体系（`AiProvider` trait、Ollama 原生 NDJSON 流式、LM Studio / OpenAI Compatible SSE 流式）、Windows DPAPI 密钥加密存储、URL/重定向隐私隔离守卫、JSON Schema 校验、10 类任务路由与完整模型管理页面已完成并通过测试。
- [x] **Stage 4（V0.4）**：四层分层小说分析引擎（逐章切块摘要/实体提取 → 原文证据逐字核验 → 跨章节人物消歧合并 → 全书综合分析）、Tokio + SQLx 持久化任务调度器（幂等键、租约心跳、暂停/继续/取消/失败步重试、崩毁恢复）、小说圣经 5 大工作区（人物、SVG 关系图、世界观/势力、时间线、伏笔、人工审核防覆盖与原著段落一键跳转）及任务中心已完成并通过 30 万字全流程集成测试。
- [x] **Stage 5（V0.5）**：影视化改编规划引擎（基于已确认小说圣经生成改编总纲与原著保留/调整/删并依据 `adaptation_changes`、多版本修订对比防覆盖、单/多季规划 `seasons`、分集大纲与剧情节点 `episodes`/`episode_beats`、人工编辑/调序/确认页面）已完成并通过测试。
- [x] **Stage 6（V0.6）**：防剧透 Context Builder、精细时长估算器（对白/旁白/动作/转场/停顿，60～180s 告警与拆集建议）、全集/单场景重生成多版本保护（绝不覆盖旧版）、已批准版本连续性快照、前集修改联动后续集 `needs_revalidation` 标记及多版本剧本编辑器（撤销/恢复/对比）已完成，并通过连续 5 集剧本衔接测试。
- [x] **Stage 7（V0.7）**：12 维 AI 质量审核引擎（确定性时长检查 + AI 深度一致性审核、4 级严重度、严禁自动改已确认剧本）、多格式导出（TXT / Markdown / `docx-rs` 中文排版 DOCX / JSON，支持单集/多集/全季/小说圣经）与基于 SQLite `VACUUM INTO` 的无密钥 WAL 一致性备份恢复已完成并通过全量测试。
- [x] **Stage 8（V1.0）**：版本号升级至 `1.0.0`、首次启动向导与软件设置诊断页、离线无模型与 Ollama 断连容错稳定性测试、用户使用手册/更新日志/已知问题文档及 Windows x64 NSIS 安装包构建全部完成。
