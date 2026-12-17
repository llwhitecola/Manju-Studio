# Manju Studio — 分阶段开发任务书（DEVELOPMENT_PLAN）

本项目严格采用**十阶段递增交付**（Stage 0 ～ Stage 9），每个阶段必须完成真实业务代码、自动化测试、质量门槛检查与独立 Git Commit 后，方可进入下一阶段。

---

## 阶段总览与里程碑

| 阶段 | 版本 | 核心目标 | 交付物与关键验收 | 状态 |
|---|---|---|---|---|
| **Stage 0** | Spec | 架构与工程规范 | `AGENTS.md`、`README.md`、`docs/` 6 份核心规格文档 | ✅ 已完成 |
| **Stage 1** | V0.1 | 基础框架与桌面壳 | Tauri 2 + React + Tailwind + shadcn/ui + Zustand、双 SQLite 库与迁移、项目管理、目录初始化、自动保存基础、脱敏日志、5 个基础页面 | ✅ 已完成 |
| **Stage 2** | V0.2 | 小说导入与章节解析 | TXT（encoding_rs/chardetng）、EPUB、DOCX 安全解析；章节识别与置信度；手动拆合改序；FTS5 trigram + LIKE 检索；后台取消导入 | ✅ 已完成 |
| **Stage 3** | V0.3 | AI Provider 与模型管理 | `AiProvider` trait、Ollama / LM Studio / OpenAI Compatible、Windows DPAPI 密钥存储、任务路由、纯本地/混合/云优先隐私控制 | ✅ 已完成 |
| **Stage 4** | V0.4 | 小说分析与小说圣经 | 四层分层分析、Tokio+SQLx 持久化调度（断点续跑/暂停/取消/重试）、证据核验、小说圣经工作区（人物/关系图/世界观/势力/时间线/伏笔） | ✅ 已完成 |
| **Stage 5** | V0.5 | 影视化改编与分集大纲 | 改编总纲、保留/删改依据追溯、季度规划、分集大纲、改编模式配置、版本对比与人工审核确认 | ✅ 已完成 |
| **Stage 6** | V0.6 | 分集剧本生成与编辑器 | Context Builder（防剧透）、60～180s 漫剧剧本生成、精细时长估算、拖拽排序/局部重生成/版本对比/撤销恢复、前集修改联动待校验 | ✅ 已完成 |
| **Stage 7** | V0.7 | 质量审核与导出备份 | 12 维 AI 质量审核（Critical/High/Medium/Low）、TXT / Markdown / DOCX / JSON 导出、WAL 一致性备份与恢复 | ✅ 已完成 |
| **Stage 8** | V1.0 | Windows 发布与稳定性 | NSIS 安装包（WebView2 离线/在线策略）、软件图标、首次启动与模型向导、升级迁移、本地隔离与 50 万字压力验收 | ✅ 已完成 |
| **Stage 9** | V1.1 | 人物视觉设定库（Character Visual Bible） | 数据库迁移 `0007_character_visual_bible.sql`、视觉档案/多造型/本地参考图库/修订历史、纯文本 AI 视觉提取与锁定防覆盖、剧本 `characterRefs` 造型绑定与视觉一致性审核、标准 ZIP/JSON/MD/TXT 视觉包导出与项目备份恢复联动 | ✅ 已完成 |

---

## 优先级分级（V1.0）

- **P0（必须完整交付）**：项目管理、TXT/EPUB/DOCX 导入与章节解析、双 SQLite 与迁移、AI Provider 与 DPAPI、持久化任务系统、分层小说分析、小说圣经、改编规划与分集大纲、分集剧本与编辑器。
- **P1（V1 必含增强）**：AI 质量审核、专业中文 DOCX 导出、一致性自动备份与恢复。
- **P2（架构预留、按需扩展）**：本地/云端向量语义检索、高级力导向人物关系图增强、多模型交叉评审。

---

## 下一阶段（Stage 1 / V0.1）启动前准备清单

