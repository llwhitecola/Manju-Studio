import { z } from "zod";

export const ProjectStatusSchema = z.enum(["active", "archived"]);
export type ProjectStatus = z.infer<typeof ProjectStatusSchema>;

export const FidelityLevelSchema = z.enum(["faithful", "balanced", "creative"]);
export type FidelityLevel = z.infer<typeof FidelityLevelSchema>;

export const PrivacyModeSchema = z.enum(["local_only", "hybrid", "cloud_first"]);
export type PrivacyMode = z.infer<typeof PrivacyModeSchema>;

export const AppErrorDtoSchema = z.object({
  code: z.string(),
  message: z.string(),
  retryable: z.boolean(),
  details: z.unknown().nullable().optional(),
});
export type AppErrorDto = z.infer<typeof AppErrorDtoSchema>;

export const ProjectSummarySchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string(),
  sourceTitle: z.string(),
  rootPath: z.string(),
  adaptationType: z.string(),
  targetEpisodeDuration: z.number(),
  fidelityLevel: FidelityLevelSchema,
  status: ProjectStatusSchema,
  lastOpenedAt: z.string().nullable(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type ProjectSummary = z.infer<typeof ProjectSummarySchema>;

export const ProjectDirectoryHealthSchema = z.object({
  rootExists: z.boolean(),
  projectDbExists: z.boolean(),
  existingSubdirs: z.array(z.string()),
  missingSubdirs: z.array(z.string()),
});

export const ProjectDetailSchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string(),
  coverPath: z.string().nullable(),
  sourceTitle: z.string(),
  rootPath: z.string(),
  adaptationType: z.string(),
  targetEpisodeDuration: z.number(),
  minEpisodeDuration: z.number(),
  maxEpisodeDuration: z.number(),
  fidelityLevel: FidelityLevelSchema,
  narrativeStyle: z.string(),
  pacing: z.string(),
  language: z.string(),
  status: ProjectStatusSchema,
  createdAt: z.string(),
  updatedAt: z.string(),
  directoryHealth: ProjectDirectoryHealthSchema,
  chapterCount: z.number(),
  characterCount: z.number(),
  episodeCount: z.number(),
  jobCount: z.number(),
});
export type ProjectDetail = z.infer<typeof ProjectDetailSchema>;

export const CreateProjectInputSchema = z.object({
  name: z.string().trim().min(1, "项目名称不能为空").max(120, "项目名称不能超过 120 字符"),
  description: z.string().max(2000).default(""),
  sourceTitle: z.string().max(200).default(""),
  adaptationType: z.string().max(100).optional(),
  targetEpisodeDuration: z.number().int().min(60, "目标时长需在 60～180 秒之间").max(180, "目标时长需在 60～180 秒之间").optional(),
  fidelityLevel: FidelityLevelSchema.optional(),
  narrativeStyle: z.string().max(100).optional(),
  pacing: z.string().max(100).optional(),
});
export type CreateProjectInput = z.input<typeof CreateProjectInputSchema>;

export const UpdateProjectInputSchema = z.object({
  id: z.string().uuid(),
  name: z.string().trim().min(1).max(120).optional(),
  description: z.string().max(2000).optional(),
  sourceTitle: z.string().max(200).optional(),
  adaptationType: z.string().max(100).optional(),
  targetEpisodeDuration: z.number().int().min(60).max(180).optional(),
  minEpisodeDuration: z.number().int().min(30).max(180).optional(),
  maxEpisodeDuration: z.number().int().min(60).max(300).optional(),
  fidelityLevel: FidelityLevelSchema.optional(),
  narrativeStyle: z.string().max(100).optional(),
  pacing: z.string().max(100).optional(),
});
export type UpdateProjectInput = z.infer<typeof UpdateProjectInputSchema>;

export const ModelProfileSummarySchema = z.object({
  id: z.string(),
  name: z.string(),
  providerType: z.string(),
  baseUrl: z.string(),
  modelName: z.string(),
  isLocal: z.boolean(),
  isDefault: z.boolean(),
  enabled: z.boolean(),
  hasApiKey: z.boolean(),
});
export type ModelProfileSummary = z.infer<typeof ModelProfileSummarySchema>;

