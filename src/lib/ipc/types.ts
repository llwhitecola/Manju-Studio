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
