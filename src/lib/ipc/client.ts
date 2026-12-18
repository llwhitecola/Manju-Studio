import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { z } from "zod";
import {
  AdaptationPlanDtoSchema,
  AiRunRawOutputDtoSchema,
  AnalysisDashboardDtoSchema,
  AnalysisDispatchPlanSchema,
  AppBootstrapInfoSchema,
  AppErrorDtoSchema,
  BackupResultDtoSchema,
  BookAnalysisDtoSchema,
  ChapterAnalysisDetailDtoSchema,
  ChapterSegmentsPageSchema,
  ChapterSummaryDtoSchema,
  CharacterDtoSchema,
  CharacterVisualAssetDtoSchema,
  CharacterVisualLookDtoSchema,
  CharacterVisualOverviewItemSchema,
  CharacterVisualProfileDtoSchema,
  CharacterVisualRevisionDtoSchema,
  CreateProjectInputSchema,
  DurationReportSchema,
  EpisodeOutlineDtoSchema,
  EvidenceItemDtoSchema,
  ExportResultDtoSchema,
  FactionDtoSchema,
  ForeshadowingDtoSchema,
  ImportPreviewResultSchema,
  JobStepDtoSchema,
  JobSummarySchema,
  ModelInfoSchema,
  ModelProfileDetailSchema,
  ModelProfileSummarySchema,
  PrivacyModeSchema,
  ProjectDetailSchema,
  ProjectSummarySchema,
  ProviderHealthSchema,
  RelationshipDtoSchema,
  ReviewIssueDtoSchema,
  ReviewResultDtoSchema,
  ReviewTargetDtoSchema,
  ScriptDiffDtoSchema,
  ScriptVersionDtoSchema,
  SearchHitDtoSchema,
  SeasonDtoSchema,
  SourceDocumentSummarySchema,
  TaskRouteDtoSchema,
  TimelineEventDtoSchema,
  UpdateProjectInputSchema,
  VisualExportResultDtoSchema,
  WorldRuleDtoSchema,
  type AdaptationPlanDto,
  type AiRunRawOutputDto,
  type AiTaskType,
  type AnalysisDashboardDto,
  type AppBootstrapInfo,
  type AppErrorDto,
  type ApprovalStatus,
  type BackupResultDto,
  type BookAnalysisDto,
  type ChapterAnalysisDetailDto,
  type ChapterSegmentsPage,
  type ChapterSummaryDto,
  type CharacterDto,
  type CharacterVisualAssetDto,
  type CharacterVisualLookDto,
  type CharacterVisualOverviewItem,
  type CharacterVisualProfileDto,
  type CharacterVisualRevisionDto,
  type CreateProjectInput,
  type DurationReport,
  type EpisodeOutlineDto,
  type EvidenceItemDto,
  type ExportFormat,
  type ExportResultDto,
  type VisualExportResultDto,
  type VisualLockedSections,
  type ExportScope,
  type FactionDto,
  type ForeshadowingDto,
  type ImportPreviewResult,
  type ImportProgressEvent,
  type JobStepDto,
  type JobSummary,
  type ModelInfo,
  type ModelProfileDetail,
  type ModelProfileSummary,
  type PrivacyMode,
  type ProjectDetail,
  type ProjectStatus,
  type ProjectSummary,
  type ProviderHealth,
  type ProviderType,
  type RelationshipDto,
  type ReviewIssueDto,
  type ReviewResultDto,
  type ReviewTargetDto,
  type SceneItem,
  type ScriptContentPayload,
  type ScriptDiffDto,
  type ScriptVersionDto,
  type SearchHitDto,
  type SeasonDto,
  type SourceDocumentSummary,
  type TaskRouteDto,
  type TimelineEventDto,
  type UpdateProjectInput,
  type WorldRuleDto,
} from "./types";

export class IpcError extends Error {
  public readonly code: string;
  public readonly retryable: boolean;

  constructor(dto: AppErrorDto) {
    super(dto.message);
    this.name = "IpcError";
    this.code = dto.code;
    this.retryable = dto.retryable;
  }
}

export function normalizeIpcError(err: unknown): IpcError {
  const parsed = AppErrorDtoSchema.safeParse(err);
  if (parsed.success) {
    return new IpcError(parsed.data);
  }
  if (err instanceof Error) {
    return new IpcError({
      code: "IPC_UNKNOWN_ERROR",
      message: err.message,
      retryable: false,
    });
  }
  return new IpcError({
    code: "IPC_UNKNOWN_ERROR",
    message: typeof err === "string" ? err : "发生未知 IPC 错误",
    retryable: false,
  });
}

