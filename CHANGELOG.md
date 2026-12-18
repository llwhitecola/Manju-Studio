# 更新日志（CHANGELOG）

## V1.1.0（2026-12-18）— 人物视觉设定库（Character Visual Bible）、改编规划升级与长输出截断自动扩容

- **全新模块：人物视觉设定库（Stage 9）**：
  - 新增项目库迁移 `0007_character_visual_bible.sql`（视觉档案、多造型、本地参考图资产、修订历史四张表），直接通过 `character_id` 关联既有小说圣经人物，不另建身份体系。
  - **结构化视觉档案**：支持外貌年龄、体型比例、气质轮廓、五官/发色/瞳色、HEX 配色校验、固定视觉锚点（`fixed_traits`）、整份或分区锁定、纯文本正向/负向提示词自动拼接与修订历史一键回滚。
  - **多造型管理与本地参考图资产库**：支持默认/日常/战斗/受伤/不同年龄段造型与章节/集数生效区间重叠告警；支持本地导入 PNG/JPG/WEBP/BMP 参考图（魔数与分辨率解析、SHA-256 去重、`bible/visual/characters/<id>/` 安全归档、灯箱预览与主图设置），严格零 AI 绘图、不向云端上传图片。
  - **纯文本 AI 视觉提取与锁定防覆盖**：复用既有 `AiProvider`、隐私模式与模型路由，仅发送文本提取原著描写（`novel_explicit`）与 AI 合理补全（`ai_inferred`）；已锁定/已确认/已人工修改的档案绝不被覆盖，冲突时仅写入 `conflict` 修订记录。
  - **剧本联动、视觉一致性审核与标准化导出/备份**：分集剧本场景新增 `characterRefs` 人物与造型绑定；防剧透 Context Pack 自动注入已确认视觉锚点与当集适用造型；质量审核新增人物视觉一致性检查；支持导出 JSON / Markdown / TXT / 标准 ZIP 视觉设定包，并完整纳入项目一致性备份与 SHA-256 恢复校验。
- **影视化改编规划与分集大纲全面升级**：
  - **大集数自动分批生成分集大纲**：单次超过 8 集自动按每批 8 集连续调用并逐批事务落盘，自动承接上一批结尾悬念与下集影响，避免长输出截断。
  - **三标签页交互升级**：顶部新增总纲版本/规划体量/已确认集数概览栏；总纲补齐全部 10 项字段（含核心主题、主角目标、主要反派、支线规划、终极高潮与关键转折点）及中文删改依据筛选；季度规划与分集大纲全面支持手动新增、编辑、筛选、批量确认与一键跳转剧本编辑器；修复切换总纲历史版本未联动刷新季度列表的问题。
- **结构化 JSON 截断防护与自动扩容重试**：
  - OpenAI 兼容 Provider 捕获 `finish_reason=length` 截断状态并给出明确扩容建议；改编规划与分集剧本生成在检测到 `EOF while parsing` 截断时，重试自动将 `max_output_tokens` 翻倍扩容（最高 8192）并启用精简闭合指令。

## V1.0.8（2026-12-17）— 任务冲突精准定位、一键解除阻塞、历史清理与非商用声明

- **任务冲突精准定位与一键解除阻塞**：
  - 逐章分析检测到章节冲突时，报错信息精确展示具体阻塞的 `#任务ID` 与章节名（如 `第 X 章《xxx》（结果未知）`），不再模糊提示。
  - 新增 `job_resolve_all_unknown_steps` 与 `job_delete_finished` 后端命令：支持一键跳过全部历史 `unknown_outcome` 未知步骤以立即解除阻塞，以及单条/一键清理已结束的历史任务（`completed` / `failed` / `cancelled`），运行中与待确认任务受保护不可误删。
  - AI 任务中心顶部新增「阻塞任务提醒横幅」（支持「定位阻塞步骤」自动展开并只看异常步 + 「一键跳过全部未知步骤」）及右上角「清理已结束任务」按钮；小说分析仪表盘冲突报错条附带「一键跳过历史未知步骤」快捷按钮。
