import type { Page } from "@playwright/test";

export interface MockIpcOptions {
  onboardingCompleted?: boolean;
  failModelTest?: boolean;
}

/**
 * Installs a stateful, Zod-compliant Mock Tauri 2 IPC backend into the browser page.
 * No real Rust backend, SQLite files, or external AI API keys are used.
 */
export async function installMockTauriIpc(page: Page, options: MockIpcOptions = {}) {
  await page.addInitScript((opts: MockIpcOptions) => {
    const now = "2026-12-16T02:00:00.000Z";
    const callbacks = new Map<number, (payload: unknown) => void>();
    let nextCbId = 1;

    const state = {
      onboardingCompleted: opts.onboardingCompleted ?? true,
      failModelTest: opts.failModelTest ?? false,
      analysisJob: null as null | { id: string; projectId: string; taskType: string; status: string; progress: number; currentStep: string; lastError: null; createdAt: string; updatedAt: string },
      privacyMode: "local_only" as "local_only" | "hybrid" | "cloud_first",
      projects: [
        {
          id: "11111111-1111-4111-8111-111111111111",
          name: "青云问道·第一季",
          description: "玄幻修仙长篇漫剧改编项目",
          coverPath: null,
          sourceTitle: "青云问道",
          rootPath: "D:\\ManjuStudio\\Projects\\11111111-1111-4111-8111-111111111111",
          adaptationType: "AI 动漫漫剧",
          targetEpisodeDuration: 120,
          minEpisodeDuration: 60,
          maxEpisodeDuration: 180,
          fidelityLevel: "faithful",
          narrativeStyle: "连续剧集",
          pacing: "中快节奏",
          language: "zh-CN",
          status: "active",
          lastOpenedAt: now,
          createdAt: now,
          updatedAt: now,
          directoryHealth: {
            rootExists: true,
            projectDbExists: true,
            existingSubdirs: ["source", "analysis", "bible", "adaptation", "scripts", "exports", "cache", "backups"],
            missingSubdirs: [],
          },
          chapterCount: 2,
          characterCount: 2,
          episodeCount: 2,
          jobCount: 0,
        },
        {
          id: "22222222-2222-4222-8222-222222222222",
          name: "星海迷航·测试项目",
          description: "科幻短剧测试项目",
          coverPath: null,
          sourceTitle: "星海迷航",
          rootPath: "D:\\ManjuStudio\\Projects\\22222222-2222-4222-8222-222222222222",
          adaptationType: "AI 动漫漫剧",
          targetEpisodeDuration: 120,
          minEpisodeDuration: 60,
          maxEpisodeDuration: 180,
          fidelityLevel: "balanced",
          narrativeStyle: "连续剧集",
          pacing: "快节奏",
          language: "zh-CN",
          status: "active",
          lastOpenedAt: now,
          createdAt: now,
          updatedAt: now,
          directoryHealth: {
            rootExists: true,
            projectDbExists: true,
            existingSubdirs: ["source", "analysis", "bible", "adaptation", "scripts", "exports", "cache", "backups"],
            missingSubdirs: [],
          },
          chapterCount: 0,
          characterCount: 0,
          episodeCount: 0,
          jobCount: 0,
        },
      ],
      documents: [
        {
          id: "doc-1",
          projectId: "11111111-1111-4111-8111-111111111111",
          fileName: "青云问道_精校.txt",
          fileType: "txt",
          contentHash: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
          encoding: "UTF-8",
          characterCount: 12800,
          docVersion: 1,
          importStatus: "completed",
          chapterCount: 2,
          createdAt: now,
        },
      ],
      chapters: [
        {
          id: "chap-1",
          documentId: "doc-1",
          chapterNumber: 1,
          volumeNumber: 1,
          volumeTitle: "第一卷 初入青云",
          title: "第一章 寒山拜师",
          wordCount: 3200,
          startOffset: 0,
          endOffset: 9600,
          confidence: 0.98,
          isIgnored: false,
          analysisStatus: "completed",
          segmentCount: 2,
        },
        {
          id: "chap-2",
          documentId: "doc-1",
          chapterNumber: 2,
          volumeNumber: 1,
          volumeTitle: "第一卷 初入青云",
          title: "第二章 断剑遗秘",
          wordCount: 3400,
          startOffset: 9601,
          endOffset: 19800,
          confidence: 0.96,
          isIgnored: false,
          analysisStatus: "completed",
          segmentCount: 2,
        },
      ],
      segments: {
        "chap-1": [
          {
            id: "seg-1-1",
            chapterId: "chap-1",
            segmentIndex: 0,
            content: "暮雪纷飞，少年林渊背负残剑，独自立于青云山门之前。",
            startOffset: 0,
            endOffset: 78,
          },
          {
            id: "seg-1-2",
            chapterId: "chap-1",
            segmentIndex: 1,
            content: "玄清长老拂尘一挥，沉声道：“此子骨龄虽晚，剑心却如冰镜。”",
            startOffset: 79,
            endOffset: 168,
          },
        ],
        "chap-2": [
          {
            id: "seg-2-1",
            chapterId: "chap-2",
            segmentIndex: 0,
            content: "密室石碑之上，刻着灵脉封禁与玄铁断剑的古老盟约。",
            startOffset: 0,
            endOffset: 72,
          },
          {
            id: "seg-2-2",
            chapterId: "chap-2",
            segmentIndex: 1,
            content: "林渊指尖触及断剑，寒光骤起，唤醒了沉睡百年的剑灵。",
            startOffset: 73,
            endOffset: 150,
          },
        ],
      } as Record<string, Array<{ id: string; chapterId: string; segmentIndex: number; content: string; startOffset: number; endOffset: number }>>,
      models: [
        {
          id: "model-ollama-1",
          name: "本地 Ollama Qwen2.5",
          providerType: "ollama",
          baseUrl: "http://127.0.0.1:11434",
          apiPath: null,
          modelName: "qwen2.5:14b",
          isLocal: true,
          contextLength: 16384,
          maxOutputTokens: 4096,
          temperature: 0.3,
          timeoutSecs: 120,
          maxConcurrency: 2,
          capabilities: {
            streaming: true,
            structuredJsonSchema: true,
            jsonObjectMode: true,
            listModels: true,
            tokenUsage: true,
            maxContextTokens: 16384,
          },
          isDefault: true,
          enabled: true,
          hasApiKey: false,
          configRevision: 1,
          createdAt: now,
          updatedAt: now,
        },
      ],
      taskRoutes: [
        "chapter_summary",
        "character_extraction",
        "relationship_extraction",
        "worldbuilding_analysis",
        "timeline_analysis",
        "foreshadowing_analysis",
        "adaptation_outline",
        "episode_outline",
        "episode_script",
        "quality_review",
      ].map((taskType) => ({
        taskType,
        modelProfileId: "model-ollama-1",
        modelProfileName: "本地 Ollama Qwen2.5",
        isLocal: true,
        configRevision: 1,
      })),
      characters: [
        {
          id: "char-1",
          name: "林渊",
          aliases: ["阿渊", "寒山剑童"],
          gender: "男",
          age: "17岁",
          identity: "青云宗外门弟子",
          description: "背负残剑拜入青云宗的少年剑修",
          personality: "隐忍坚毅",
          background: "出身寒山旧族",
          abilities: "冰镜剑心",
          factionId: "fac-1",
          motivation: "查明家族覆灭真相",
          goal: "重铸玄铁断剑",
          growthArc: "从外门杂役成长为剑道宗师",
          appearance: "青衫束发，眉目冷峻",
          currentStatus: "在宗门修行",
          firstChapterId: "chap-1",
          lastChapterId: "chap-2",
          approvalStatus: "pending",
          updatedAt: now,
        },
        {
          id: "char-2",
          name: "玄清长老",
          aliases: ["玄清真人"],
          gender: "男",
          age: "六旬",
          identity: "青云宗执法长老",
          description: "识破林渊剑心天赋的引路人",
          personality: "外冷内热",
          background: "青云宗长老",
          abilities: "御剑术",
          factionId: "fac-1",
          motivation: "守护山门秘辛",
          goal: "培养传人",
          growthArc: "逐渐信任林渊",
          appearance: "白须道袍，手持拂尘",
          currentStatus: "镇守青云山",
          firstChapterId: "chap-1",
          lastChapterId: "chap-2",
          approvalStatus: "approved",
          updatedAt: now,
        },
      ],
      relationships: [
        {
          id: "rel-1",
          sourceCharacterId: "char-2",
          sourceCharacterName: "玄清长老",
          targetCharacterId: "char-1",
          targetCharacterName: "林渊",
          relationshipType: "师徒",
          description: "玄清长老收林渊入青云宗",
          validFromChapter: 1,
          validToChapter: null,
          approvalStatus: "pending",
          updatedAt: now,
        },
      ],
      worldRules: [
        {
          id: "wr-1",
          category: "修炼体系",
          title: "剑心九境",
          description: "凡剑修必先凝炼剑心，方可引动灵脉",
          scope: "全书通用",
          limitations: "逆脉行功必遭反噬",
          sourceChapterId: "chap-1",
          approvalStatus: "approved",
          updatedAt: now,
        },
      ],
      factions: [
        {
          id: "fac-1",
          name: "青云宗",
          description: "镇守寒山灵脉的百年剑宗",
          sourceChapterId: "chap-1",
          approvalStatus: "approved",
          updatedAt: now,
        },
      ],
      timeline: [
        {
          id: "tl-1",
          title: "林渊寒山拜师",
          description: "暮雪之日，林渊立于青云山门前拜入师门",
          storyTime: "天元三年冬",
          narrativeOrder: 10,
          sourceChapterId: "chap-1",
          isTimeUncertain: false,
          confidence: 0.95,
          approvalStatus: "approved",
          updatedAt: now,
        },
      ],
      foreshadowing: [
        {
          id: "fs-1",
          title: "玄铁断剑的古老盟约",
          description: "断剑觉醒剑灵，暗指百年前封禁真相",
          firstChapterId: "chap-2",
          expectedPayoffChapterId: null,
          payoffChapterId: null,
          status: "open",
          approvalStatus: "pending",
          updatedAt: now,
        },
      ],
      seasons: [
        {
          id: "season-1",
          projectId: "11111111-1111-4111-8111-111111111111",
          adaptationPlanId: "plan-1",
          seasonNumber: 1,
          title: "第一季：寒山剑鸣",
          synopsis: "林渊拜入青云宗并唤醒断剑剑灵",
          coreConflict: "外门排挤与秘境暗流",
          episodeCount: 2,
          climax: "断剑觉醒破局",
          endingHook: "密室石碑亮起血纹",
          bridgeToNext: "下季开启秘境试炼",
          approvalStatus: "approved",
          updatedAt: now,
        },
      ],
      episodes: [
        {
          id: "ep-1",
          projectId: "11111111-1111-4111-8111-111111111111",
          seasonId: "season-1",
          episodeNumber: 1,
          title: "寒山暮雪立门前",
          synopsis: "林渊风雪拜师，玄清长老破例收入门下",
          coreConflict: "山门守卫阻拦与长老慧眼识珠",
          climax: "残剑共鸣震散风雪",
          endingHook: "玄清长老盯着断剑露出异色",
          nextEpisodeImpact: "林渊进入外门并触发石碑异动",
          estimatedDuration: 118,
          currentScriptVersionId: "ver-2",
          approvedScriptVersionId: "ver-1",
          needsRevalidation: false,
          status: "draft",
          beats: [
            {
              id: "beat-1",
              episodeId: "ep-1",
              beatNumber: 1,
              beatType: "开场钩子",
              description: "雪夜孤影背负残剑登阶",
              sourceChapterId: "chap-1",
            },
          ],
          updatedAt: now,
        },
        {
          id: "ep-2",
          projectId: "11111111-1111-4111-8111-111111111111",
          seasonId: "season-1",
          episodeNumber: 2,
          title: "断剑初鸣石碑现",
          synopsis: "林渊误入密室，唤醒百年剑灵",
          coreConflict: "石碑禁制反噬与剑灵认主",
          climax: "寒光冲霄",
          endingHook: "剑灵低语昔日旧案",
          nextEpisodeImpact: "开启追查灭门线索",
          estimatedDuration: 124,
          currentScriptVersionId: null,
          approvedScriptVersionId: null,
          needsRevalidation: false,
          status: "outline",
          beats: [],
          updatedAt: now,
        },
      ],
      scriptVersions: [
        {
          id: "ver-2",
          episodeId: "ep-1",
          versionNumber: 2,
          content: {
            title: "第一集：寒山暮雪立门前（精修版）",
            synopsis: "林渊风雪拜师，残剑初鸣",
            endingHook: "玄清长老瞳孔骤缩：这竟是百年前的玄铁剑！",
            scenes: [
              {
                sceneNumber: 1,
                location: "青云山门石阶",
                timeDescription: "黄昏·大雪",
                characters: ["林渊", "玄清长老"],
                sceneDescription: "鹅毛大雪中，林渊背负缠布残剑拾级而上，目光沉静。",
                actions: [{ text: "林渊拂去肩头积雪，抱拳行礼。", durationSecs: 4 }],
                expressions: ["坚毅"],
                dialogues: [
                  { character: "林渊", line: "弟子林渊，求入青云门下。", emotion: "沉稳" },
                  { character: "玄清长老", line: "此子剑心如冰镜，准你入山。", emotion: "威严" },
                ],
                narration: ["天元三年冬，一场改变青云宗命运的风雪悄然而至。"],
                innerMonologue: [],
                emotionCues: ["肃穆"],
                soundEffects: ["风雪呼啸", "剑鞘轻鸣"],
                transition: "切至",
                transitionSecs: 1.0,
                pauseSecs: 2.0,
                estimatedDurationSecs: 62,
              },
              {
                sceneNumber: 2,
                location: "青云大殿侧廊",
                timeDescription: "夜",
                characters: ["林渊", "玄清长老"],
                sceneDescription: "残剑在烛火下泛出幽蓝微光。",
                actions: [{ text: "玄清长老抬手按住剑柄。", durationSecs: 3.5 }],
                expressions: ["震惊"],
                dialogues: [
                  { character: "玄清长老", line: "这把断剑，你是从何处得来？", emotion: "低沉" },
                ],
                narration: [],
                innerMonologue: [],
                emotionCues: ["悬念"],
                soundEffects: ["剑鸣"],
                transition: "黑屏",
                transitionSecs: 1.5,
                pauseSecs: 2.0,
                estimatedDurationSecs: 56,
              },
            ],
          },
          durationReport: {
            totalSecs: 118,
            dialogueSecs: 48,
            narrationSecs: 18,
            actionSecs: 26,
            transitionSecs: 10,
            pauseSecs: 16,
            status: "ok",
            warnings: [],
            trimCandidateScenes: [],
          },
          providerId: "model-ollama-1",
          modelId: "qwen2.5:14b",
          revisionNote: "优化开场节奏",
          isApproved: false,
          createdAt: now,
          updatedAt: now,
        },
        {
          id: "ver-1",
          episodeId: "ep-1",
          versionNumber: 1,
          content: {
            title: "第一集：寒山暮雪立门前（初版）",
            synopsis: "林渊风雪拜师",
            endingHook: "玄清长老凝视残剑",
            scenes: [
              {
                sceneNumber: 1,
                location: "青云山门石阶",
                timeDescription: "黄昏·大雪",
                characters: ["林渊", "玄清长老"],
                sceneDescription: "大雪中林渊登上青云山门。",
                actions: [{ text: "林渊抱拳行礼。", durationSecs: 3 }],
                expressions: ["沉着"],
                dialogues: [{ character: "林渊", line: "求见长老。", emotion: "坚定" }],
                narration: [],
                innerMonologue: [],
                emotionCues: [],
                soundEffects: ["风雪"],
                transition: "切至",
                transitionSecs: 1.0,
                pauseSecs: 1.5,
                estimatedDurationSecs: 105,
              },
            ],
          },
          durationReport: {
            totalSecs: 105,
            dialogueSecs: 40,
            narrationSecs: 15,
            actionSecs: 24,
            transitionSecs: 10,
            pauseSecs: 16,
            status: "ok",
            warnings: [],
            trimCandidateScenes: [],
          },
          providerId: "model-ollama-1",
          modelId: "qwen2.5:14b",
          revisionNote: "初版定稿",
          isApproved: true,
          createdAt: now,
          updatedAt: now,
        },
      ],
      reviewIssues: [
        {
          id: "iss-1",
          projectId: "11111111-1111-4111-8111-111111111111",
          episodeId: "ep-1",
          scriptVersionId: "ver-2",
          sceneId: null,
          issueType: "character_consistency",
          severity: "high",
          description: "场景 02 中玄清长老称谓与原著第一章略有偏差",
          suggestion: "建议统一使用“玄清长老”并在台词中保持古风敬称",
          evidenceId: "ev-1",
          status: "open",
          createdAt: now,
          updatedAt: now,
        },
      ],
    };

    function toProjectSummary(p: (typeof state.projects)[number]) {
      return {
        id: p.id,
        name: p.name,
        description: p.description,
        sourceTitle: p.sourceTitle,
        rootPath: p.rootPath,
        adaptationType: p.adaptationType,
        targetEpisodeDuration: p.targetEpisodeDuration,
        fidelityLevel: p.fidelityLevel,
        status: p.status,
        lastOpenedAt: p.lastOpenedAt,
        createdAt: p.createdAt,
        updatedAt: p.updatedAt,
      };
    }

    async function mockInvoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
      switch (cmd) {
        case "plugin:event|listen":
          return 1;
        case "plugin:event|unlisten":
          return null;
        case "plugin:dialog|open": {
          const optsArg = (args.options ?? args) as { title?: string };
          if (optsArg?.title?.includes("备份")) {
            return "D:\\ManjuStudio\\Backups\\青云问道_backup.zip";
          }
          return "D:\\Novels\\青云问道_新校本.txt";
        }
        case "app_bootstrap":
          return {
            appVersion: "1.0.2",
            dataRoot: "D:\\ManjuStudio",
            appDbPath: "D:\\ManjuStudio\\Config\\app.db",
            logsDir: "D:\\ManjuStudio\\Logs",
            privacyMode: state.privacyMode,
            fts5TrigramReady: true,
            activeProjectCount: state.projects.filter((p) => p.status === "active").length,
            archivedProjectCount: state.projects.filter((p) => p.status === "archived").length,
            modelProfileCount: state.models.filter((m) => m.enabled).length,
            onboardingCompleted: state.onboardingCompleted,
          };
        case "app_set_onboarding_completed":
          state.onboardingCompleted = Boolean(args.completed);
          return state.onboardingCompleted;
        case "privacy_policy_get":
          return state.privacyMode;
        case "privacy_policy_update":
          state.privacyMode = args.mode as typeof state.privacyMode;
          return state.privacyMode;
        case "project_list": {
          const q = args.query as { search?: string; status?: string } | null;
          let list = state.projects;
          if (q?.status) list = list.filter((p) => p.status === q.status);
          if (q?.search) {
            const s = q.search.toLowerCase();
            list = list.filter(
              (p) =>
                p.name.toLowerCase().includes(s) ||
                p.sourceTitle.toLowerCase().includes(s) ||
                p.description.toLowerCase().includes(s)
            );
          }
          return list.map(toProjectSummary);
        }
        case "project_get": {
          const found = state.projects.find((p) => p.id === args.id) ?? state.projects[0];
          return found;
        }
        case "project_create": {
          const input = args.input as {
            name: string;
            sourceTitle?: string;
            description?: string;
            targetEpisodeDuration?: number;
            fidelityLevel?: string;
          };
          const newId = `33333333-3333-4333-8333-${String(state.projects.length + 1).padStart(12, "0")}`;
          const created = {
            ...state.projects[0],
            id: newId,
            name: input.name,
            sourceTitle: input.sourceTitle ?? "",
            description: input.description ?? "",
            targetEpisodeDuration: input.targetEpisodeDuration ?? 120,
            fidelityLevel: (input.fidelityLevel ?? "faithful") as "faithful",
            rootPath: `D:\\ManjuStudio\\Projects\\${newId}`,
            chapterCount: 0,
            characterCount: 0,
            episodeCount: 0,
            jobCount: 0,
          };
          state.projects.unshift(created);
          return created;
        }
        case "job_list":
          return state.analysisJob ? [state.analysisJob] : [];
        case "analysis_dashboard_get":
          return {
            totalChapters: state.chapters.length, analyzedChapters: 0, failedChapters: 0,
            pendingChapters: state.chapters.length, characterCount: 0, relationshipCount: 0,
            worldRuleCount: 0, factionCount: 0, timelineCount: 0, foreshadowingCount: 0,
            hasBookAnalysis: false, recentJobs: state.analysisJob ? [state.analysisJob] : [],
          };
        case "analysis_book_get":
          return null;
        case "analysis_dispatch_preview":
          return {
            confirmationKey: "confirmed-mock-scope", requiresConfirmation: true,
            modelName: "chapter-review", destination: "https://model.invalid",
            configRevision: 2, documentVersion: 1, chapters: ["第 1 章《山门异变》"], wordCount: 500,
          };
        case "analysis_start":
          if (args.confirmationKey !== "confirmed-mock-scope") throw new Error("Missing mock confirmation");
          return state.analysisJob = {
            id: "mock-analysis-job", projectId: String(args.projectId), taskType: "novel_analysis",
            status: "running", progress: 0, currentStep: "等待执行章节", lastError: null, createdAt: now, updatedAt: now,
          };
        case "source_document_list":
          return state.documents;
        case "novel_import_preview": {
          return {
            previewId: "preview-001",
            fileName: "青云问道_新校本.txt",
            fileType: "txt",
            detectedEncoding: "UTF-8",
            totalCharacters: 25600,
            warnings: [],
            chapters: [
              {
                chapterNumber: 1,
                volumeNumber: 1,
                volumeTitle: "第一卷",
                title: "第一章 寒山拜师",
                wordCount: 3200,
                startOffset: 0,
                endOffset: 9600,
                confidence: 0.98,
                isIgnored: false,
                excerpt: "暮雪纷飞，少年林渊背负残剑...",
              },
              {
                chapterNumber: 2,
                volumeNumber: 1,
                volumeTitle: "第一卷",
                title: "第二章 断剑遗秘",
                wordCount: 3400,
                startOffset: 9601,
                endOffset: 19800,
                confidence: 0.95,
                isIgnored: false,
                excerpt: "密室石碑之上，刻着灵脉封禁...",
              },
            ],
          };
        }
        case "novel_import_commit": {
          const newDoc = {
            id: `doc-${state.documents.length + 1}`,
            projectId: String((args.request as { projectId: string }).projectId),
            fileName: "青云问道_新校本.txt",
            fileType: "txt",
            contentHash: "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
            encoding: "UTF-8",
            characterCount: 25600,
            docVersion: state.documents.length + 1,
            importStatus: "completed",
            chapterCount: 2,
            createdAt: now,
          };
          state.documents.unshift(newDoc);
          return newDoc;
        }
        case "chapter_list":
          return state.chapters;
        case "chapter_get_segments": {
          const chId = String(args.chapterId);
          const chap = state.chapters.find((c) => c.id === chId) ?? state.chapters[0];
          const segs = state.segments[chap.id] ?? [];
          return {
            chapter: chap,
            totalSegments: segs.length,
            offset: Number(args.offset ?? 0),
            limit: Number(args.limit ?? 80),
            segments: segs,
          };
        }
        case "novel_search": {
          const q = String(args.query ?? "");
          return [
            {
              segmentId: "seg-1-1",
              chapterId: "chap-1",
              chapterNumber: 1,
              chapterTitle: "第一章 寒山拜师",
              segmentIndex: 0,
              content: "暮雪纷飞，少年林渊背负残剑，独自立于青云山门之前。",
              matchUtf16Start: 7,
              matchUtf16End: 7 + q.length,
              searchMode: q.length < 3 ? "like_short_term" : "fts5_trigram",
            },
          ];
        }
        case "model_profile_list":
          return state.models.map((m) => ({
            id: m.id,
            name: m.name,
            providerType: m.providerType,
            baseUrl: m.baseUrl,
            modelName: m.modelName,
            isLocal: m.isLocal,
            isDefault: m.isDefault,
            enabled: m.enabled,
            hasApiKey: m.hasApiKey,
          }));
        case "model_profile_list_detail":
          return state.models;
        case "model_profile_upsert": {
          const input = args.input as {
            id?: string | null;
            name: string;
            providerType: string;
            baseUrl: string;
            apiPath?: string | null;
            modelName: string;
            apiKey?: string | null;
            contextLength: number;
            maxOutputTokens: number;
            temperature: number;
            timeoutSecs: number;
            maxConcurrency: number;
            isDefault: boolean;
            enabled: boolean;
          };
          const created = {
            id: input.id ?? `model-${state.models.length + 1}`,
            name: input.name,
            providerType: input.providerType,
            baseUrl: input.baseUrl,
            apiPath: input.apiPath ?? null,
            modelName: input.modelName,
            isLocal: input.baseUrl.includes("127.0.0.1") || input.baseUrl.includes("localhost"),
            contextLength: input.contextLength,
            maxOutputTokens: input.maxOutputTokens,
            temperature: input.temperature,
            timeoutSecs: input.timeoutSecs,
            maxConcurrency: input.maxConcurrency,
            capabilities: state.models[0].capabilities,
            isDefault: input.isDefault,
            enabled: input.enabled,
            hasApiKey: Boolean(input.apiKey),
            configRevision: 1,
            createdAt: now,
            updatedAt: now,
          };
          const idx = state.models.findIndex((m) => m.id === created.id);
          if (idx >= 0) state.models[idx] = created;
          else state.models.push(created);
          return created;
        }
        case "model_profile_test":
          if (state.failModelTest) {
            throw {
              code: "PROVIDER_UNREACHABLE",
              message: "无法连接到本地模型服务 (mock error)",
              retryable: true,
              details: null,
            };
          }
          return {
            ok: true,
            latencyMs: 24,
            message: "连接成功，Ollama 服务响应正常",
            modelsCount: 2,
          };
        case "task_route_get_all":
          return state.taskRoutes;
        case "task_route_update": {
          const tType = String(args.taskType);
          const pId = (args.modelProfileId as string | null) ?? null;
          const prof = state.models.find((m) => m.id === pId);
          state.taskRoutes = state.taskRoutes.map((r) =>
            r.taskType === tType
              ? {
                  ...r,
                  modelProfileId: pId,
                  modelProfileName: prof?.name ?? null,
                  isLocal: prof?.isLocal ?? null,
                }
              : r
          );
          return state.taskRoutes;
        }
        case "bible_characters_list":
          return state.characters;
        case "bible_relationships_list":
          return state.relationships;
        case "bible_world_rules_list":
          return state.worldRules;
        case "bible_factions_list":
          return state.factions;
        case "bible_timeline_list":
          return state.timeline;
        case "bible_foreshadowing_list":
          return state.foreshadowing;
        case "bible_entity_set_approval": {
          const eType = String(args.entityType);
          const eId = String(args.entityId);
          const st = String(args.status);
          if (eType === "character") {
            state.characters = state.characters.map((c) =>
              c.id === eId ? { ...c, approvalStatus: st } : c
            );
          }
          return null;
        }
        case "bible_evidence_list":
          return [
            {
              id: "ev-1",
              targetType: String(args.targetType),
              targetId: String(args.targetId),
              evidenceType: "direct_quote",
              quote: "暮雪纷飞，少年林渊背负残剑，独自立于青云山门之前。",
              chapterId: "chap-1",
              chapterNumber: 1,
              chapterTitle: "第一章 寒山拜师",
              segmentId: "seg-1-1",
              segmentIndex: 0,
              isVerified: true,
              confidence: 0.99,
            },
          ];
        case "season_list":
          return state.seasons;
        case "episode_list":
          return state.episodes;
        case "script_versions_list":
          return state.scriptVersions.filter((v) => v.episodeId === args.episodeId);
        case "script_estimate_duration":
          return {
            totalSecs: 120,
            dialogueSecs: 50,
            narrationSecs: 18,
            actionSecs: 26,
            transitionSecs: 10,
            pauseSecs: 16,
            status: "ok",
            warnings: [],
            trimCandidateScenes: [],
          };
        case "script_save_draft": {
          const input = args.input as {
            episodeId: string;
            content: (typeof state.scriptVersions)[0]["content"];
          };
          const nextNum = state.scriptVersions.length + 1;
          const saved = {
            ...state.scriptVersions[0],
            id: `ver-${nextNum}`,
            episodeId: input.episodeId,
            versionNumber: nextNum,
            content: input.content,
            isApproved: false,
            revisionNote: "手动保存",
          };
          state.scriptVersions.unshift(saved);
          return saved;
        }
        case "script_approve_version": {
          const vId = String(args.versionId);
          state.scriptVersions = state.scriptVersions.map((v) => ({
            ...v,
            isApproved: v.id === vId,
          }));
          return state.scriptVersions.find((v) => v.id === vId) ?? state.scriptVersions[0];
        }
        case "script_diff_versions":
          return {
            versionA: 1,
            versionB: 2,
            durationDeltaSecs: 13,
            items: [
              {
                sceneNumber: 1,
                status: "modified",
                summaryA: "青云山门石阶（初版）",
                summaryB: "青云山门石阶（新增旁白与剑心台词）",
              },
              {
                sceneNumber: 2,
                status: "added",
                summaryA: "",
                summaryB: "青云大殿侧廊（断剑伏笔场景）",
              },
            ],
          };
        case "review_target_get":
          return { id: "script-v2", versionNumber: 2, isApproved: true };
        case "review_issues_list":
          return state.reviewIssues;
        case "review_run_episode":
          return { scriptVersionId: "script-v2", versionNumber: 2, skippedReason: null, issues: state.reviewIssues };
        case "review_issue_update_status": {
          const issId = String(args.issueId);
          const st = String(args.status);
          state.reviewIssues = state.reviewIssues.map((i) =>
            i.id === issId ? { ...i, status: st } : i
          );
          return null;
        }
        case "export_generate": {
          const req = args.request as { format: string; scope: string };
          return {
            outputPath: `D:\\ManjuStudio\\Projects\\11111111\\exports\\青云问道_${req.scope}.${req.format}`,
            format: req.format,
            scope: req.scope,
            bytesWritten: 28416,
            itemCount: 2,
          };
        }
        case "project_backup":
          return {
            backupPath: "D:\\ManjuStudio\\Projects\\11111111\\backups\\backup_20261216.zip",
            bytesWritten: 184320,
            fileCount: 4,
            createdAt: now,
          };
        case "project_restore": {
          const restored = {
            ...state.projects[0],
            id: "44444444-4444-4444-8444-444444444444",
            name: "青云问道·恢复副本",
          };
          state.projects.unshift(restored);
          return restored;
        }
        default:
          throw {
            code: "MOCK_UNHANDLED_COMMAND",
            message: `Unhandled mock IPC command: ${cmd}`,
            retryable: false,
            details: null,
          };
      }
    }

    const win = window as unknown as Record<string, unknown>;
    win.__TAURI_INTERNALS__ = {
      invoke: mockInvoke,
      transformCallback: (fn: (payload: unknown) => void) => {
        const id = nextCbId++;
        callbacks.set(id, fn);
        return id;
      },
      unregisterCallback: (id: number) => {
        callbacks.delete(id);
      },
      convertFileSrc: (filePath: string) => filePath,
      metadata: {
        currentWindow: { label: "main" },
        currentWebview: { label: "main", windowLabel: "main" },
      },
    };
  }, options);
}