进入 Stage 1 编码前，需在当前 Windows 开发机确认以下环境就绪：
1. 安装 **Visual Studio Build Tools 2022**（勾选“使用 C++ 的桌面开发”与 Windows 10/11 SDK）。
2. 安装 **Rustup + Rust stable**（默认 `x86_64-pc-windows-msvc` 目标）并确认 `cargo` / `rustc` / `clippy` / `rustfmt` 可用。
3. 安装 **Node.js LTS**（v20 或 v22）及 `npm`。
4. 确认 **Microsoft Edge WebView2 Runtime** 已安装。
5. （可选）本地安装 **Ollama** 或 **LM Studio**，便于 Stage 3 起的真机本地模型联调。

---

## 阶段变更日志

- **2026-12-17（Stage 9 / 人物视觉设定库）**：分 5 个子阶段（Stage 9.1～9.5）完成人物视觉设定模块（Character Visual Bible）：新增项目库迁移 `0007_character_visual_bible.sql`（视觉档案/多造型/本地参考图资产/修订历史四张表）、Rust Core `visual_bible` 子模块（含 PNG/JPG/WEBP/BMP 本地导入与魔数/尺寸/SHA-256 校验、修订快照与回滚、纯文本 AI 提取与锁定防覆盖、JSON/Markdown/TXT/ZIP 视觉包导出及项目备份恢复联动）、21 个类型化 Tauri IPC 命令、独立侧边栏工作区「人物视觉设定」、剧本编辑器场景 `characterRefs` 人物与造型绑定、防剧透 Context Builder 视觉锚点注入与质量审核视觉一致性校验；严格保持零 AI 绘图边界，并全部通过 Rust/前端/E2E 验收门槛。
- **2026-12-17（V1.0.3）** 发布备份恢复、逐章分析和剧本审核修复。Windows x64 本地通过 Rust 格式检查、Clippy、39 项 Rust 测试、TypeScript 类型检查、5 项 Vitest 测试及生产构建。Playwright 首次访问开发服务器超时，将本地单项超时上限调至 70 秒后，10 项 Chromium 模拟 IPC 测试全部通过。NSIS 安装包通过完整性检查，包内程序版本为 1.0.3，与本地发布构建逐字节比对，仅 Tauri 写入的 NSIS 包类型标记不同。
- **2026-12-16（1.0.2 审查修订）** 备份移至独立目录，创建和恢复使用同一组解压上限。跨章归并保留已确认关系和原著证据。逐章分析在章节结束后释放执行权，远程发送前确认模型与章节范围。总览和改编引用当前原著版本，导入提交会核对归档文件与预览的哈希。剧本保存后按返回版本定稿，完整质量审核按实际版本更新待校验状态。Windows 上通过 Rust 格式检查、Clippy 与 39 项 Rust 测试、TypeScript 类型检查、5 项 Vitest 测试和生产构建。10 项 Playwright 模拟 IPC 用例在本机 Chrome 通过。原生 WebView2 159.0.4402.55 使用隔离数据验证了删除临时项目后恢复约 33.4 MiB 的数据库、暂停期间拒绝提前续跑且每章仅发送一次，以及从已定稿 v1 保存并批准 v2。Windows x64 NSIS 安装包通过归档完整性检查，包内程序的 SHA-256 与验收程序一致。
- **2026-12-16（Stage 8 / V1.0 正式发布）**：升级版本至 `1.0.0`；新增首次启动向导（`FirstRunWizardModal`）与软件设置诊断页（`SettingsPage`）；完成离线无模型全链路与 Ollama 断连容错稳定性测试；编写 `docs/USER_MANUAL.md`、`CHANGELOG.md`、`docs/KNOWN_ISSUES.md`；在 Windows x64 环境构建并验证 NSIS 安装程序（`Manju Studio_1.0.0_x64-setup.exe`），全部 17 项 Rust 集成测试与前端质量门槛检查均通过。
- **2026-12-16（Stage 7 / V0.7）**：完成 12 维 AI 质量审核引擎（`crates/manju-core/src/review/`）、多格式导出（TXT/Markdown/中文 `Microsoft YaHei` 排版 DOCX/JSON）与基于 SQLite `VACUUM INTO` 的 WAL 一致性项目备份包（严格不含密钥/app.db）及 SHA-256 校验恢复；新增质量审核页与导出备份中心页；通过全部 16 项 Rust 集成测试与前端质量门槛检查。
- **2026-12-16（Stage 6 / V0.6）**：完成 `crates/manju-core/src/script/`（防剧透 Context Builder、精细时长估算、全集与单场景重生成多版本控制、连续性快照生成与前集修改触发后续集 `needs_revalidation`）及多版本分集剧本编辑器（撤销/恢复、版本对比、场景编辑与重排）；通过连续 5 集剧本衔接、防剧透与版本防覆盖自动化测试及全量质量门槛检查。
- **2026-12-16（Stage 5 / V0.5）**：完成影视化改编引擎（`crates/manju-core/src/adaptation/`），支持基于已确认小说圣经生成多版本改编总纲、原著保留/删并依据章节关联、单/多季规划与分集大纲/剧情节点；新增改编规划三标签页工作区（总纲版本切换与审核、季度管理、分集大纲调序与确认）；全部 Rust 与前端质量门槛检查通过。
- **2026-12-16（Stage 4 / V0.4）**：新增项目库迁移 `0002_book_analysis.sql`；完成持久化任务调度器（`jobs`/`job_steps`、幂等键、并发信号量、暂停/继续/取消/失败重跑与过期租约恢复）、四层分层小说分析（含超长章自然段切块、JSON Schema 失败修复重试、`evidence_links` 原文逐字核验与已确认圣经防覆盖）、小说圣经工作区（人物、SVG 人物关系图、世界观/势力、时间线、伏笔与原著段落一键跳转）及任务中心；通过 30 万字全流程集成测试与全量质量门槛检查。
- **2026-12-15（Stage 3 / V0.3）**：完成 `AiProvider` 统一接口、Ollama（NDJSON 流式）与 LM Studio / OpenAI Compatible（SSE 流式）适配器、Windows DPAPI 密钥加密存储（严禁明文落盘与前端读取）、纯本地 loopback 与禁用 3xx 重定向隔离守卫、JSON Schema 输出校验、10 类任务模型路由及模型管理页面；全量 Rust（含 Windows DPAPI 实机加密测试与本地 Mock Server 流式测试）与前端质量检查全部通过。
- **2026-12-15（Stage 2 / V0.2）**：完成纯 Rust TXT/DOCX/EPUB 文档安全解析、ZIP 路径穿越与 DRM 拦截、多信号章节与卷名置信度检测、可取消两阶段后台导入、章节手动编辑（新建/改名/忽略/拆分/合并/重排）、分页阅读器与 FTS5 `trigram` + 短词 `LIKE` 检索；通过 10 万字 TXT / 30 万字 DOCX / 50 万字 EPUB 自动化测试与全量 Rust/前端质量门槛检查。
- **2026-12-15（Stage 1 / V0.1）**：安装 Windows 本地工具链（`D:\DevTools\` 下 Rust 1.100.1 MSVC、Node.js v22.24.0 LTS、VS Build Tools + Windows SDK 10.0.26100.0）；完成 `crates/manju-core`（双 SQLite WAL/外键/FTS5 trigram 自检与全套 SQLx 迁移、项目管理与 8 子目录自动初始化）、`src-tauri`（Tauri 2 最小权限 capabilities、CSP、类型化 commands、滚动日志）与 React/Tailwind/shadcn/ui/Zustand 5 页面深色工作台；全部 Rust 测试、Clippy、前端类型检查/Vitest/构建与 `npm run tauri dev` Windows 实机启动验收均通过。
- **2026-12-15（Stage 0）**：初始化 `D:\Antigravity\Workspace\manju-studio` Git 仓库，完成 `AGENTS.md`、`README.md` 与 `docs/` 全套 6 份架构与规范文档，并检查确认本机尚需安装 Rust / Node.js / MSVC Build Tools。