- **许可与文档更新**：
  - 新增仓库根 [LICENSE](./LICENSE)（中英双语不可商用许可协议），并在 `README.md` 与软件内「设置与诊断」页添加非商用声明。
  - 补充 `README.md` 界面实拍截图与最新 V1.0.8 下载指引。

## V1.0.7（2026-12-17）— 云端模型 Schema 适配、一键默认模型与任务即时取消修复

- **云端模型结构化输出 Schema 适配**：
  - 在逐章分析与全书总览系统提示词中明确给出完整 JSON 嵌套字段结构模板（`relationships.source/target/relationship_type`、`events/world_rules/foreshadowing.title/description` 等），修复 DeepSeek 等 OpenAI 兼容云端模型仅在 `json_object` 模式下猜错嵌套字段名导致 Schema 校验失败的问题，同时大幅降低本地小模型校验重试率。
  - 在 `invoke_with_json_repair` 修复重试提示中附带完整 JSON Schema 定义，提升一次重试修正成功率。
- **逐章分析立即取消与强制暂停**：
  - `JobControlRegistry` 为每个活跃任务注册实时 `CancellationToken` 并接入在途 HTTP/流式 AI 请求；点击「取消」立即中止慢请求或卡死请求（本地步骤回退 `pending`，远程在途步骤标记 `unknown_outcome` 防重复计费）。
  - 暂停操作支持二次点击「立即强制暂停」中止卡住的在途请求，并支持直接结束无活跃 worker 的僵死 `running` 任务（不再等待 10 分钟租约过期）。
- **模型管理与云端默认模型体验**：
  - 模型卡片新增一键 **「设为默认」** 按钮；弹窗保存报错直接展示在弹窗内部（不再被遮罩遮挡）；勾选默认自动联动启用状态；10 类任务路由表直接显示当前默认模型名称；云端默认模型在「仅本地」隐私模式下显示一键切换混合模式提醒。

## V1.0.6（2026-12-17）— AI 任务中心与小说分析处理逻辑优化

- **后端调度与分析引擎**：
  - 新增 `execute_analysis_job_with_progress`，在章节认领、长章分块推进（如 `第 X 章（第 2/4 块）`）、单章完成、失败与收尾时实时推送 `job:status_changed` 事件，消除任务执行期进度卡滞。
  - 长章多 chunk 分析支持在分块间隙即时响应暂停/取消请求，安全将步骤回退为 `pending` 供断点续跑，同时保持在途请求防重复计费（`unknown_outcome`）语义；长章跨 chunk 地点、势力、道具自动按名去重。
  - 章节执行中同步写入 `analysis_status = 'running'`，异常重启恢复（`recover_stale_jobs`）时自动归位滞留状态。
- **AI 任务中心升级**：
  - 全中文化任务类型与状态徽章，新增任务卡片可视化进度条、状态筛选（全部/进行中/异常与待处理/已完成）与展开步骤「仅看异常步」筛选。
  - 解析 `target_ref` 为可读的 `第 N 章《标题》`（不再暴露 UUID），统一 `unknown_outcome` 确认重跑/跳过按钮的防连点锁与错误提示。
- **小说分析仪表盘升级**：
  - 新增「仅分析未完成」「一键重跑失败章节」「指定章节区间试跑（如第 1～5 章）」及章节列表搜索与状态筛选。
  - 章节分析详情面板补全展示核心事件、出场人物（含身份与状态）、伏笔线索、场景地点、关键道具与世界观规则；任务卡支持 `unknown_outcome` 一键跳转任务中心。

## V1.0.5（2026-12-17）— 首次升级并发数据库迁移竞态修复

