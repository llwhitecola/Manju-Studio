export type BadgeTone = "default" | "secondary" | "destructive" | "outline" | "success" | "warning";

const TASK_TYPE_LABELS: Record<string, string> = {
  novel_analysis: "逐章小说分析",
  character_visual_extraction: "人物视觉信息提取",
  book_synthesis: "全书综合分析",
  adaptation_plan: "影视改编规划",
  script_generation: "分集剧本生成",
  quality_review: "剧本质量审核",
};

const JOB_STATUS_META: Record<string, { label: string; variant: BadgeTone }> = {
  running: { label: "运行中", variant: "default" },
  pending: { label: "等待执行", variant: "secondary" },
  paused: { label: "已暂停", variant: "warning" },
  completed: { label: "已完成", variant: "success" },
  failed: { label: "执行失败", variant: "destructive" },
  cancelled: { label: "已取消", variant: "outline" },
  unknown_outcome: { label: "结果未知（待确认）", variant: "warning" },
  skipped: { label: "已跳过", variant: "outline" },
};

const CHAPTER_STATUS_META: Record<string, { label: string; variant: BadgeTone }> = {
  completed: { label: "已完成", variant: "success" },
  running: { label: "分析中", variant: "default" },
  failed: { label: "失败", variant: "destructive" },
  pending: { label: "待分析", variant: "secondary" },
};

export function formatTaskType(taskType: string): string {
  return TASK_TYPE_LABELS[taskType] ?? taskType;
}

export function getJobStatusMeta(status: string): { label: string; variant: BadgeTone } {
  return JOB_STATUS_META[status] ?? { label: status, variant: "outline" };
}

export function getChapterStatusMeta(status: string): { label: string; variant: BadgeTone } {
  return CHAPTER_STATUS_META[status] ?? { label: status, variant: "secondary" };
}

/**
 * Parses `chapter_uuid|chapter_number|chapter_title` stored in `job_steps.target_ref`
 * into a human-readable label like `第 3 章《青云初入》`.
 */
export function formatStepTarget(targetRef: string | null | undefined, stepType: string): string {
  if (!targetRef) {
    return stepType === "chapter_analysis" ? "章节分析" : stepType;
  }
  const parts = targetRef.split("|");
  if (parts.length >= 3) {
    const chapterNo = parts[1]?.trim();
    const title = parts.slice(2).join("|").trim();
    if (chapterNo && title) {
      return `第 ${chapterNo} 章《${title}》`;
    }
    if (chapterNo) {
      return `第 ${chapterNo} 章`;
    }
  }
  return targetRef;
}
