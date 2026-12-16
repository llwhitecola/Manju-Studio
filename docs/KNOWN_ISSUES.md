# 已知问题与 V1.0 范围说明（KNOWN_ISSUES）

## 1. V1.0 已知限制
1. **Anthropic 原生协议**：当前 V1.0 原生支持 Ollama、LM Studio、OpenAI 官方与所有 OpenAI 兼容 API（含中转网关）；Anthropic 原生 Messages API 适配器预留于后续小版本扩展。
2. **向量语义检索（P2）**：V1.0 默认采用 SQLite FTS5 `trigram` + `< 3` 字符中文短词参数化 `LIKE` 混合检索，已预留 `EmbeddingProvider` Trait 与 `source_segments.embedding` 字段，不将向量数据库作为启动硬依赖。
3. **离线 WebView2 安装包**：默认 NSIS 配置采用 `downloadBootstrapper`（体积小，适用于 Windows 11 及联网 Windows 10）。若需在完全断网的 Windows 10 环境中安装，请下载微软官方 Fixed Version WebView2 Runtime 并将 `src-tauri/tauri.conf.json` 中的 `webviewInstallMode` 改为 `fixedRuntime` 后重新执行 `npm run tauri build`。
4. **Windows DPAPI 跨设备迁移**：项目备份包（`.zip`）严格不包含 API Key 密文；在另一台 Windows 电脑或切换 Windows 用户后恢复备份，只需在“模型管理”中重新录入云端 API Key 即可。
5. **异常强制断电后的人工确认**：若在云端模型请求尚未返回前强制终止进程，V1.0.1 重启恢复时会将该在途子步骤标记为 `unknown_outcome`（请求结果未知）并暂停自动重发以防止重复计费，需用户在“AI 任务中心”手动选择“确认重跑”或“跳过此步”。

## 2. V1.0 明确不包含的功能（规划至 V2+）
- AI 绘图、人物三视图生成、分镜画面生成
- AI 视频生成、AI 配音、音乐生成、自动剪辑
- 云端账号体系、多用户在线协作、订阅计费与在线素材市场