- **数据库并发迁移加固**：
  - 修复升级后首次打开项目时，前端多条并发 IPC 请求同时触发 `open_and_migrate_project_db` 导致 `while executing migration 4: duplicate column name: document_id` 或 `database is locked` 竞态失败的问题。
  - 在 `ProjectService::get_or_open_project_pool` 中引入写锁双重检查，确保同一项目冷启动仅打开并迁移一次，同时避免泄露重复 `SqlitePool`。
  - 在 `open_and_migrate_app_db` / `open_and_migrate_project_db` 中新增进程级按数据库路径分组的异步互斥锁，串行化 WAL 初始化、行尾校验自愈与 SQLx 迁移执行，并补齐 16 路并发冷启动迁移回归测试。

## V1.0.4（2026-12-17）— 数据库迁移换行符校验兼容热修复

- **数据库迁移兼容性修复**：
  - 修复从旧版本升级到 V1.0.3 打开已有项目或恢复旧备份时，因 `0003_job_unknown_outcome.sql` 跨环境 CRLF/LF 换行符差异触发 `[DB_MIGRATION_ERROR] 数据库迁移失败：migration 3 was previously applied but has been modified` 的问题。
  - 新增 `.gitattributes` 统一锁定 `crates/manju-core/migrations/**/*.sql` 为 LF 换行符，并将 `0003_job_unknown_outcome.sql` 规范化为 LF。
  - 在 `open_and_migrate_app_db` / `open_and_migrate_project_db` 中新增行尾校验自愈逻辑：仅当 `_sqlx_migrations` 已记录的校验和与当前嵌入迁移 SQL 的 LF/CRLF 等价 SHA-384 一致时自动同步，对真实篡改或损坏仍保持严格拦截。

## V1.0.3（2026-12-17）— 备份恢复、逐章分析与剧本定稿修复

- **项目备份**：默认保存到数据根目录的 `Backups/<项目 ID>/`，删除项目时先迁出旧版项目内的备份。创建和恢复采用相同的大小限制，数据库和原著单文件上限为 256 MiB，解压后总量上限为 1 GiB。
- **原著与小说圣经**：导入时核对归档文件和预览的哈希。全书总览和改编使用当前原著版本，跨章节合并保留已确认关系和证据。
- **逐章分析**：向远程模型发送前确认模型与章节范围。暂停后等待当前章节结束再允许继续，避免重复请求。取消后可重新开始分析。
- **剧本与审核**：定稿时先保存未提交的编辑，再批准保存返回的版本。质量审核和导出优先使用已批准版本，仅检查时长时保留待校验状态。

## V1.0.2（2026-12-16）— 全栈代码审查缺陷清零与性能优化版
- **AI 管道与本地模型修复（P0）**：
  - 修复 Ollama 请求未透传 `num_ctx` 导致长章节提示词被默认 4096 窗口静默截断的问题。
  - 适配思考/推理模型（Qwen3 / DeepSeek-R1 等）：自动剥离 `<think>...</think>` 思考块并支持任意位置代码围栏与括号平衡 JSON 提取；修复重试改为 `assistant` → `user` 交替轮次。
  - 修复流式输出按原始 TCP 块直接 UTF-8 解码导致中文多字节字符被截断为 `\u{FFFD}` 以及尾部无换行数据丢失的问题。
  - HTTP 客户端改用 `.read_timeout()` 避免误杀慢速本地流式生成，回环地址自动启用 `.no_proxy()` 防止 Windows 系统代理劫持 `127.0.0.1`。
