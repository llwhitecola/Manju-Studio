<h1 align="center">Manju Studio</h1>

<p align="center"><strong>把长篇小说改编成每集 1～3 分钟的漫剧剧本</strong></p>

<p align="center">
  <a href="https://github.com/llwhitecola/Manju-Studio/releases/download/v1.0.8/ManjuStudio-1.0.8-x64-setup.exe"><strong>下载 Windows x64 安装包</strong></a>
  · <a href="https://github.com/llwhitecola/Manju-Studio/releases/latest">最新版本</a>
  · <a href="./docs/USER_MANUAL.md">使用手册</a>
  · <a href="./CHANGELOG.md">更新日志</a>
  · <a href="./LICENSE">非商用许可</a>
</p>

Manju Studio 是一款本地优先的 Windows 桌面应用。导入 **TXT、EPUB 或 DOCX** 小说后，你可以核对人物和伏笔，安排每集的冲突与悬念，再逐场打磨画面、动作和对白。定稿后可导出 **Word（DOCX）、Markdown、TXT 或 JSON**。

[![分集剧本工作台。左侧切换分集，右侧编辑场景和对白，上方显示版本与预计时长](./docs/screenshots/script-editor.png)](./docs/screenshots/script-editor.png)

*《青云问道》第一集预计 118 秒。工作台分别估算对白、旁白、动作、转场和停顿的用时，便于决定哪一场需要删减。*

## 从原著到定稿

| 人物档案 · 核对设定 | 章节阅读器 · 回到原文 |
| --- | --- |
| [![林渊等六人的档案，显示身份、别名和确认状态](./docs/screenshots/characters.png)](./docs/screenshots/characters.png) | [![从林渊的人物证据跳转到第一章，原文段落高亮](./docs/screenshots/reader.png)](./docs/screenshots/reader.png) |
| 在「小说圣经」里核对人物别名、身份和动机。重新分析时，已确认的设定会保留。 | 点击人物卡片上的「证据」，再选「跳转原著段落」，即可找到并高亮对应原文。 |
| **人物关系图 · 追踪关系变化** | **质量审核 · 检查剧情衔接** |
| [![人物关系图，显示林渊与父亲、师父、同门的关系和起始章节](./docs/screenshots/relationships.png)](./docs/screenshots/relationships.png) | [![第二版剧本的质量审核记录，按严重程度列出问题和修改建议](./docs/screenshots/review.png)](./docs/screenshots/review.png) |
| 查看师徒、父子等关系从哪一章开始，结合时间线和伏笔安排剧情。 | 林渊还没见到石碑，怎么就知道了断剑的来历？审核会标出这类问题，供你决定是否修改。 |

*以上截图取自 v1.0.3 的实际前端，使用《青云问道》示例数据。点击图片可查看原图。*

## 开始创作

**安装**　支持 Windows 10 / 11 x64。下载 [v1.0.8 安装包](https://github.com/llwhitecola/Manju-Studio/releases/download/v1.0.8/ManjuStudio-1.0.8-x64-setup.exe) 后运行安装向导。若系统缺少 WebView2，安装程序会联网下载。v1.0.8 安装包未做代码签名，可下载 [SHA-256 校验文件](https://github.com/llwhitecola/Manju-Studio/releases/download/v1.0.8/ManjuStudio-1.0.8-x64-setup.exe.sha256) 核对文件。

1. **建项目，导入原著。** 点击「新建项目」，填写原著书名和目标时长。在「小说导入」中选择文件，核对章节标题、编码和需要忽略的内容，再点击「确认目录并入库」。
2. **接入模型。** 在「模型管理」中添加 Ollama、LM Studio 或 OpenAI 兼容服务，测试连接并设置默认模型。只想先阅读、搜索或手动编辑时，可以跳过这一步。
3. **逐章分析。** 在「小说分析」中开始全书逐章分析。完成后合并跨章重复人物、生成全书总览，再到「小说圣经」确认关键设定。长任务可在「AI 任务中心」暂停、继续或重试。
4. **写出第一集。** 在「改编规划」里确定总集数，生成分集大纲并调整剧情节点。进入「分集剧本」，选择第一集，生成初稿或手动新建。可以只重写一场，对比两个版本，再点击「保存并批准」。
5. **审核并导出。** 在「质量审核」中查看目标版本和修改建议，然后到「导出与备份」导出单集、整季或小说圣经。审核与导出优先使用已批准的版本。未配置模型时仅检查时长。

## 模型、隐私与备份

- **只在本机处理原著**　首次启动默认使用纯本地模式，只允许连接本机模型。Ollama 常用地址为 `http://127.0.0.1:11434`，LM Studio 为 `http://127.0.0.1:1234`。
- **按任务选模型**　混合模式下，可以让本地模型做章节摘要，另选模型写剧本或做审核。逐章分析使用远程模型时，发送前会显示接收方和章节范围。
- **保护项目资料**　每个项目使用独立的 SQLite 数据库。API Key 通过 Windows DPAPI 加密，项目备份不含密钥，换机后需重新配置。
- **迁移或升级**　点击「立即备份当前项目」生成 ZIP。默认位置为数据根目录下的 `Backups/<项目 ID>/`。建议将备份另存到其他磁盘，再升级或迁移。数据根目录可在「软件设置」中查看。

## 本地开发

桌面端使用 **Tauri 2 + WebView2**，界面使用 **React、TypeScript、Vite、Tailwind CSS 和 Zustand**。Rust 核心通过 Tokio 调度任务，通过 SQLx 访问 SQLite。Node.js 仅用于开发、构建和测试。

在 Windows x64 上准备 Git、Node.js 22、Rust stable（MSVC）、WebView2 Runtime，以及带有「使用 C++ 的桌面开发」工作负载和 Windows SDK 的 Visual Studio Build Tools。

```powershell
git clone https://github.com/llwhitecola/Manju-Studio.git
cd Manju-Studio
npm ci
npm run tauri dev
```

<details>
<summary>运行测试并打包 Windows 安装程序</summary>

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

npm run typecheck
npm test
npx playwright install chromium
npm run test:e2e
npm run build

npm run tauri build
```

NSIS 安装包生成在 `target/release/bundle/nsis/`。Playwright 测试使用模拟的 Tauri IPC，无需连接真实模型。

</details>

## 文档

| 主题 | 相关资料 |
| --- | --- |
| 使用与升级 | [使用手册](./docs/USER_MANUAL.md) · [已知限制](./docs/KNOWN_ISSUES.md) · [更新日志](./CHANGELOG.md) |
| 产品与规划 | [产品需求](./docs/PRD.md) · [开发计划与阶段记录](./docs/DEVELOPMENT_PLAN.md) |
| 技术设计 | [系统架构](./docs/ARCHITECTURE.md) · [数据库](./docs/DATABASE.md) · [AI 分析与模型路由](./docs/AI_PIPELINE.md) |
| 开发与验证 | [协作规范](./AGENTS.md) · [测试计划](./docs/TEST_PLAN.md) · [性能基准](./docs/BENCHMARKS.md) |

## 许可与声明（不可商用）

> **重要声明**：本项目仅限**个人学习、研究与非商业用途**使用，**严禁用于任何商业用途**。

- 未经作者事先书面授权，禁止将本软件（含源代码、编译产物、安装包及衍生修改版）用于销售、转售、有偿分发、SaaS 服务、商业化集成或任何直接/间接盈利活动。
- 完整条款请参阅 [LICENSE](./LICENSE)。
- 使用者应自行确保所导入小说与生成内容的版权合法性，作者不对第三方内容版权纠纷承担责任。