async function callCommand<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  schema: z.ZodType<T>
): Promise<T> {
  try {
    const raw = await invoke(command, args);
    return schema.parse(raw);
  } catch (err) {
    throw normalizeIpcError(err);
  }
}

async function confirmAnalysisDispatch(
  projectId: string,
  chapterIds: string[] | null,
  jobId: string | null
): Promise<string | null> {
  const plan = await callCommand(
    "analysis_dispatch_preview",
    { projectId, chapterIds, jobId },
    AnalysisDispatchPlanSchema
  );
  if (!plan.requiresConfirmation) return plan.confirmationKey;
  const chapterNames = plan.chapters.length <= 8
    ? plan.chapters.join("、")
    : `${plan.chapters[0]} 至 ${plan.chapters.at(-1)}范围内本次待处理的章节`;
  const approved = window.confirm([
    "允许将原著发送给远程模型？",
    `任务：逐章摘要与实体提取\n模型：${plan.modelName}（配置 v${plan.configRevision}）`,
    `接收方：${plan.destination}`,
    `发送范围：原著 v${plan.documentVersion} 的 ${plan.chapters.length} 章，约 ${plan.wordCount.toLocaleString()} 字。\n${chapterNames}\n发送这些章节的标题和原著正文。`,
  ].join("\n\n"));
  return approved ? plan.confirmationKey : null;
}

async function continueAnalysisJob(
  command: "job_resume" | "job_retry",
  projectId: string,
  jobId: string
): Promise<JobSummary | null> {
  const confirmationKey = await confirmAnalysisDispatch(projectId, null, jobId);
  if (confirmationKey === null) return null;
  return callCommand(command, { projectId, jobId, confirmationKey }, JobSummarySchema);
}