export const AnalysisDispatchPlanSchema = z.object({
  confirmationKey: z.string(),
  requiresConfirmation: z.boolean(),
  modelName: z.string(),
  destination: z.string(),
  configRevision: z.number(),
  documentVersion: z.number(),
  chapters: z.array(z.string()),
  wordCount: z.number(),
});
export type AnalysisDispatchPlan = z.infer<typeof AnalysisDispatchPlanSchema>;

export const JobSummarySchema = z.object({
  id: z.string(),
  projectId: z.string(),
  taskType: z.string(),
  status: z.string(),
  progress: z.number(),
  currentStep: z.string().nullable(),
  lastError: z.string().nullable(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type JobSummary = z.infer<typeof JobSummarySchema>;

export const AppBootstrapInfoSchema = z.object({
  appVersion: z.string(),
  dataRoot: z.string(),
  appDbPath: z.string(),
  logsDir: z.string(),
  privacyMode: PrivacyModeSchema,
  fts5TrigramReady: z.boolean(),
  activeProjectCount: z.number(),
  archivedProjectCount: z.number(),
  modelProfileCount: z.number(),
  onboardingCompleted: z.boolean(),
});
export type AppBootstrapInfo = z.infer<typeof AppBootstrapInfoSchema>;

export const FIDELITY_LABELS: Record<FidelityLevel, string> = {
  faithful: "高度还原原著",
  balanced: "保留主线合理删减",
  creative: "较大幅度影视化改编",
};

export const PRIVACY_LABELS: Record<PrivacyMode, string> = {
  local_only: "纯本地模式（禁止外发）",
  hybrid: "混合模式（按任务路由）",
  cloud_first: "云端优先模式",
};

export const SourceFileTypeSchema = z.enum(["txt", "epub", "docx"]);
export type SourceFileType = z.infer<typeof SourceFileTypeSchema>;

export const PreviewChapterDtoSchema = z.object({
  chapterNumber: z.number(),
  volumeNumber: z.number().nullable(),
  volumeTitle: z.string().nullable(),
  title: z.string(),
  wordCount: z.number(),
  startOffset: z.number(),
  endOffset: z.number(),
  confidence: z.number(),
  isIgnored: z.boolean(),
  excerpt: z.string(),
});
export type PreviewChapterDto = z.infer<typeof PreviewChapterDtoSchema>;

export const ImportPreviewResultSchema = z.object({
  previewId: z.string(),
  fileName: z.string(),
  fileType: SourceFileTypeSchema,
  detectedEncoding: z.string(),
  totalCharacters: z.number(),
  warnings: z.array(z.string()),
  chapters: z.array(PreviewChapterDtoSchema),
});
export type ImportPreviewResult = z.infer<typeof ImportPreviewResultSchema>;

export const ImportProgressEventSchema = z.object({
  stage: z.string(),
  progress: z.number(),
  message: z.string(),
});
export type ImportProgressEvent = z.infer<typeof ImportProgressEventSchema>;

export const SourceDocumentSummarySchema = z.object({
  id: z.string(),
  projectId: z.string(),
  fileName: z.string(),
  fileType: z.string(),
  contentHash: z.string(),
  encoding: z.string(),
  characterCount: z.number(),
  docVersion: z.number(),
  importStatus: z.string(),
  chapterCount: z.number(),
  createdAt: z.string(),
});
export type SourceDocumentSummary = z.infer<typeof SourceDocumentSummarySchema>;

export const ChapterSummaryDtoSchema = z.object({
  id: z.string(),
  documentId: z.string(),
  chapterNumber: z.number(),
  volumeNumber: z.number().nullable(),
  volumeTitle: z.string().nullable(),
  title: z.string(),
  wordCount: z.number(),
  startOffset: z.number(),
  endOffset: z.number(),
  confidence: z.number(),
  isIgnored: z.boolean(),
  analysisStatus: z.string(),
  segmentCount: z.number(),
});
export type ChapterSummaryDto = z.infer<typeof ChapterSummaryDtoSchema>;

export const SegmentDtoSchema = z.object({
  id: z.string(),
  chapterId: z.string(),
  segmentIndex: z.number(),
  content: z.string(),
  startOffset: z.number(),
  endOffset: z.number(),
});
export type SegmentDto = z.infer<typeof SegmentDtoSchema>;

export const ChapterSegmentsPageSchema = z.object({
  chapter: ChapterSummaryDtoSchema,
  totalSegments: z.number(),
  offset: z.number(),
  limit: z.number(),
  segments: z.array(SegmentDtoSchema),
});
export type ChapterSegmentsPage = z.infer<typeof ChapterSegmentsPageSchema>;

export const SearchHitDtoSchema = z.object({
  segmentId: z.string(),
  chapterId: z.string(),
  chapterNumber: z.number(),
  chapterTitle: z.string(),
  segmentIndex: z.number(),
  content: z.string(),
  matchUtf16Start: z.number(),
  matchUtf16End: z.number(),
  searchMode: z.string(),
});
export type SearchHitDto = z.infer<typeof SearchHitDtoSchema>;

export const ProviderTypeSchema = z.enum([
  "ollama",
  "lm_studio",
  "openai_compatible",
  "openai",
  "anthropic",
]);
export type ProviderType = z.infer<typeof ProviderTypeSchema>;

export const AiTaskTypeSchema = z.enum([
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
]);
export type AiTaskType = z.infer<typeof AiTaskTypeSchema>;

export const ProviderCapabilitiesSchema = z.object({
  streaming: z.boolean(),
  structuredJsonSchema: z.boolean(),
  jsonObjectMode: z.boolean(),
  listModels: z.boolean(),
  tokenUsage: z.boolean(),
  maxContextTokens: z.number().nullable().optional(),
});

export const ModelProfileDetailSchema = z.object({
  id: z.string(),
  name: z.string(),
  providerType: ProviderTypeSchema,
  baseUrl: z.string(),
  apiPath: z.string().nullable(),
  modelName: z.string(),
  isLocal: z.boolean(),
  contextLength: z.number(),
  maxOutputTokens: z.number(),
  temperature: z.number(),
  timeoutSecs: z.number(),
  maxConcurrency: z.number(),
  capabilities: ProviderCapabilitiesSchema,
  isDefault: z.boolean(),
  enabled: z.boolean(),
  hasApiKey: z.boolean(),
  configRevision: z.number(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type ModelProfileDetail = z.infer<typeof ModelProfileDetailSchema>;

export const ProviderHealthSchema = z.object({
  ok: z.boolean(),
  latencyMs: z.number(),
  message: z.string(),
  modelsCount: z.number().nullable().optional(),
});
export type ProviderHealth = z.infer<typeof ProviderHealthSchema>;

export const ModelInfoSchema = z.object({
  id: z.string(),
  displayName: z.string(),
  sizeBytes: z.number().nullable().optional(),
});
export type ModelInfo = z.infer<typeof ModelInfoSchema>;

export const TaskRouteDtoSchema = z.object({
  taskType: AiTaskTypeSchema,
  modelProfileId: z.string().nullable(),
  modelProfileName: z.string().nullable(),
  isLocal: z.boolean().nullable(),
  configRevision: z.number(),
});
export type TaskRouteDto = z.infer<typeof TaskRouteDtoSchema>;

export const PROVIDER_LABELS: Record<ProviderType, string> = {
  ollama: "Ollama（本地原生）",
  lm_studio: "LM Studio（本地兼容）",
  openai_compatible: "OpenAI 兼容 API",
  openai: "OpenAI 官方 API",
  anthropic: "Anthropic（预留扩展）",
};

export const AI_TASK_LABELS: Record<AiTaskType, { label: string; hint: string }> = {
  chapter_summary: { label: "章节摘要", hint: "默认建议：本地模型" },
  character_extraction: { label: "人物提取", hint: "默认建议：本地模型" },
  relationship_extraction: { label: "人物关系提取", hint: "默认建议：本地模型" },
  worldbuilding_analysis: { label: "世界观分析", hint: "默认建议：本地/云端" },
  timeline_analysis: { label: "时间线分析", hint: "默认建议：本地/云端" },
  foreshadowing_analysis: { label: "伏笔识别与复核", hint: "默认建议：本地 + 云端复核" },
  adaptation_outline: { label: "改编总纲", hint: "默认建议：高能力云端模型" },
  episode_outline: { label: "分集大纲", hint: "默认建议：高能力云端模型" },
  episode_script: { label: "正式分集剧本", hint: "默认建议：高能力云端模型" },
  quality_review: { label: "质量与一致性审核", hint: "默认建议：本地初检 + 云端复核" },
};

export const ApprovalStatusSchema = z.enum([
  "pending",
  "approved",
  "modified",
  "rejected",
  "conflict",
]);
export type ApprovalStatus = z.infer<typeof ApprovalStatusSchema>;

export const APPROVAL_LABELS: Record<ApprovalStatus, string> = {
  pending: "待审核",
  approved: "已确认",
  modified: "已修改",
  rejected: "已驳回",
  conflict: "存在冲突",
};

export const EvidenceItemDtoSchema = z.object({
  id: z.string(),
  targetType: z.string(),
  targetId: z.string(),
  evidenceType: z.string(),
  quote: z.string(),
  chapterId: z.string(),
  chapterNumber: z.number(),
  chapterTitle: z.string(),
  segmentId: z.string(),
  segmentIndex: z.number(),
  isVerified: z.boolean(),
  confidence: z.number(),
});
export type EvidenceItemDto = z.infer<typeof EvidenceItemDtoSchema>;

export const ChapterAnalysisDetailDtoSchema = z.object({
  id: z.string(),
  chapterId: z.string(),
  chapterNumber: z.number(),
  chapterTitle: z.string(),
  summary: z.string(),
  events: z.unknown(),
  characters: z.unknown(),
  locations: z.unknown(),
  foreshadowing: z.unknown(),
  worldInfo: z.unknown(),
  props: z.unknown(),
  modelId: z.string().nullable(),
  analysisVersion: z.number(),
  status: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type ChapterAnalysisDetailDto = z.infer<typeof ChapterAnalysisDetailDtoSchema>;

export const BookAnalysisDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  synopsis: z.string(),
  coreTheme: z.string(),
  mainStoryline: z.string(),
  subplots: z.unknown(),
  characterArcs: z.unknown(),
  worldOverview: z.string(),
  factionDynamics: z.string(),
  turningPoints: z.unknown(),
  climaxAnalysis: z.string(),
  endingAnalysis: z.string(),
  foreshadowingOverview: z.unknown(),
  modelId: z.string().nullable(),
  analysisVersion: z.number(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type BookAnalysisDto = z.infer<typeof BookAnalysisDtoSchema>;

export const AnalysisDashboardDtoSchema = z.object({
  totalChapters: z.number(),
  analyzedChapters: z.number(),
  failedChapters: z.number(),
  pendingChapters: z.number(),
  characterCount: z.number(),
  relationshipCount: z.number(),
  worldRuleCount: z.number(),
  factionCount: z.number(),
  timelineCount: z.number(),
  foreshadowingCount: z.number(),
  hasBookAnalysis: z.boolean(),
  recentJobs: z.array(JobSummarySchema),
});
export type AnalysisDashboardDto = z.infer<typeof AnalysisDashboardDtoSchema>;

export const JobStepDtoSchema = z.object({
  id: z.string(),
  jobId: z.string(),
  stepNo: z.number(),
  stepType: z.string(),
  targetRef: z.string().nullable(),
  status: z.string(),
  attempt: z.number(),
  lastError: z.string().nullable(),
  updatedAt: z.string(),
});
export type JobStepDto = z.infer<typeof JobStepDtoSchema>;

export const CharacterDtoSchema = z.object({
  id: z.string(),
  name: z.string(),
  aliases: z.array(z.string()),
  gender: z.string().nullable(),
  age: z.string().nullable(),
  identity: z.string().nullable(),
  description: z.string(),
  personality: z.string(),
  background: z.string(),
  abilities: z.string(),
  factionId: z.string().nullable(),
  motivation: z.string(),
  goal: z.string(),
  growthArc: z.string(),
  appearance: z.string(),
  currentStatus: z.string(),
  firstChapterId: z.string().nullable(),
  lastChapterId: z.string().nullable(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type CharacterDto = z.infer<typeof CharacterDtoSchema>;

export const RelationshipDtoSchema = z.object({
  id: z.string(),
  sourceCharacterId: z.string(),
  sourceCharacterName: z.string(),
  targetCharacterId: z.string(),
  targetCharacterName: z.string(),
  relationshipType: z.string(),
  description: z.string(),
  validFromChapter: z.number().nullable(),
  validToChapter: z.number().nullable(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type RelationshipDto = z.infer<typeof RelationshipDtoSchema>;

export const WorldRuleDtoSchema = z.object({
  id: z.string(),
  category: z.string(),
  title: z.string(),
  description: z.string(),
  scope: z.string(),
  limitations: z.string(),
  sourceChapterId: z.string().nullable(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type WorldRuleDto = z.infer<typeof WorldRuleDtoSchema>;

export const FactionDtoSchema = z.object({
  id: z.string(),
  name: z.string(),
  description: z.string(),
  sourceChapterId: z.string().nullable(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type FactionDto = z.infer<typeof FactionDtoSchema>;

export const TimelineEventDtoSchema = z.object({
  id: z.string(),
  title: z.string(),
  description: z.string(),
  storyTime: z.string().nullable(),
  narrativeOrder: z.number(),
  sourceChapterId: z.string().nullable(),
  isTimeUncertain: z.boolean(),
  confidence: z.number(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type TimelineEventDto = z.infer<typeof TimelineEventDtoSchema>;

export const ForeshadowingDtoSchema = z.object({
  id: z.string(),
  title: z.string(),
  description: z.string(),
  firstChapterId: z.string().nullable(),
  expectedPayoffChapterId: z.string().nullable(),
  payoffChapterId: z.string().nullable(),
  status: z.string(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type ForeshadowingDto = z.infer<typeof ForeshadowingDtoSchema>;

export const AiRunRawOutputDtoSchema = z.object({
  runId: z.string(),
  taskType: z.string(),
  modelId: z.string(),
  status: z.string(),
  inputTokens: z.number(),
  outputTokens: z.number(),
  durationMs: z.number(),
  rawOutput: z.string(),
  createdAt: z.string(),
});
export type AiRunRawOutputDto = z.infer<typeof AiRunRawOutputDtoSchema>;

export const AdaptationChangeDtoSchema = z.object({
  id: z.string(),
  adaptationPlanId: z.string(),
  changeType: z.string(),
  description: z.string(),
  rationale: z.string(),
  sourceChapterIds: z.array(z.string()),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type AdaptationChangeDto = z.infer<typeof AdaptationChangeDtoSchema>;

export const AdaptationPlanDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  title: z.string(),
  adaptationMode: z.string(),
  summary: z.string(),
  theme: z.string(),
  mainConflict: z.string(),
  protagonistGoal: z.string(),
  mainAntagonist: z.string(),
  mainStoryline: z.string(),
  subplotPlan: z.string(),
  turningPoints: z.unknown(),
  climaxDesign: z.string(),
  endingPlan: z.string(),
  revision: z.number(),
  approvalStatus: ApprovalStatusSchema,
  changes: z.array(AdaptationChangeDtoSchema),
  updatedAt: z.string(),
});
export type AdaptationPlanDto = z.infer<typeof AdaptationPlanDtoSchema>;

export const SeasonDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  adaptationPlanId: z.string(),
  seasonNumber: z.number(),
  title: z.string(),
  synopsis: z.string(),
  coreConflict: z.string(),
  episodeCount: z.number(),
  climax: z.string(),
  endingHook: z.string(),
  bridgeToNext: z.string(),
  approvalStatus: ApprovalStatusSchema,
  updatedAt: z.string(),
});
export type SeasonDto = z.infer<typeof SeasonDtoSchema>;

export const EpisodeBeatDtoSchema = z.object({
  id: z.string(),
  episodeId: z.string(),
  beatNumber: z.number(),
  beatType: z.string(),
  description: z.string(),
  sourceChapterId: z.string().nullable(),
});

export const EpisodeOutlineDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  seasonId: z.string(),
  episodeNumber: z.number(),
  title: z.string(),
  synopsis: z.string(),
  coreConflict: z.string(),
  climax: z.string(),
  endingHook: z.string(),
  nextEpisodeImpact: z.string(),
  estimatedDuration: z.number(),
  currentScriptVersionId: z.string().nullable(),
  approvedScriptVersionId: z.string().nullable(),
  needsRevalidation: z.boolean(),
  status: z.string(),
  beats: z.array(EpisodeBeatDtoSchema),
  updatedAt: z.string(),
});
export type EpisodeOutlineDto = z.infer<typeof EpisodeOutlineDtoSchema>;

export const ActionItemSchema = z.object({
  text: z.string(),
  durationSecs: z.number(),
});
export type ActionItem = z.infer<typeof ActionItemSchema>;

export const DialogueItemSchema = z.object({
  character: z.string(),
  line: z.string(),
  emotion: z.string(),
});
export type DialogueItem = z.infer<typeof DialogueItemSchema>;

export const SceneCharacterRefSchema = z.object({
  characterId: z.string(),
  characterName: z.string(),
  lookId: z.string().nullable().optional(),
});
export type SceneCharacterRef = z.infer<typeof SceneCharacterRefSchema>;

export const SceneItemSchema = z.object({
  sceneNumber: z.number(),
  location: z.string(),
  timeDescription: z.string(),
  characters: z.array(z.string()),
  characterRefs: z.array(SceneCharacterRefSchema).optional(),
  sceneDescription: z.string(),
  actions: z.array(ActionItemSchema),
  expressions: z.array(z.string()),
  dialogues: z.array(DialogueItemSchema),
  narration: z.array(z.string()),
  innerMonologue: z.array(DialogueItemSchema),
  emotionCues: z.array(z.string()),
  soundEffects: z.array(z.string()),
  transition: z.string(),
  transitionSecs: z.number(),
  pauseSecs: z.number(),
  estimatedDurationSecs: z.number(),
});
export type SceneItem = z.infer<typeof SceneItemSchema>;

export const DurationReportSchema = z.object({
  totalSecs: z.number(),
  dialogueSecs: z.number(),
  narrationSecs: z.number(),
  actionSecs: z.number(),
  transitionSecs: z.number(),
  pauseSecs: z.number(),
  status: z.string(),
  warnings: z.array(z.string()),
  trimCandidateScenes: z.array(z.number()),
});
export type DurationReport = z.infer<typeof DurationReportSchema>;

export const ScriptContentPayloadSchema = z.object({
  title: z.string(),
  synopsis: z.string(),
  endingHook: z.string(),
  scenes: z.array(SceneItemSchema),
});
export type ScriptContentPayload = z.infer<typeof ScriptContentPayloadSchema>;

export const ScriptVersionDtoSchema = z.object({
  id: z.string(),
  episodeId: z.string(),
  versionNumber: z.number(),
  content: ScriptContentPayloadSchema,
  durationReport: DurationReportSchema,
  providerId: z.string().nullable(),
  modelId: z.string().nullable(),
  revisionNote: z.string().nullable(),
  isApproved: z.boolean(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type ScriptVersionDto = z.infer<typeof ScriptVersionDtoSchema>;

export const ScriptDiffDtoSchema = z.object({
  versionA: z.number(),
  versionB: z.number(),
  durationDeltaSecs: z.number(),
  items: z.array(
    z.object({
      sceneNumber: z.number(),
      status: z.string(),
      summaryA: z.string(),
      summaryB: z.string(),
    })
  ),
});
export type ScriptDiffDto = z.infer<typeof ScriptDiffDtoSchema>;

export const ReviewIssueDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  episodeId: z.string(),
  scriptVersionId: z.string().nullable(),
  sceneId: z.string().nullable(),
  issueType: z.string(),
  severity: z.enum(["critical", "high", "medium", "low"]),
  description: z.string(),
  suggestion: z.string(),
  evidenceId: z.string().nullable(),
  status: z.string(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type ReviewIssueDto = z.infer<typeof ReviewIssueDtoSchema>;

export const ReviewTargetDtoSchema = z.object({
  id: z.string(),
  versionNumber: z.number(),
  isApproved: z.boolean(),
});
export type ReviewTargetDto = z.infer<typeof ReviewTargetDtoSchema>;

export const ReviewResultDtoSchema = z.object({
  scriptVersionId: z.string(),
  versionNumber: z.number(),
  skippedReason: z.string().nullable(),
  issues: z.array(ReviewIssueDtoSchema),
});
export type ReviewResultDto = z.infer<typeof ReviewResultDtoSchema>;

export const ExportFormatSchema = z.enum(["txt", "markdown", "docx", "json"]);
export type ExportFormat = z.infer<typeof ExportFormatSchema>;

export const ExportScopeSchema = z.enum([
  "single_episode",
  "multi_episode",
  "full_season",
  "story_bible",
]);
export type ExportScope = z.infer<typeof ExportScopeSchema>;

export const ExportResultDtoSchema = z.object({
  outputPath: z.string(),
  format: ExportFormatSchema,
  scope: ExportScopeSchema,
  bytesWritten: z.number(),
  itemCount: z.number(),
});
export type ExportResultDto = z.infer<typeof ExportResultDtoSchema>;

export const BackupResultDtoSchema = z.object({
  backupPath: z.string(),
  bytesWritten: z.number(),
  fileCount: z.number(),
  createdAt: z.string(),
});
export type BackupResultDto = z.infer<typeof BackupResultDtoSchema>;

// =============================================================================
// Stage 9: Character Visual Bible Schemas
// =============================================================================

export const ColorSwatchSchema = z.object({
  name: z.string(),
  hex: z.string(),
});
export type ColorSwatch = z.infer<typeof ColorSwatchSchema>;

export const VisualColorPaletteSchema = z.object({
  primary: ColorSwatchSchema,
  secondary: ColorSwatchSchema,
  accent: ColorSwatchSchema,
  eyeColor: ColorSwatchSchema,
  hairColor: ColorSwatchSchema,
  skinColor: ColorSwatchSchema,
  outfitPrimary: ColorSwatchSchema,
});
export type VisualColorPalette = z.infer<typeof VisualColorPaletteSchema>;

export const FacialFeaturesSchema = z.object({
  forehead: z.string(),
  eyebrows: z.string(),
  nose: z.string(),
  lips: z.string(),
  jawline: z.string(),
  specialMarks: z.string(),
});
export type FacialFeatures = z.infer<typeof FacialFeaturesSchema>;

export const EyeFeaturesSchema = z.object({
  shape: z.string(),
  pupilColor: z.string(),
  pupilHex: z.string(),
  gaze: z.string(),
});
export type EyeFeatures = z.infer<typeof EyeFeaturesSchema>;

export const HairFeaturesSchema = z.object({
  style: z.string(),
  color: z.string(),
  colorHex: z.string(),
  length: z.string(),
  bangs: z.string(),
  texture: z.string(),
  accessories: z.string(),
});
export type HairFeatures = z.infer<typeof HairFeaturesSchema>;

export const BodyDetailsSchema = z.object({
  shoulderWidth: z.string(),
  waistRatio: z.string(),
  limbRatio: z.string(),
  muscleTone: z.string(),
  scars: z.string(),
  birthmarks: z.string(),
  tattoos: z.string(),
  otherMarks: z.string(),
});
export type BodyDetails = z.infer<typeof BodyDetailsSchema>;

export const OtherVisualTraitsSchema = z.object({
  accessories: z.string(),
  signatureProps: z.string(),
  costumeDetails: z.string(),
  signatureFeatures: z.string(),
  forbiddenChanges: z.array(z.string()),
});
export type OtherVisualTraits = z.infer<typeof OtherVisualTraitsSchema>;

export const VisualLockedSectionsSchema = z.object({
  base: z.boolean(),
  face: z.boolean(),
  hair: z.boolean(),
  body: z.boolean(),
  colors: z.boolean(),
});
export type VisualLockedSections = z.infer<typeof VisualLockedSectionsSchema>;

export const VisualAttributeEvidenceSchema = z.object({
  field: z.string(),
  value: z.string(),
  source: z.string(),
  chapterNumber: z.number().nullable().optional(),
  quote: z.string(),
  confidence: z.number(),
  approvalStatus: z.string(),
});
export type VisualAttributeEvidence = z.infer<typeof VisualAttributeEvidenceSchema>;

export const CharacterVisualOverviewItemSchema = z.object({
  characterId: z.string(),
  name: z.string(),
  aliases: z.array(z.string()),
  gender: z.string().nullable(),
  age: z.string().nullable(),
  identity: z.string().nullable(),
  firstChapterId: z.string().nullable(),
  firstChapterNumber: z.number().nullable(),
  lastChapterId: z.string().nullable(),
  hasVisualProfile: z.boolean(),
  apparentAge: z.string(),
  defaultLookId: z.string().nullable(),
  defaultLookName: z.string().nullable(),
  portraitAssetId: z.string().nullable(),
  portraitRelativePath: z.string().nullable(),
  lookCount: z.number(),
  assetCount: z.number(),
  visualStatus: z.string(),
  completionPercent: z.number(),
  isLocked: z.boolean(),
  updatedAt: z.string(),
});
export type CharacterVisualOverviewItem = z.infer<typeof CharacterVisualOverviewItemSchema>;

export const CharacterVisualProfileDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  characterId: z.string(),
  characterName: z.string(),
  aliases: z.array(z.string()),
  gender: z.string().nullable(),
  originalAge: z.string().nullable(),
  identity: z.string().nullable(),
  originalAppearance: z.string(),
  firstChapterNumber: z.number().nullable(),
  lastChapterNumber: z.number().nullable(),
  apparentAge: z.string(),
  genderExpression: z.string(),
  height: z.string(),
  bodyType: z.string(),
  bodyProportions: z.string(),
  temperament: z.string(),
  silhouette: z.string(),
  faceShape: z.string(),
  facialFeatures: FacialFeaturesSchema,
  eyes: EyeFeaturesSchema,
  hair: HairFeaturesSchema,
  bodyDetails: BodyDetailsSchema,
  skinTone: z.string(),
  distinctiveFeatures: z.array(z.string()),
  colorPalette: VisualColorPaletteSchema,
  fixedTraits: z.array(z.string()),
  variableTraits: z.array(z.string()),
  otherTraits: OtherVisualTraitsSchema,
  visualStyle: z.string(),
  visualDescription: z.string(),
  positivePrompt: z.string(),
  negativePrompt: z.string(),
  evidence: z.array(VisualAttributeEvidenceSchema),
  lockedSections: VisualLockedSectionsSchema,
  approvalStatus: z.string(),
  isLocked: z.boolean(),
  version: z.number(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type CharacterVisualProfileDto = z.infer<typeof CharacterVisualProfileDtoSchema>;

export const CharacterVisualLookDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  characterId: z.string(),
  lookName: z.string(),
  lookType: z.string(),
  ageStage: z.string(),
  chapterStart: z.number().nullable(),
  chapterEnd: z.number().nullable(),
  episodeStart: z.number().nullable(),
  episodeEnd: z.number().nullable(),
  storyStage: z.string(),
  outfit: z.string(),
  hairstyle: z.string(),
  accessories: z.array(z.string()),
  footwear: z.string(),
  bodyCondition: z.string(),
  colorPalette: VisualColorPaletteSchema,
  visualDescription: z.string(),
  positivePrompt: z.string(),
  negativePrompt: z.string(),
  isDefault: z.boolean(),
  sortOrder: z.number(),
  approvalStatus: z.string(),
  isLocked: z.boolean(),
  version: z.number(),
  rangeOverlapWarnings: z.array(z.string()),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type CharacterVisualLookDto = z.infer<typeof CharacterVisualLookDtoSchema>;

export const CharacterVisualAssetDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  characterId: z.string(),
  lookId: z.string().nullable(),
  assetType: z.string(),
  fileName: z.string(),
  relativePath: z.string(),
  mimeType: z.string(),
  fileSize: z.number(),
  width: z.number(),
  height: z.number(),
  sha256: z.string(),
  description: z.string(),
  tags: z.array(z.string()),
  sortOrder: z.number(),
  isLocked: z.boolean(),
  fileExists: z.boolean(),
  isDuplicateHash: z.boolean(),
  createdAt: z.string(),
  updatedAt: z.string(),
});
export type CharacterVisualAssetDto = z.infer<typeof CharacterVisualAssetDtoSchema>;

export const CharacterVisualRevisionDtoSchema = z.object({
  id: z.string(),
  projectId: z.string(),
  characterId: z.string(),
  lookId: z.string().nullable(),
  revisionNumber: z.number(),
  snapshot: z.unknown(),
  changeSource: z.string(),
  changeReason: z.string(),
  approvalStatus: z.string(),
  createdAt: z.string(),
});
export type CharacterVisualRevisionDto = z.infer<typeof CharacterVisualRevisionDtoSchema>;

export const VisualExportResultDtoSchema = z.object({
  outputPath: z.string(),
  format: z.string(),
  characterCount: z.number(),
  lookCount: z.number(),
  assetCount: z.number(),
  bytesWritten: z.number(),
  warnings: z.array(z.string()),
  createdAt: z.string(),
});
export type VisualExportResultDto = z.infer<typeof VisualExportResultDtoSchema>;
