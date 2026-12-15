import { describe, expect, it } from "vitest";
import { CreateProjectInputSchema, ProjectDetailSchema } from "./types";
import { IpcError, normalizeIpcError } from "./client";

describe("IPC DTO schemas and error normalization", () => {
  it("validates valid CreateProjectInput", () => {
    const parsed = CreateProjectInputSchema.parse({
      name: "青云问道",
      description: "仙侠漫剧改编",
      sourceTitle: "青云问道原著",
      targetEpisodeDuration: 120,
      fidelityLevel: "faithful",
    });
    expect(parsed.name).toBe("青云问道");
    expect(parsed.targetEpisodeDuration).toBe(120);
  });

  it("rejects out-of-range episode duration and empty name", () => {
    expect(() =>
      CreateProjectInputSchema.parse({
        name: "   ",
        targetEpisodeDuration: 120,
      })
    ).toThrow();

    expect(() =>
      CreateProjectInputSchema.parse({
        name: "合法名称",
        targetEpisodeDuration: 240,
      })
    ).toThrow();
  });

  it("normalizes Rust AppErrorDto into IpcError", () => {
    const err = normalizeIpcError({
      code: "VALIDATION_ERROR",
      message: "项目名称不能为空",
      retryable: false,
      details: null,
    });
    expect(err).toBeInstanceOf(IpcError);
    expect(err.code).toBe("VALIDATION_ERROR");
    expect(err.message).toBe("项目名称不能为空");
    expect(err.retryable).toBe(false);
  });

  it("parses ProjectDetail DTO matching Rust camelCase serialization", () => {
    const detail = ProjectDetailSchema.parse({
      id: "550e8400-e29b-41d4-a716-446655440000",
      name: "山海异闻录",
      description: "测试",
      coverPath: null,
      sourceTitle: "山海异闻录",
      rootPath: "D:\\ManjuStudio\\Projects\\550e8400-e29b-41d4-a716-446655440000",
      adaptationType: "AI 动漫漫剧",
      targetEpisodeDuration: 120,
      minEpisodeDuration: 60,
      maxEpisodeDuration: 180,
      fidelityLevel: "faithful",
      narrativeStyle: "连续剧集",
      pacing: "中快节奏",
      language: "zh-CN",
      status: "active",
      createdAt: "2026-12-15T08:00:00.000Z",
      updatedAt: "2026-12-15T08:00:00.000Z",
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
    });
    expect(detail.directoryHealth.existingSubdirs).toHaveLength(8);
  });
});
