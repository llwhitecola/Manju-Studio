import { describe, expect, it } from "vitest";
import {
  formatStepTarget,
  formatTaskType,
  getChapterStatusMeta,
  getJobStatusMeta,
} from "@/features/tasks/jobPresentation";

describe("jobPresentation", () => {
  it("formats chapter target_ref without leaking UUID", () => {
    expect(
      formatStepTarget("c8b370ed-9112-4d07-92e2-6bd4303a6bd6|12|初入青云宗", "chapter_analysis")
    ).toBe("第 12 章《初入青云宗》");
    expect(formatStepTarget("uuid-1|3|A|B", "chapter_analysis")).toBe("第 3 章《A|B》");
    expect(formatStepTarget(null, "chapter_analysis")).toBe("章节分析");
  });

  it("maps task types and statuses to Chinese labels", () => {
    expect(formatTaskType("novel_analysis")).toBe("逐章小说分析");
    expect(getJobStatusMeta("running").label).toBe("运行中");
    expect(getJobStatusMeta("unknown_outcome").variant).toBe("warning");
    expect(getChapterStatusMeta("completed").label).toBe("已完成");
    expect(getChapterStatusMeta("running").label).toBe("分析中");
  });
});