export const ipc = {
  appBootstrap: (): Promise<AppBootstrapInfo> =>
    callCommand("app_bootstrap", undefined, AppBootstrapInfoSchema),

  appSetOnboardingCompleted: (completed: boolean): Promise<boolean> =>
    callCommand("app_set_onboarding_completed", { completed }, z.boolean()),

  privacyPolicyGet: (): Promise<PrivacyMode> =>
    callCommand("privacy_policy_get", undefined, PrivacyModeSchema),

  privacyPolicyUpdate: (mode: PrivacyMode): Promise<PrivacyMode> =>
    callCommand("privacy_policy_update", { mode }, PrivacyModeSchema),

  modelProfileList: (): Promise<ModelProfileSummary[]> =>
    callCommand("model_profile_list", undefined, z.array(ModelProfileSummarySchema)),

  modelProfileListDetail: (): Promise<ModelProfileDetail[]> =>
    callCommand("model_profile_list_detail", undefined, z.array(ModelProfileDetailSchema)),

  modelProfileUpsert: (input: {
    id?: string | null;
    name: string;
    providerType: ProviderType;
    baseUrl: string;
    apiPath?: string | null;
    modelName: string;
    apiKey?: string | null;
    clearApiKey?: boolean;
    contextLength: number;
    maxOutputTokens: number;
    temperature: number;
    timeoutSecs: number;
    maxConcurrency: number;
    isDefault: boolean;
    enabled: boolean;
  }): Promise<ModelProfileDetail> =>
    callCommand("model_profile_upsert", { input }, ModelProfileDetailSchema),

  modelProfileDelete: async (id: string): Promise<void> => {
    try {
      await invoke("model_profile_delete", { id });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  modelProfileTest: (id: string): Promise<ProviderHealth> =>
    callCommand("model_profile_test", { id }, ProviderHealthSchema),

  modelProfileListRemoteModels: (id: string): Promise<ModelInfo[]> =>
    callCommand("model_profile_list_remote_models", { id }, z.array(ModelInfoSchema)),

  taskRouteGetAll: (): Promise<TaskRouteDto[]> =>
    callCommand("task_route_get_all", undefined, z.array(TaskRouteDtoSchema)),

  taskRouteUpdate: (
    taskType: AiTaskType,
    modelProfileId: string | null
  ): Promise<TaskRouteDto[]> =>
    callCommand(
      "task_route_update",
      { taskType, modelProfileId },
      z.array(TaskRouteDtoSchema)
    ),

  projectList: (query?: { search?: string; status?: ProjectStatus }): Promise<ProjectSummary[]> =>
    callCommand("project_list", { query: query ?? null }, z.array(ProjectSummarySchema)),

  projectCreate: (input: CreateProjectInput): Promise<ProjectDetail> => {
    const parsed = CreateProjectInputSchema.safeParse(input);
    if (!parsed.success) {
      return Promise.reject(
        new IpcError({
          code: "VALIDATION_ERROR",
          message: parsed.error.issues[0]?.message ?? "项目参数校验失败",
          retryable: false,
        })
      );
    }
    return callCommand("project_create", { input: parsed.data }, ProjectDetailSchema);
  },

  projectGet: (id: string): Promise<ProjectDetail> =>
    callCommand("project_get", { id }, ProjectDetailSchema),

  projectUpdate: (input: UpdateProjectInput): Promise<ProjectDetail> => {
    const parsed = UpdateProjectInputSchema.safeParse(input);
    if (!parsed.success) {
      return Promise.reject(
        new IpcError({
          code: "VALIDATION_ERROR",
          message: parsed.error.issues[0]?.message ?? "项目更新参数校验失败",
          retryable: false,
        })
      );
    }
    return callCommand("project_update", { input: parsed.data }, ProjectDetailSchema);
  },

  projectArchive: (id: string, archived: boolean): Promise<ProjectDetail> =>
    callCommand("project_archive", { id, archived }, ProjectDetailSchema),

  projectDuplicate: (id: string, newName?: string): Promise<ProjectDetail> =>
    callCommand("project_duplicate", { id, newName: newName ?? null }, ProjectDetailSchema),

  projectDelete: async (id: string, confirmName: string): Promise<void> => {
    try {
      await invoke("project_delete", { input: { id, confirmName } });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  jobList: (projectId: string): Promise<JobSummary[]> =>
    callCommand("job_list", { projectId }, z.array(JobSummarySchema)),

  novelImportPreview: (
    request: {
      projectId: string;
      filePath: string;
      encodingOverride?: string | null;
      customChapterRegex?: string | null;
    },
    onProgress?: (evt: ImportProgressEvent) => void
  ): Promise<ImportPreviewResult> => {
    const channel = new Channel<ImportProgressEvent>();
    channel.onmessage = (evt) => onProgress?.(evt);
    return callCommand(
      "novel_import_preview",
      { request, onProgress: channel },
      ImportPreviewResultSchema
    );
  },

  novelImportCommit: (
    request: {
      projectId: string;
      previewId: string;
      chapterOverrides?: Array<{
        chapterNumber: number;
        title: string;
        volumeTitle: string | null;
        isIgnored: boolean;
      }>;
    },
    onProgress?: (evt: ImportProgressEvent) => void
  ): Promise<SourceDocumentSummary> => {
    const channel = new Channel<ImportProgressEvent>();
    channel.onmessage = (evt) => onProgress?.(evt);
    return callCommand(
      "novel_import_commit",
      { request, onProgress: channel },
      SourceDocumentSummarySchema
    );
  },

  novelImportCancel: (projectId: string): Promise<boolean> =>
    callCommand("novel_import_cancel", { projectId }, z.boolean()),

  sourceDocumentList: (projectId: string): Promise<SourceDocumentSummary[]> =>
    callCommand("source_document_list", { projectId }, z.array(SourceDocumentSummarySchema)),

  chapterList: (projectId: string, documentId?: string): Promise<ChapterSummaryDto[]> =>
    callCommand(
      "chapter_list",
      { projectId, documentId: documentId ?? null },
      z.array(ChapterSummaryDtoSchema)
    ),

  chapterGetSegments: (
    projectId: string,
    chapterId: string,
    offset = 0,
    limit = 100
  ): Promise<ChapterSegmentsPage> =>
    callCommand(
      "chapter_get_segments",
      { projectId, chapterId, offset, limit },
      ChapterSegmentsPageSchema
    ),

  chapterRename: (
    projectId: string,
    chapterId: string,
    title: string,
    volumeTitle?: string | null
  ): Promise<ChapterSummaryDto> =>
    callCommand(
      "chapter_rename",
      { projectId, chapterId, title, volumeTitle: volumeTitle ?? null },
      ChapterSummaryDtoSchema
    ),

  chapterToggleIgnore: (
    projectId: string,
    chapterId: string,
    isIgnored: boolean
  ): Promise<ChapterSummaryDto> =>
    callCommand(
      "chapter_toggle_ignore",
      { projectId, chapterId, isIgnored },
      ChapterSummaryDtoSchema
    ),

  chapterCreate: (input: {
    projectId: string;
    documentId: string;
    afterChapterNumber?: number | null;
    title: string;
    volumeTitle?: string | null;
    content: string;
  }): Promise<ChapterSummaryDto> =>
    callCommand("chapter_create", { input }, ChapterSummaryDtoSchema),

  chapterSplit: (input: {
    projectId: string;
    chapterId: string;
    splitSegmentIndex: number;
    newTitle: string;
  }): Promise<ChapterSummaryDto> =>
    callCommand("chapter_split", { input }, ChapterSummaryDtoSchema),

  chapterMerge: (input: {
    projectId: string;
    firstChapterId: string;
    secondChapterId: string;
    mergedTitle?: string | null;
  }): Promise<ChapterSummaryDto> =>
    callCommand("chapter_merge", { input }, ChapterSummaryDtoSchema),

  chapterReorder: (
    projectId: string,
    documentId: string,
    orderedChapterIds: string[]
  ): Promise<ChapterSummaryDto[]> =>
    callCommand(
      "chapter_reorder",
      { projectId, documentId, orderedChapterIds },
      z.array(ChapterSummaryDtoSchema)
    ),

  novelSearch: (
    projectId: string,
    query: string,
    chapterId?: string | null,
    limit = 50
  ): Promise<SearchHitDto[]> =>
    callCommand(
      "novel_search",
      { projectId, query, chapterId: chapterId ?? null, limit },
      z.array(SearchHitDtoSchema)
    ),

  analysisDashboardGet: (projectId: string): Promise<AnalysisDashboardDto> =>
    callCommand("analysis_dashboard_get", { projectId }, AnalysisDashboardDtoSchema),

  analysisStart: async (
    projectId: string,
    chapterIds?: string[] | null,
    forceRerun = false
  ): Promise<JobSummary | null> => {
    const confirmationKey = await confirmAnalysisDispatch(projectId, chapterIds ?? null, null);
    if (confirmationKey === null) return null;
    return callCommand(
      "analysis_start",
      { projectId, chapterIds: chapterIds ?? null, forceRerun, confirmationKey },
      JobSummarySchema
    );
  },

  jobResume: (projectId: string, jobId: string): Promise<JobSummary | null> =>
    continueAnalysisJob("job_resume", projectId, jobId),

  jobPause: (projectId: string, jobId: string): Promise<JobSummary> =>
    callCommand("job_pause", { projectId, jobId }, JobSummarySchema),

  jobCancel: (projectId: string, jobId: string): Promise<JobSummary> =>
    callCommand("job_cancel", { projectId, jobId }, JobSummarySchema),

  jobRetry: (projectId: string, jobId: string): Promise<JobSummary | null> =>
    continueAnalysisJob("job_retry", projectId, jobId),

  onAnalysisExecutionError: (projectId: string, onError: (message: string) => void): Promise<UnlistenFn> =>
    listen<[string, AppErrorDto]>("job:execution_error", ({ payload }) => {
      if (payload[0] === projectId) onError(normalizeIpcError(payload[1]).message);
    }),

  jobResolveUnknownStep: (
    projectId: string,
    jobId: string,
    stepId: string,
    action: "retry" | "skip"
  ): Promise<JobSummary> =>
    callCommand(
      "job_resolve_unknown_step",
      { projectId, jobId, stepId, action },
      JobSummarySchema
    ),

  jobResolveAllUnknownSteps: (
    projectId: string,
    jobId: string | null,
    action: "retry" | "skip"
  ): Promise<number> =>
    callCommand(
      "job_resolve_all_unknown_steps",
      { projectId, jobId, action },
      z.number()
    ),

  jobDeleteFinished: (projectId: string, jobId: string | null): Promise<number> =>
    callCommand("job_delete_finished", { projectId, jobId }, z.number()),

  jobStepsList: (projectId: string, jobId: string): Promise<JobStepDto[]> =>
    callCommand("job_steps_list", { projectId, jobId }, z.array(JobStepDtoSchema)),

  analysisChapterDetail: (
    projectId: string,
    chapterId: string
  ): Promise<ChapterAnalysisDetailDto | null> =>
    callCommand(
      "analysis_chapter_detail",
      { projectId, chapterId },
      ChapterAnalysisDetailDtoSchema.nullable()
    ),

  analysisCrossChapterMerge: (projectId: string): Promise<number> =>
    callCommand("analysis_cross_chapter_merge", { projectId }, z.number()),

  analysisBookSynthesize: (projectId: string): Promise<BookAnalysisDto> =>
    callCommand("analysis_book_synthesize", { projectId }, BookAnalysisDtoSchema),

  analysisBookGet: (projectId: string): Promise<BookAnalysisDto | null> =>
    callCommand("analysis_book_get", { projectId }, BookAnalysisDtoSchema.nullable()),

  aiRunsList: (projectId: string, limit = 20): Promise<AiRunRawOutputDto[]> =>
    callCommand("ai_runs_list", { projectId, limit }, z.array(AiRunRawOutputDtoSchema)),

  bibleCharactersList: (projectId: string): Promise<CharacterDto[]> =>
    callCommand("bible_characters_list", { projectId }, z.array(CharacterDtoSchema)),

  bibleCharacterUpsert: (input: {
    projectId: string;
    id?: string | null;
    name: string;
    aliases?: string[];
    gender?: string | null;
    age?: string | null;
    identity?: string | null;
    description?: string;
    personality?: string;
    background?: string;
    abilities?: string;
    motivation?: string;
    goal?: string;
    growthArc?: string;
    appearance?: string;
    currentStatus?: string;
    approvalStatus?: ApprovalStatus;
  }): Promise<CharacterDto> =>
    callCommand("bible_character_upsert", { input }, CharacterDtoSchema),

  bibleRelationshipsList: (projectId: string): Promise<RelationshipDto[]> =>
    callCommand("bible_relationships_list", { projectId }, z.array(RelationshipDtoSchema)),

  bibleRelationshipUpsert: (input: {
    projectId: string;
    id?: string | null;
    sourceCharacterId: string;
    targetCharacterId: string;
    relationshipType: string;
    description?: string;
    validFromChapter?: number | null;
    validToChapter?: number | null;
    approvalStatus?: ApprovalStatus;
  }): Promise<RelationshipDto> =>
    callCommand("bible_relationship_upsert", { input }, RelationshipDtoSchema),

  bibleWorldRulesList: (projectId: string): Promise<WorldRuleDto[]> =>
    callCommand("bible_world_rules_list", { projectId }, z.array(WorldRuleDtoSchema)),

  bibleWorldRuleUpsert: (input: {
    projectId: string;
    id?: string | null;
    category: string;
    title: string;
    description?: string;
    scope?: string;
    limitations?: string;
    approvalStatus?: ApprovalStatus;
  }): Promise<WorldRuleDto> =>
    callCommand("bible_world_rule_upsert", { input }, WorldRuleDtoSchema),

  bibleFactionsList: (projectId: string): Promise<FactionDto[]> =>
    callCommand("bible_factions_list", { projectId }, z.array(FactionDtoSchema)),

  bibleFactionUpsert: (input: {
    projectId: string;
    id?: string | null;
    name: string;
    description?: string;
    approvalStatus?: ApprovalStatus;
  }): Promise<FactionDto> =>
    callCommand("bible_faction_upsert", { input }, FactionDtoSchema),

  bibleTimelineList: (projectId: string): Promise<TimelineEventDto[]> =>
    callCommand("bible_timeline_list", { projectId }, z.array(TimelineEventDtoSchema)),

  bibleTimelineUpsert: (input: {
    projectId: string;
    id?: string | null;
    title: string;
    description?: string;
    storyTime?: string | null;
    narrativeOrder: number;
    isTimeUncertain?: boolean;
    approvalStatus?: ApprovalStatus;
  }): Promise<TimelineEventDto> =>
    callCommand("bible_timeline_upsert", { input }, TimelineEventDtoSchema),

  bibleForeshadowingList: (projectId: string): Promise<ForeshadowingDto[]> =>
    callCommand("bible_foreshadowing_list", { projectId }, z.array(ForeshadowingDtoSchema)),

  bibleForeshadowingUpsert: (input: {
    projectId: string;
    id?: string | null;
    title: string;
    description?: string;
    firstChapterId?: string | null;
    payoffChapterId?: string | null;
    status?: string;
    approvalStatus?: ApprovalStatus;
  }): Promise<ForeshadowingDto> =>
    callCommand("bible_foreshadowing_upsert", { input }, ForeshadowingDtoSchema),

  bibleEntitySetApproval: async (
    projectId: string,
    entityType: string,
    entityId: string,
    status: ApprovalStatus
  ): Promise<void> => {
    try {
      await invoke("bible_entity_set_approval", { projectId, entityType, entityId, status });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  bibleEntityDelete: async (
    projectId: string,
    entityType: string,
    entityId: string
  ): Promise<void> => {
    try {
      await invoke("bible_entity_delete", { projectId, entityType, entityId });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  biblePurgeRejected: (projectId: string, entityType?: string | null): Promise<number> =>
    callCommand(
      "bible_purge_rejected",
      { projectId, entityType: entityType ?? null },
      z.number()
    ),

  bibleEvidenceList: (
    projectId: string,
    targetType: string,
    targetId: string
  ): Promise<EvidenceItemDto[]> =>
    callCommand(
      "bible_evidence_list",
      { projectId, targetType, targetId },
      z.array(EvidenceItemDtoSchema)
    ),

  onJobStatusChanged: (handler: (jobId: string) => void): Promise<UnlistenFn> =>
    listen<string>("job:status_changed", (event) => {
      handler(event.payload);
    }),

  adaptationPlanGenerate: (input: {
    projectId: string;
    adaptationMode: string;
    targetEpisodeCount: number;
    targetEpisodeDuration: number;
    pacing?: string | null;
    subplotRatio?: string | null;
    userInstructions?: string | null;
  }): Promise<AdaptationPlanDto> =>
    callCommand("adaptation_plan_generate", { input }, AdaptationPlanDtoSchema),

  adaptationPlanList: (projectId: string): Promise<AdaptationPlanDto[]> =>
    callCommand("adaptation_plan_list", { projectId }, z.array(AdaptationPlanDtoSchema)),

  adaptationPlanUpdate: (input: {
    projectId: string;
    id: string;
    title: string;
    summary: string;
    theme: string;
    mainConflict: string;
    protagonistGoal: string;
    mainAntagonist: string;
    mainStoryline: string;
    subplotPlan: string;
    climaxDesign: string;
    endingPlan: string;
    approvalStatus?: ApprovalStatus;
  }): Promise<AdaptationPlanDto> =>
    callCommand("adaptation_plan_update", { input }, AdaptationPlanDtoSchema),

  seasonList: (projectId: string, planId?: string | null): Promise<SeasonDto[]> =>
    callCommand("season_list", { projectId, planId: planId ?? null }, z.array(SeasonDtoSchema)),

  seasonUpsert: (input: {
    projectId: string;
    adaptationPlanId: string;
    id?: string | null;
    seasonNumber: number;
    title: string;
    synopsis?: string;
    coreConflict?: string;
    episodeCount: number;
    climax?: string;
    endingHook?: string;
    bridgeToNext?: string;
    approvalStatus?: ApprovalStatus;
  }): Promise<SeasonDto> => callCommand("season_upsert", { input }, SeasonDtoSchema),

  episodeOutlinesGenerate: (input: {
    projectId: string;
    seasonId: string;
    episodeCount: number;
    targetEpisodeDuration: number;
    userInstructions?: string | null;
  }): Promise<EpisodeOutlineDto[]> =>
    callCommand("episode_outlines_generate", { input }, z.array(EpisodeOutlineDtoSchema)),

  episodeList: (projectId: string, seasonId: string): Promise<EpisodeOutlineDto[]> =>
    callCommand("episode_list", { projectId, seasonId }, z.array(EpisodeOutlineDtoSchema)),

  episodeUpsert: (input: {
    projectId: string;
    seasonId: string;
    id?: string | null;
    episodeNumber: number;
    title: string;
    synopsis?: string;
    coreConflict?: string;
    climax?: string;
    endingHook?: string;
    nextEpisodeImpact?: string;
    estimatedDuration: number;
    status?: string;
  }): Promise<EpisodeOutlineDto> =>
    callCommand("episode_upsert", { input }, EpisodeOutlineDtoSchema),

  episodeReorder: (
    projectId: string,
    seasonId: string,
    orderedEpisodeIds: string[]
  ): Promise<EpisodeOutlineDto[]> =>
    callCommand(
      "episode_reorder",
      { projectId, seasonId, orderedEpisodeIds },
      z.array(EpisodeOutlineDtoSchema)
    ),

  scriptGenerateEpisode: (input: {
    projectId: string;
    episodeId: string;
    userInstructions?: string | null;
    charsPerMinute?: number | null;
  }): Promise<ScriptVersionDto> =>
    callCommand("script_generate_episode", { input }, ScriptVersionDtoSchema),

  scriptRegenerateScene: (input: {
    projectId: string;
    episodeId: string;
    baseVersionId: string;
    sceneNumber: number;
    userInstructions?: string | null;
  }): Promise<ScriptVersionDto> =>
    callCommand("script_regenerate_scene", { input }, ScriptVersionDtoSchema),

  scriptSaveDraft: (input: {
    projectId: string;
    episodeId: string;
    versionId?: string | null;
    content: ScriptContentPayload;
    revisionNote?: string | null;
    charsPerMinute?: number | null;
  }): Promise<ScriptVersionDto> =>
    callCommand("script_save_draft", { input }, ScriptVersionDtoSchema),

  scriptApproveVersion: (
    projectId: string,
    episodeId: string,
    versionId: string
  ): Promise<ScriptVersionDto> =>
    callCommand(
      "script_approve_version",
      { projectId, episodeId, versionId },
      ScriptVersionDtoSchema
    ),

  scriptVersionsList: (projectId: string, episodeId: string): Promise<ScriptVersionDto[]> =>
    callCommand("script_versions_list", { projectId, episodeId }, z.array(ScriptVersionDtoSchema)),

  scriptDiffVersions: (
    projectId: string,
    versionAId: string,
    versionBId: string
  ): Promise<ScriptDiffDto> =>
    callCommand(
      "script_diff_versions",
      { projectId, versionAId, versionBId },
      ScriptDiffDtoSchema
    ),

  scriptEstimateDuration: (
    scenes: SceneItem[],
    charsPerMinute?: number | null
  ): Promise<DurationReport> =>
    callCommand(
      "script_estimate_duration",
      { scenes, charsPerMinute: charsPerMinute ?? null },
      DurationReportSchema
    ),

  reviewRunEpisode: (input: {
    projectId: string;
    episodeId: string;
    scriptVersionId?: string | null;
  }): Promise<ReviewResultDto> =>
    callCommand("review_run_episode", { input }, ReviewResultDtoSchema),

  reviewTargetGet: (projectId: string, episodeId: string): Promise<ReviewTargetDto | null> =>
    callCommand("review_target_get", { projectId, episodeId }, ReviewTargetDtoSchema.nullable()),

  reviewIssuesList: (projectId: string, episodeId: string, scriptVersionId: string): Promise<ReviewIssueDto[]> =>
    callCommand(
      "review_issues_list",
      { projectId, episodeId, scriptVersionId },
      z.array(ReviewIssueDtoSchema)
    ),

  reviewIssueUpdateStatus: async (
    projectId: string,
    issueId: string,
    status: string
  ): Promise<void> => {
    try {
      await invoke("review_issue_update_status", { projectId, issueId, status });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  exportGenerate: (request: {
    projectId: string;
    scope: ExportScope;
    format: ExportFormat;
    seasonId?: string | null;
    episodeIds?: string[] | null;
    outputPath?: string | null;
  }): Promise<ExportResultDto> =>
    callCommand("export_generate", { request }, ExportResultDtoSchema),

  projectBackup: (projectId: string, outputPath?: string | null): Promise<BackupResultDto> =>
    callCommand(
      "project_backup",
      { projectId, outputPath: outputPath ?? null },
      BackupResultDtoSchema
    ),

  projectRestore: (
    backupZipPath: string,
    overrideName?: string | null
  ): Promise<ProjectDetail> =>
    callCommand(
      "project_restore",
      { backupZipPath, overrideName: overrideName ?? null },
      ProjectDetailSchema
    ),

  // Stage 9: Character Visual Bible IPC
  visualProfileList: (projectId: string): Promise<CharacterVisualOverviewItem[]> =>
    callCommand(
      "visual_profile_list",
      { projectId },
      z.array(CharacterVisualOverviewItemSchema)
    ),

  visualProfileGet: (
    projectId: string,
    characterId: string
  ): Promise<CharacterVisualProfileDto | null> =>
    callCommand(
      "visual_profile_get",
      { projectId, characterId },
      CharacterVisualProfileDtoSchema.nullable()
    ),

  visualProfileUpsert: (input: Record<string, unknown>): Promise<CharacterVisualProfileDto> =>
    callCommand("visual_profile_upsert", { input }, CharacterVisualProfileDtoSchema),

  visualProfileDelete: async (projectId: string, characterId: string): Promise<void> => {
    try {
      await invoke("visual_profile_delete", { projectId, characterId });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  visualProfileApprove: (
    projectId: string,
    characterId: string,
    status: string
  ): Promise<CharacterVisualProfileDto> =>
    callCommand(
      "visual_profile_approve",
      { projectId, characterId, status },
      CharacterVisualProfileDtoSchema
    ),

  visualProfileSetLock: (
    projectId: string,
    characterId: string,
    locked: boolean,
    sections?: VisualLockedSections | null
  ): Promise<CharacterVisualProfileDto> =>
    callCommand(
      "visual_profile_set_lock",
      { projectId, characterId, locked, sections: sections ?? null },
      CharacterVisualProfileDtoSchema
    ),

  visualLookList: (
    projectId: string,
    characterId: string
  ): Promise<CharacterVisualLookDto[]> =>
    callCommand(
      "visual_look_list",
      { projectId, characterId },
      z.array(CharacterVisualLookDtoSchema)
    ),

  visualLookUpsert: (input: Record<string, unknown>): Promise<CharacterVisualLookDto> =>
    callCommand("visual_look_upsert", { input }, CharacterVisualLookDtoSchema),

  visualLookDelete: async (projectId: string, lookId: string): Promise<void> => {
    try {
      await invoke("visual_look_delete", { projectId, lookId });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  visualLookApprove: (
    projectId: string,
    lookId: string,
    status: string
  ): Promise<CharacterVisualLookDto> =>
    callCommand(
      "visual_look_approve",
      { projectId, lookId, status },
      CharacterVisualLookDtoSchema
    ),

  visualLookSetLock: (
    projectId: string,
    lookId: string,
    locked: boolean
  ): Promise<CharacterVisualLookDto> =>
    callCommand(
      "visual_look_set_lock",
      { projectId, lookId, locked },
      CharacterVisualLookDtoSchema
    ),

  visualAssetImport: (input: {
    projectId: string;
    characterId: string;
    lookId?: string | null;
    sourceFilePath: string;
    assetType: string;
    description?: string;
    tags?: string[];
  }): Promise<CharacterVisualAssetDto> =>
    callCommand("visual_asset_import", { input }, CharacterVisualAssetDtoSchema),

  visualAssetList: (
    projectId: string,
    characterId: string,
    lookId?: string | null
  ): Promise<CharacterVisualAssetDto[]> =>
    callCommand(
      "visual_asset_list",
      { projectId, characterId, lookId: lookId ?? null },
      z.array(CharacterVisualAssetDtoSchema)
    ),

  visualAssetUpdate: (input: {
    projectId: string;
    assetId: string;
    lookId?: string | null;
    clearLookId?: boolean;
    assetType?: string | null;
    fileName?: string | null;
    description?: string | null;
    tags?: string[] | null;
    sortOrder?: number | null;
    isLocked?: boolean | null;
  }): Promise<CharacterVisualAssetDto> =>
    callCommand("visual_asset_update", { input }, CharacterVisualAssetDtoSchema),

  visualAssetDelete: async (projectId: string, assetId: string): Promise<void> => {
    try {
      await invoke("visual_asset_delete", { projectId, assetId });
    } catch (err) {
      throw normalizeIpcError(err);
    }
  },

  visualAssetReadDataUrl: (projectId: string, assetId: string): Promise<string> =>
    callCommand("visual_asset_read_data_url", { projectId, assetId }, z.string()),

  visualRevisionList: (
    projectId: string,
    characterId: string
  ): Promise<CharacterVisualRevisionDto[]> =>
    callCommand(
      "visual_revision_list",
      { projectId, characterId },
      z.array(CharacterVisualRevisionDtoSchema)
    ),

  visualRevisionRestore: (
    projectId: string,
    revisionId: string
  ): Promise<CharacterVisualProfileDto> =>
    callCommand(
      "visual_revision_restore",
      { projectId, revisionId },
      CharacterVisualProfileDtoSchema
    ),

  visualPromptCompose: (
    projectId: string,
    characterId: string,
    lookId?: string | null
  ): Promise<string> =>
    callCommand(
      "visual_prompt_compose",
      { projectId, characterId, lookId: lookId ?? null },
      z.string()
    ),

  visualPackExport: (request: {
    projectId: string;
    characterIds?: string[] | null;
    format: "json" | "markdown" | "txt" | "zip";
    includeAssets?: boolean;
    outputPath?: string | null;
  }): Promise<VisualExportResultDto> =>
    callCommand("visual_pack_export", { request }, VisualExportResultDtoSchema),

  visualProfileAiExtract: (
    projectId: string,
    characterId: string
  ): Promise<CharacterVisualProfileDto> =>
    callCommand(
      "visual_profile_ai_extract",
      { projectId, characterId },
      CharacterVisualProfileDtoSchema
    ),

  onProjectChanged: (handler: (payload: { action: string; projectId: string }) => void): Promise<UnlistenFn> =>
    listen<{ action: string; projectId: string }>("project:changed", (event) => {
      handler(event.payload);
    }),
};
