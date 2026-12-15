import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { z } from "zod";
import {
  AppBootstrapInfoSchema,
  AppErrorDtoSchema,
  CreateProjectInputSchema,
  JobSummarySchema,
  ModelProfileSummarySchema,
  PrivacyModeSchema,
  ProjectDetailSchema,
  ProjectSummarySchema,
  UpdateProjectInputSchema,
  type AppBootstrapInfo,
  type AppErrorDto,
  type CreateProjectInput,
  type JobSummary,
  type ModelProfileSummary,
  type PrivacyMode,
  type ProjectDetail,
  type ProjectStatus,
  type ProjectSummary,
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

  onProjectChanged: (handler: (payload: { action: string; projectId: string }) => void): Promise<UnlistenFn> =>
    listen<{ action: string; projectId: string }>("project:changed", (event) => {
      handler(event.payload);
    }),
};
