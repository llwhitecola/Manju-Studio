# Manju Studio — AI 管道、Provider 接口与持久化调度设计（AI_PIPELINE）

## 1. 统一 AI Provider 接口设计（Rust）

所有 AI 调用均封装在 `crates/manju-core/src/providers/`，由 `reqwest` (rustls) 驱动，严禁前端直连。

### 1.1 核心 Trait 与能力声明
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub structured_json_schema: bool,
    pub json_object_mode: bool,
    pub list_models: bool,
    pub token_usage: bool,
    pub max_context_tokens: Option<u32>,
}

#[async_trait::async_trait]
pub trait AiProvider: Send + Sync {
    fn id(&self) -> &str;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn test_connection(&self) -> Result<ProviderHealth, ManjuError>;
    async fn list_models(&self) -> Result<Vec<ModelInfo>, ManjuError>;
    async fn generate(
        &self,
        request: AiRequest,
        cancel: tokio_util::sync::CancellationToken,
        chunks: Option<tokio::sync::mpsc::Sender<AiChunk>>,
    ) -> Result<AiResponse, ManjuError>;
}

/// 可选向量化接口（不作为 V1 启动硬依赖）
#[async_trait::async_trait]
pub trait EmbeddingProvider: Send + Sync {
    fn id(&self) -> &str;
    async fn embed(
        &self,
        texts: &[String],
        cancel: tokio_util::sync::CancellationToken,
    ) -> Result<Vec<Vec<f32>>, ManjuError>;
}
```

### 1.2 首批适配器矩阵
| Provider | 协议与流式格式 | 说明 |
|---|---|---|
| **Ollama** | 原生 `/api/chat`、`/api/tags`（NDJSON 流式） | 支持 `format` JSON Schema，默认本地 loopback |
| **LM Studio** | OpenAI 兼容 `/v1/chat/completions`、`/v1/models`（SSE 流式） | 复用兼容传输层，默认本地 loopback |
| **OpenAI Compatible** | `/v1/chat/completions`、`/v1/models`（SSE 流式） | 支持本地或云端自定义 Base URL 与 DPAPI 密钥 |
| **OpenAI / Anthropic** | 预留扩展模块 | 遵循同一 `AiProvider` trait |

---

## 2. 模型路由与隐私策略

### 2.1 十类任务路由键
1. `chapter_summary`（默认建议：本地模型）
2. `character_extraction`（默认建议：本地模型）
3. `relationship_extraction`（默认建议：本地模型）
4. `worldbuilding_analysis`（默认建议：本地/云端）
5. `timeline_analysis`（默认建议：本地/云端）
6. `foreshadowing_analysis`（默认建议：本地初提 + 云端复核）
7. `adaptation_outline`（默认建议：高能力云端模型）
8. `episode_outline`（默认建议：高能力云端模型）
9. `episode_script`（默认建议：高能力云端模型）
10. `quality_review`（默认建议：本地初检 + 云端复核）

### 2.2 三种隐私策略（强制执行）
1. **`local_only`（纯本地模式）**：
   - 仅允许解析到 `127.0.0.1` / `::1` / `localhost` 的本地 Provider。
   - 禁止 HTTP 3xx 跳转到非 loopback 地址；若某任务路由到云端模型，直接拦截并返回 `SECURITY_LOCAL_ONLY_BLOCKED`。
2. **`hybrid`（混合模式）**：
   - 严格按 `task_routes` 执行。调用云端模型前，UI 必须显式展示当前模型、任务类型及数据发送范围，由用户确认；**本地失败禁止静默转云端，云端失败禁止静默转其他云端**。
3. **`cloud_first`（云端优先模式）**：
   - 优先使用用户已授权的云端配置，同样受显式范围确认与禁止隐式跨云回退约束。

---

## 3. 结构化输出校验与修复环

流式响应（`Channel<AiChunk>`）仅用于 UI 草稿预览，**绝不直接写入正式业务表**。完整输出必须依次通过：
1. **JSON 提取与解析**：优先使用 Provider 原生结构化输出；不支持时剥离 Markdown 代码围栏后用 `serde_json` 解析。
2. **JSON Schema 校验**：通过 `jsonschema` crate 验证字段类型、必填项与枚举范围。
3. **领域与证据约束校验**：
   - 检查引用 `chapter_id` / `segment_id` 存在性。
   - 核验 `quote` 是否真实存在于对应 `source_segments.content` 中。
   - 检查是否试图修改已确认（`approved`）的圣经条目。
4. **有限修复重试（最多 2 次）**：若步骤 1～2 失败，将结构化校验错误反馈给模型要求仅修复 JSON 格式；仍失败则将步骤标记为 `failed` 并保留原始输出供人工排查。

---

## 4. 四层小说分析管道

1. **第一层（原始资料）**：章节与段落切分、UTF-8 字节偏移、SHA-256 指纹与 FTS5 trigram 索引。
2. **第二层（逐章分析）**：
   - 每章作为独立 `job_step`；若单章超过模型安全上下文预算，按自然段落滑动切块（带重叠上下文）分别提取后再归并。
   - 产出 `chapter_summaries` 与待审核候选事实（人物、别名、关系、地点、势力、道具、世界观、时间线、伏笔）及 `evidence_links`。
3. **第三层（跨章节归并）**：
   - 人物消歧与别名合并（识别同一人物不同称呼）、关系时间区间串联（如敌对 → 合作）、重复事件去重、时间线先后排序、伏笔与回收事件关联、前后矛盾标记。
4. **第四层（全书总览）**：
   - 生成全书简介、核心主题、主/支线剧情、主要人物成长线、世界观概览、势力关系、剧情转折、高潮、结局分析与伏笔总表。

**保护规则**：重跑某章或全书分析时，凡人工已确认（`approved`）或已修改（`modified`）的圣经记录，系统仅生成“冲突/更新建议”，绝不自动覆盖。

---

## 5. 混合 RAG 检索与 Context Builder

### 5.1 混合检索策略
1. **FTS5 Trigram 全文检索**：覆盖 3 字及以上中文词组与完整句子。
2. **短词 LIKE + 别名精确回退**：当查询长度 `< 3` 个 Unicode 字符（例如两字人名“林渊”）时，自动切换参数化 `LIKE` 与 `character_aliases` 精确索引，确保零漏召。
3. **章节范围与时间线过滤**：严格按 `narrative_order <= current_episode_max_chapter` 过滤，**防止提前泄露后续反转（防剧透）**。
4. **可选向量检索（P2 增强）**：通过 `EmbeddingProvider` 将段落向量存入 `source_segments.embedding`，在 Rust 中计算余弦相似度做重排；无 Embedding 模型时无缝退化为前三路混合检索。

### 5.2 分集剧本 Context Pack 预算分配
生成第 `N` 集剧本前，Context Builder 按优先级与模型 `context_length` 动态裁剪：
1. 当前项目改编设定与目标时长（60～180s，默认 120s）—— 必留
2. 已确认的小说圣经核心约束（人物档案、世界观规则）—— 高优
3. 当前集分集大纲与剧情节点（`episode_beats`）—— 必留
4. 前序集连续性快照（`continuity_snapshots`：人物状态、知情范围、道具状态、未完悬念）—— 高优
5. 对应原著章节摘要与高相关原文证据段落 —— 按剩余 Token 预算动态填充
6. 当前允许知晓的未回收伏笔 —— 中优
7. 用户本集特别创作指令 —— 必留

---

## 6. 持久化任务调度器（Tokio + SQLx）

- **幂等键**：`sha256(project_id | task_type | target_id | input_version | model_config_rev | prompt_version)`；用户显式点击“重跑”时附加递增修订号创建新任务。
- **并发控制**：按 `model_profile_id` 维护独立的 `tokio::sync::Semaphore`（许可数 = `max_concurrency`），避免本地 Ollama/LM Studio 被并发打爆。
- **租约与崩毁恢复**：Worker 领取任务时写入 `lease_until` 并周期性更新 `heartbeat_at`；应用重启时，将 `status = 'running'` 且 `lease_until < now()` 的任务自动重置为 `pending` 以便安全续跑。
- **暂停与取消**：
  - `pause`：停止派发新子步骤，在当前安全检查点保存 `checkpoint_json` 并置为 `paused`。
  - `cancel`：触发对应 `CancellationToken` 中止在途 HTTP 请求，确保不提交已取消步骤的数据库写入。
- **退避重试**：仅对 `429`、超时与暂时性网络错误执行有界指数退避（尊重 `Retry-After` 响应头）；认证失败（401/403）、配置非法或隐私拦截直接终止，不盲目重试。
- **重复计费提示**：因应用被强制终止后重启会重发未提交的在途外部请求，UI 需明确提示云端任务在异常中断续跑时可能产生重复计费。
