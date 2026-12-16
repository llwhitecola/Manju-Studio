# 更新日志（CHANGELOG）

## V1.0.0（2026-12-16）— 正式发布版
- **Stage 8（Windows 发布与稳定性）**：
  - 升级版本号至 `1.0.0`，配置 Windows x64 NSIS 安装程序（简体中文向导、`currentUser` 安装模式、WebView2 Runtime 策略）。
  - 发布安装包：`ManjuStudio-1.0.0-x64-setup.exe`（SHA-256: `5a43bdb45861baa4c438a3ab1c3399ae476905bb179819aa9fab5be21da87b57`）。
  - 新增 **首次启动向导**（数据目录展示、隐私模式选择、模型配置引导）与 **软件设置与运行诊断页**。
  - 新增离线无模型全链路与 Ollama 断连容错自动化稳定性测试。
  - 完成用户使用手册（`docs/USER_MANUAL.md`）、更新日志（`CHANGELOG.md`）与已知问题列表（`docs/KNOWN_ISSUES.md`）。

## V0.7（Stage 7）— 质量审核与导出备份
- 实现 12 维 AI 质量审核引擎（确定性时长检查 + AI 深度一致性审核、`Critical`/`High`/`Medium`/`Low` 分级、人工状态流转、严禁自动改动已确认剧本）。
- 实现 TXT / Markdown / `docx-rs` 中文排版 DOCX / JSON 多格式导出（单集、多集、全季、小说圣经）。
- 实现基于 SQLite `VACUUM INTO` 的无密钥 WAL 一致性项目备份与 SHA-256 校验迁机恢复。

## V0.6（Stage 6）— 分集剧本生成器与专业编辑器
- 实现防剧透 Context Builder（按当前分集原著进度截断章节、关系区间、伏笔与前序集连续性快照）。
- 实现精细时长估算器（对白/旁白/独白/动作/转场/停顿，默认 240 字/分，60～180 秒区间告警与候选精简提示）。
- 实现全集生成、单场景重写、多版本防覆盖、版本差异对比、撤销/恢复、批准定稿生成连续性快照与前集修改联动后续集待校验标记。

## V0.5（Stage 5）— 影视化改编规划与分集大纲
- 实现基于已确认小说圣经的改编总纲（含保留/调整/合并/删减原著章节依据）、多版本修订保护、单/多季规划与分集大纲/剧情节点管理。

## V0.4（Stage 4）— 四层小说分析引擎与小说圣经
- 实现 Tokio + SQLx 持久化任务调度器（幂等键、并发信号量、租约心跳、崩溃恢复、暂停/继续/取消/失败子步重试）。
- 实现四层小说分析（超长章自然段切块、JSON Schema 修复重试、`evidence_links` 原文逐字核验、已确认圣经防覆盖、跨章节人物消歧、全书综合分析）。
- 完成小说圣经 5 大工作区（人物、SVG 人物关系图、世界观与势力、时间线、伏笔）及证据一键跳转原著高亮段落。

## V0.3（Stage 3）— AI Provider 与模型管理
- 实现 `AiProvider` Trait、Ollama（NDJSON 流式）与 LM Studio / OpenAI 兼容（SSE 流式）适配器、`jsonschema` 校验与 10 类任务路由。
- 实现 Windows DPAPI 当前用户作用域密钥加密存储，禁用 3xx 重定向并强制纯本地 loopback 隔离。

## V0.2（Stage 2）— 小说导入、章节解析与全文检索
- 实现纯 Rust TXT（`encoding_rs` + `chardetng` + 手动覆盖）、DOCX（OOXML）、EPUB（Spine/TOC/DRM 拒绝）安全解析与 ZIP 防护。
- 实现多信号章节与卷名置信度检测、可取消两阶段后台导入、章节手动编辑及 FTS5 `trigram` + 短词 `LIKE` 全文检索。

## V0.1（Stage 1）— Tauri 2 基础框架与项目管理
- 搭建 Tauri 2 + Rust Core (`manju-core`) + React/Vite/Tailwind/shadcn/ui/Zustand 架构、双 SQLite（`app.db` + 独立 `project.db`）WAL/外键/FTS5 迁移、项目管理与 8 子目录自动创建、滚动日志与最小权限安全策略。