- **安全边界、数据库与任务调度加固（P0/P1/P2）**：
  - 新增 `path_guard.rs` 路径守卫，拦截 UNC/设备路径、符号链接 / NTFS 重解析点（`FILE_ATTRIBUTE_REPARSE_POINT`）及向 `data_root` 内部目录覆写。
  - 备份恢复改用 `zip_guard::read_zip_entry_bytes` 有界解压、强制校验 `project.db` 与 `PRAGMA integrity_check`、RAII 清理失败残留并自动执行 `recover_stale_jobs`；`ai_runs.raw_output_path` 改为相对路径并做目录白名单校验。
  - 任务调度增加原子 CAS 抢占锁防重复启动计费、长章节逐块刷新租约心跳、动态刷新模型并发信号量，以及 `RunEvent::Exit` 优雅关闭 SQLite 连接池。
  - 修复已分析章节拆分/合并外键冲突、跨章节人物消歧循环合并、重导新版小说污染检索/上下文、SQLite 含 `#`/`%` 路径打开、EPUB 百分号中文文件名解码、DPAPI 密钥替换事务原子性、`ContextBuilder` 过滤 `rejected` 实体及剧本全量对比。
- **前端性能与交互修复（P0/P1）**：
  - Vite 引入路由 `React.lazy` 懒加载与 Vendor 拆包，主入口 JS 从 `507 kB` 降至 `90.67 kB`（零大包警告）。
  - 修复小说圣经「跳转原著段落」被异步加载覆盖、React 19 StrictMode `listen()` 卸载泄漏、切项目状态残留、剧本输入高频触发时长估算及多处按钮缺少 `try/catch` 错误提示的问题。

## V1.0.1（2026-12-16）— 稳定性加固与自动化交付版
- **CI 与测试基建（P0）**：
  - 新增 Windows Server x64 GitHub Actions 自动化 CI（`.github/workflows/ci.yml`），覆盖 Rust `fmt`/`check`/`clippy`/`test`、前端 `typecheck`/`vitest`/`playwright` 及独立 NSIS 安装包构建任务。
  - 修复 V1.0.0 GitHub Release 发布说明中的 SHA-256 占位符与字符转义问题，新增跨 `Cargo.toml`/`package.json`/`tauri.conf.json` 版本一致性自动化校验测试。
  - 补齐 Playwright 浏览器端到端测试套件（Mock IPC，覆盖首次启动向导、项目创建切换、导入预览、阅读检索、模型管理、圣经审核跳转、剧本编辑与多版本对比、质量审核、导出与备份恢复 10 大流程）。
- **核心业务与数据可靠性（P1）**：
  - 新增 L1（1 万字）～L4（50 万字）长篇小说导入与 FTS5/LIKE 检索压力测试与性能基准记录（`docs/BENCHMARKS.md`），覆盖 UTF-8 BOM、GBK/GB18030、特殊/重复章节名、无标题连续文本及损坏文件零残留验证。
  - 加固 AI 分析人物消歧（防止同名不同身份误合并）、身份/状态演进快照记录与 `evidence_links` 去重核验。
  - 全面保护小说圣经 6 大实体（人物、关系、势力、世界观、时间线、伏笔）的已确认（`approved`/`modified`）记录，重跑冲突仅写入 `entity_revisions` 建议而不静默覆盖，并验证 `ON DELETE RESTRICT` 原文段落保护。
  - 修复 `ContextBuilder` 前集连续性快照未注入 `open_threads_json` 且未精确绑定 `approved_script_version_id` 的缺陷，并通过连续 10 集防剧透与衔接回归测试。
  - 新增数据库前向迁移 `0003_job_unknown_outcome.sql`，异常退出导致在途 AI 请求结果未知时标记为 `unknown_outcome`，阻止静默重发造成重复计费，并在任务中心支持人工确认重跑或跳过。
  - 加固 Provider URL 守卫（IPv4/IPv6/localhost/非法协议/307 重定向）与备份恢复 SHA-256 篡改拦截、Windows 数据目录可写性校验与 V1.0.0→V1.0.1 升级兼容测试。
- **体验与运行诊断（P2）**：
  - 任务中心新增总步骤/成功/失败/结果未知/剩余计数展示与 `unknown_outcome` 交互按钮；软件设置页新增一键导出脱敏运行诊断报告（`.json`）。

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
