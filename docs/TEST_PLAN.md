# Manju Studio — 测试与验收计划（TEST_PLAN）

## 1. 测试分层策略

| 层级 | 工具 | 覆盖范围 | 执行频率 |
|---|---|---|---|
| **Rust 单元与领域测试** | `cargo test -p manju-core` | 领域状态机、时长计算、章节识别算法、编码检测、ZIP 安全限制、证据核验、JSON Schema 校验、Context Builder 裁剪 | 每次修改 |
| **Rust 数据库与调度集成测试** | `cargo test --workspace`（临时目录 SQLite） | `app.db` / `project.db` 迁移、外键 RESTRICT 保护、FTS5 trigram + 短词 LIKE、WAL 一致性备份恢复、任务断点续跑/取消/租约回收 | 每阶段必跑 |
| **Provider 与协议测试** | `cargo test` + 本地 Mock HTTP Server (`wiremock` / `axum`) | Ollama NDJSON 流式、OpenAI SSE 流式、429 `Retry-After` 退避、超时、取消中止、纯本地 loopback 策略拦截、跨主机重定向拒绝 | Stage 3 起必跑 |
| **IPC 契约与前端单元测试** | `npm run typecheck` + `Vitest` | Rust DTO 与 TypeScript/Zod Schema 一致性、Zustand Store、时长估算展示、剧本编辑器交互逻辑 | 每阶段必跑 |
| **浏览器 UI 端到端测试** | `Playwright` | 20 个页面的加载/空态/错误/成功态、目录编辑器、圣经审核、剧本版本对比 | Stage 1 起关键路径 |
| **Windows 实机验收** | 真实 Windows 10/11 x64 + Tauri 2 + WebView2 | Windows DPAPI 加解密、系统文件对话框、Reparse Point 路径安全、NSIS 安装/卸载/升级、离线启动、Ollama 断开容错 | Stage 1 / Stage 3 / Stage 8 必测 |

> **说明**：Playwright 运行在普通浏览器中，**不能替代** WebView2、系统对话框、Windows DPAPI 与 NSIS 安装包的 Windows 实机验证。任何未在实机执行的验收项必须在交付报告中明确列为待办。

---

## 2. 分级小说测试基准

按照文档建议分三级梯度验证，避免一开始直接压测 50 万字掩盖基础逻辑缺陷：

1. **第一级（1 万～3 万字）**：
   - 验证 TXT（UTF-8 / UTF-8 BOM / GBK / GB18030）、DOCX、EPUB 解析准确性与章节识别置信度。
   - 验证逐章分析、证据引用核验、圣经审核与单集剧本生成闭环。
2. **第二级（10 万～20 万字）**：
   - 验证跨章节人物消歧、别名合并、动态关系区间变化、时间线排序与伏笔追踪。
   - 验证连续 5 集剧本的剧情衔接、防剧透过滤、前集修改后自动标记后续集待校验。
3. **第三级（30 万～50 万字）**：
   - 样本：10 万字 TXT、30 万字 DOCX、50 万字 EPUB（构造或脱敏测试语料）。
   - 验证大文件后台导入不卡顿、可中途取消、数千段落 FTS5/LIKE 检索响应、任务暂停/重启恢复不丢已完成章节、旧版剧本绝不被覆盖。

---

## 3. 安全与容错专项用例

1. **ZIP / 文档攻击防护**：构造超限解压尺寸、路径穿越（`../evil.txt`）、畸形 XML 实体与 DRM 标记 EPUB，验证导入器稳定拒绝并返回明确 `IMPORT_*` 错误码。
2. **密钥安全**：验证 `app.db`、日志目录与项目备份包中均不包含明文 API Key；验证 DPAPI 密文仅存于 `Config/secrets/` 且不随备份导出。
3. **纯本地网络隔离**：在 `local_only` 模式下配置外部 URL 或返回 302 重定向到外部域名的本地 Mock 服务，验证请求被拦截且不发生外发。
4. **不可覆盖保护**：
   - 对已 `approved` 的人物档案重跑分析，验证仅产生建议/冲突记录而不覆盖已确认字段。
   - 对已有 `v1`（已批准）的分集重新生成剧本，验证生成 `v2` 且 `v1` 场景完整保留。
   - 尝试删除被 `evidence_links` 引用的原著段落，验证数据库 `RESTRICT` 约束拦截。
5. **异常退出与无模型容错**：
   - 无任何模型配置 / 无网络 / Ollama 关闭时，验证项目管理、小说导入、阅读器、圣经手动编辑与导出仍完全可用且不崩溃。
   - 模拟任务运行中强制退出进程，重启后验证租约过期任务自动恢复为待续跑状态。

---

## 4. 每阶段必过命令清单

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run typecheck
npm run test
npm run build
```
