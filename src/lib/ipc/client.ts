import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { z } from "zod";
import {
  AppBootstrapInfoSchema,
  AppErrorDtoSchema,
  ChapterSegmentsPageSchema,
  ChapterSummaryDtoSchema,
  CreateProjectInputSchema,
  ImportPreviewResultSchema,
  JobSummarySchema,
  ModelInfoSchema,
  ModelProfileDetailSchema,
  ModelProfileSummarySchema,
  PrivacyModeSchema,
  ProjectDetailSchema,
  ProjectSummarySchema,
  ProviderHealthSchema,
  SearchHitDtoSchema,
  SourceDocumentSummarySchema,
  TaskRouteDtoSchema,
  UpdateProjectInputSchema,
  type AiTaskType,
  type AppBootstrapInfo,
  type AppErrorDto,
  type ChapterSegmentsPage,
  type ChapterSummaryDto,
  type CreateProjectInput,
  type ImportPreviewResult,
  type ImportProgressEvent,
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
  type SearchHitDto,
  type SourceDocumentSummary,
  type TaskRouteDto,
  type UpdateProjectInput,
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

export const ipc = {
  appBootstrap: (): Promise<AppBootstrapInfo> =>
    callCommand("app_bootstrap", undefined, AppBootstrapInfoSchema),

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
    const validated = CreateProjectInputSchema.parse(input);
    return callCommand("project_create", { input: validated }, ProjectDetailSchema);
  },

  projectGet: (id: string): Promise<ProjectDetail> =>
    callCommand("project_get", { id }, ProjectDetailSchema),

  projectUpdate: (input: UpdateProjectInput): Promise<ProjectDetail> => {
    const validated = UpdateProjectInputSchema.parse(input);
    return callCommand("project_update", { input: validated }, ProjectDetailSchema);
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

  onProjectChanged: (handler: (payload: { action: string; projectId: string }) => void): Promise<UnlistenFn> =>
    listen<{ action: string; projectId: string }>("project:changed", (event) => {
      handler(event.payload);
    }),
};
