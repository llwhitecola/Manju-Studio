import { useEffect, useMemo, useState } from "react";
import {
  BrainCircuit,
  GitMerge,
  Loader2,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Sparkles,
  Square,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type {
  AiRunRawOutputDto,
  AnalysisDashboardDto,
  BookAnalysisDto,
  ChapterAnalysisDetailDto,
  ChapterSummaryDto,
  JobSummary,
} from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";
import {
  formatTaskType,
  getChapterStatusMeta,
  getJobStatusMeta,
} from "@/features/tasks/jobPresentation";

type ChapterFilter = "all" | "pending" | "completed" | "failed";

function asRecordList(value: unknown): Record<string, unknown>[] {
  if (!Array.isArray(value)) return [];
  return value.filter((item): item is Record<string, unknown> => Boolean(item && typeof item === "object"));
}

function readStr(obj: Record<string, unknown>, key: string): string {
  const v = obj[key];
  return typeof v === "string" ? v.trim() : "";
}

export function AnalysisDashboardPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const setActivePage = useAppStore((s) => s.setActivePage);

  const [dashboard, setDashboard] = useState<AnalysisDashboardDto | null>(null);
  const [chapters, setChapters] = useState<ChapterSummaryDto[]>([]);
  const [bookAnalysis, setBookAnalysis] = useState<BookAnalysisDto | null>(null);
  const [selectedChapterDetail, setSelectedChapterDetail] =
    useState<ChapterAnalysisDetailDto | null>(null);
  const [rawRuns, setRawRuns] = useState<AiRunRawOutputDto[]>([]);
  const [showRawRuns, setShowRawRuns] = useState(false);

  const [chapterFilter, setChapterFilter] = useState<ChapterFilter>("all");
  const [chapterQuery, setChapterQuery] = useState("");
  const [rangeStart, setRangeStart] = useState("1");
  const [rangeEnd, setRangeEnd] = useState("5");

  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function refreshAll() {
    if (!activeProject) return;
    try {
      const [dash, chaps, book] = await Promise.all([
        ipc.analysisDashboardGet(activeProject.id),
        ipc.chapterList(activeProject.id),
        ipc.analysisBookGet(activeProject.id),
      ]);
      setDashboard(dash);
      setChapters(chaps.filter((c) => !c.isIgnored));
      setBookAnalysis(book);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  useEffect(() => {
    setSelectedChapterDetail(null);
    setRawRuns([]);
    setShowRawRuns(false);
    setNotice(null);
    setError(null);
  }, [activeProject?.id]);

  useEffect(() => {
    if (!activeProject) return;
    void refreshAll();
    let disposed = false;
    let debounceTimer: number | null = null;
    const listeners: (() => void)[] = [];
    function saveListener(unlisten: () => void) {
      if (disposed) unlisten();
      else listeners.push(unlisten);
    }
    void ipc.onAnalysisExecutionError(activeProject.id, setError).then(saveListener).catch(() => {});
    void ipc
      .onJobStatusChanged(() => {
        if (disposed) return;
        if (debounceTimer !== null) window.clearTimeout(debounceTimer);
        debounceTimer = window.setTimeout(() => {
          debounceTimer = null;
          if (!disposed) void refreshAll();
        }, 180);
      })
      .then(saveListener)
      .catch(() => {});
    return () => {
      disposed = true;
      if (debounceTimer !== null) window.clearTimeout(debounceTimer);
      listeners.forEach((unlisten) => unlisten());
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id]);

  // Low-frequency fallback sync only while a job is actively running or pending
  const hasActiveJob = dashboard?.recentJobs.some(
    (j) => j.status === "running" || j.status === "pending"
  );
  useEffect(() => {
    if (!hasActiveJob) return;
    const poll = window.setInterval(() => {
      void refreshAll();
    }, 10000);
    return () => window.clearInterval(poll);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [hasActiveJob, activeProject?.id]);

  const filteredChapters = useMemo(() => {
    const q = chapterQuery.trim().toLowerCase();
    return chapters.filter((ch) => {
      if (chapterFilter === "pending" && ch.analysisStatus !== "pending" && ch.analysisStatus !== "running") {
        return false;
      }
      if (chapterFilter === "completed" && ch.analysisStatus !== "completed") {
        return false;
      }
      if (chapterFilter === "failed" && ch.analysisStatus !== "failed") {
        return false;
      }
      if (!q) return true;
      return (
        ch.title.toLowerCase().includes(q) ||
        String(ch.chapterNumber).includes(q) ||
        `第${ch.chapterNumber}章`.includes(q)
      );
    });
  }, [chapters, chapterFilter, chapterQuery]);

  const unanalyzedIds = useMemo(
    () => chapters.filter((c) => c.analysisStatus !== "completed").map((c) => c.id),
    [chapters]
  );
  const failedIds = useMemo(
    () => chapters.filter((c) => c.analysisStatus === "failed").map((c) => c.id),
    [chapters]
  );

  if (!activeProject) {
    return (
      <Card>
        <CardContent className="flex flex-col items-center justify-center py-16 text-center">
          <p className="text-sm font-medium">请先选择一个改编项目</p>
          <Button className="mt-4" size="sm" onClick={() => setActivePage("projects")}>
            前往项目管理
          </Button>
        </CardContent>
      </Card>
    );
  }

  async function handleStartFull(forceRerun = false) {
    if (!activeProject) return;
    setBusyAction("start");
    setError(null);
    setNotice(null);
    try {
      const job = await ipc.analysisStart(activeProject.id, null, forceRerun);
      if (job) showJobState(job);
      await refreshAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleStartSubset(
    chapterIds: string[],
    forceRerun: boolean,
    busyKey: string,
    emptyMsg: string
  ) {
    if (!activeProject) return;
    if (chapterIds.length === 0) {
      setNotice(emptyMsg);
      return;
    }
    setBusyAction(busyKey);
    setError(null);
    setNotice(null);
    try {
      const job = await ipc.analysisStart(activeProject.id, chapterIds, forceRerun);
      if (job) showJobState(job);
      await refreshAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleStartRange() {
    const startNo = Number.parseInt(rangeStart, 10);
    const endNo = Number.parseInt(rangeEnd, 10);
    if (!Number.isFinite(startNo) || !Number.isFinite(endNo) || startNo <= 0 || endNo < startNo) {
      setError("请输入有效的起始章号与结束章号（例如 1 到 5）。");
      return;
    }
    const targetIds = chapters
      .filter((c) => c.chapterNumber >= startNo && c.chapterNumber <= endNo)
      .map((c) => c.id);
    await handleStartSubset(
      targetIds,
      false,
      "range",
      `第 ${startNo}～${endNo} 章范围内没有可分析的有效章节。`
    );
  }

  async function handleRerunChapter(chapterId: string) {
    if (!activeProject) return;
    setBusyAction(`rerun-${chapterId}`);
    setError(null);
    try {
      const job = await ipc.analysisStart(activeProject.id, [chapterId], true);
      if (job) showJobState(job);
      await refreshAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusyAction(null);
    }
  }

  function showJobState(job: JobSummary) {
    const messages: Record<string, string> = {
      running: "逐章分析任务正在运行。",
      pending: "任务已存在，请点击继续执行。",
      paused: "任务已暂停，请点击继续执行。",
      completed: "该范围已分析完成，可选择强制重新分析。",
      failed: "该任务已失败，可在任务中心重试。",
      cancelled: "该任务已取消，可在任务中心继续剩余章节。",
      unknown_outcome: "任务存在结果未知的步骤，请在任务中心确认重试或跳过。",
    };
    setNotice(messages[job.status] ?? job.currentStep ?? job.status);
  }

  async function handleJobAction(action: () => Promise<JobSummary | null>) {
    setBusyAction("job");
    setError(null);
    setNotice(null);
    try {
      await action();
      await refreshAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleMerge() {
    if (!activeProject) return;
    setBusyAction("merge");
    setError(null);
    try {
      const merged = await ipc.analysisCrossChapterMerge(activeProject.id);
      setNotice(`跨章节人物消歧与别名归并完成，共合并 ${merged} 条重复候选人物`);
      await refreshAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleBookSynthesize() {
    if (!activeProject) return;
    setBusyAction("book");
    setError(null);
    try {
      const book = await ipc.analysisBookSynthesize(activeProject.id);
      setBookAnalysis(book);
      setNotice(`全书综合分析 v${book.analysisVersion} 已生成`);
      await refreshAll();
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setBusyAction(null);
    }
  }

  async function handleInspectChapter(chapterId: string) {
    if (!activeProject) return;
    try {
      const detail = await ipc.analysisChapterDetail(activeProject.id, chapterId);
      setSelectedChapterDetail(detail);
    } catch (err) {
      setError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    }
  }

  async function handleToggleRawRuns() {
    if (!activeProject) return;
    if (!showRawRuns) {
      const runs = await ipc.aiRunsList(activeProject.id, 15).catch(() => []);
      setRawRuns(runs);
    }
    setShowRawRuns((v) => !v);
  }

  const latestJob = dashboard?.recentJobs[0] ?? null;
  const latestJobMeta = latestJob ? getJobStatusMeta(latestJob.status) : null;
  const detailCharacters = selectedChapterDetail ? asRecordList(selectedChapterDetail.characters) : [];
  const detailEvents = selectedChapterDetail ? asRecordList(selectedChapterDetail.events) : [];
  const detailLocations = selectedChapterDetail ? asRecordList(selectedChapterDetail.locations) : [];
  const detailForeshadowing = selectedChapterDetail
    ? asRecordList(selectedChapterDetail.foreshadowing)
    : [];
  const detailWorldInfo = selectedChapterDetail ? asRecordList(selectedChapterDetail.worldInfo) : [];
  const detailProps = selectedChapterDetail ? asRecordList(selectedChapterDetail.props) : [];

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 小说分层分析仪表盘</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            四层知识提取（逐章切块摘要 → 实体与原文证据核验 → 跨章节人物消歧 → 全书总览）
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            disabled={busyAction !== null}
            onClick={() => void handleStartFull(false)}
          >
            {busyAction === "start" ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Play className="h-3.5 w-3.5" />
            )}
            开始全书逐章分析
          </Button>
          {unanalyzedIds.length > 0 && unanalyzedIds.length < chapters.length && (
            <Button
              size="sm"
              variant="secondary"
              disabled={busyAction !== null}
              onClick={() =>
                void handleStartSubset(
                  unanalyzedIds,
                  false,
                  "incremental",
                  "所有有效章节均已分析完成。"
                )
              }
            >
              {busyAction === "incremental" ? (
                <Loader2 className="h-3.5 w-3.5 animate-spin" />
              ) : (
                <Play className="h-3.5 w-3.5" />
              )}
              仅分析未完成 ({unanalyzedIds.length})
            </Button>
          )}
          {failedIds.length > 0 && (
            <Button
              size="sm"
              variant="destructive"
              disabled={busyAction !== null}
              onClick={() =>
                void handleStartSubset(failedIds, true, "failed-rerun", "当前没有失败章节。")
              }
            >
              <RotateCcw className="h-3.5 w-3.5" />
              重跑失败章节 ({failedIds.length})
            </Button>
          )}
          <Button
            size="sm"
            variant="secondary"
            disabled={busyAction !== null}
            onClick={() => void handleMerge()}
          >
            <GitMerge className="h-3.5 w-3.5" />
            跨章节消歧合并
          </Button>
          <Button
            size="sm"
            variant="secondary"
            disabled={busyAction !== null}
            onClick={() => void handleBookSynthesize()}
          >
            {busyAction === "book" ? (
              <Loader2 className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Sparkles className="h-3.5 w-3.5" />
            )}
            生成全书总览
          </Button>
          <Button size="sm" variant="outline" onClick={() => void handleToggleRawRuns()}>
            {showRawRuns ? "隐藏模型原始输出" : "查看模型原始输出"}
          </Button>
        </div>
      </div>

      {error && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-destructive/40 bg-destructive/15 px-4 py-3 text-xs text-red-200">
          <span>{error}</span>
          {(error.includes("CONFLICT_ERROR") || error.includes("阻塞") || error.includes("结果未知")) && (
            <div className="flex items-center gap-1.5 shrink-0">
              <Button
                size="sm"
                variant="secondary"
                disabled={busyAction !== null}
                onClick={async () => {
                  if (!activeProject) return;
                  setBusyAction("unblock");
                  try {
                    const skipped = await ipc.jobResolveAllUnknownSteps(
                      activeProject.id,
                      null,
                      "skip"
                    );
                    setError(null);
                    setNotice(`已一键跳过 ${skipped} 个历史未知步骤并解除阻塞，现在可以重新发起分析`);
                    await refreshAll();
                  } catch (err) {
                    setError(
                      err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err)
                    );
                  } finally {
                    setBusyAction(null);
                  }
                }}
              >
                一键跳过历史未知步骤
              </Button>
              <Button size="sm" variant="outline" onClick={() => setActivePage("tasks")}>
                前往任务中心
              </Button>
            </div>
          )}
        </div>
      )}
      {notice && (
        <div className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-4 py-2.5 text-xs text-emerald-200">
          {notice}
        </div>
      )}

      {/* Metrics */}
      <div className="grid gap-4 md:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>章节分析进度</CardDescription>
            <CardTitle className="text-xl">
              {dashboard?.analyzedChapters ?? 0} / {dashboard?.totalChapters ?? 0}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            待分析 {dashboard?.pendingChapters ?? 0} · 失败 {dashboard?.failedChapters ?? 0}
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>人物与关系</CardDescription>
            <CardTitle className="text-xl">
              {dashboard?.characterCount ?? 0} / {dashboard?.relationshipCount ?? 0}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">已入库圣经人物/关系数</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>世界规则与势力</CardDescription>
            <CardTitle className="text-xl">
              {dashboard?.worldRuleCount ?? 0} / {dashboard?.factionCount ?? 0}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">可跳转原著核验</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>时间线与伏笔</CardDescription>
            <CardTitle className="text-xl">
              {dashboard?.timelineCount ?? 0} / {dashboard?.foreshadowingCount ?? 0}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            <button
              type="button"
              onClick={() => setActivePage("bible")}
              className="text-primary hover:underline"
            >
              前往小说圣经审核 →
            </button>
          </CardContent>
        </Card>
      </div>

      {/* Range Trial Bar */}
      {chapters.length > 0 && (
        <Card>
          <CardContent className="flex flex-wrap items-center justify-between gap-3 py-3 text-xs">
            <div className="text-muted-foreground">
              <span className="font-medium text-foreground">指定章节区间试跑：</span>
              适合首次测试本地模型效果或长篇小说分批分析
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-muted-foreground">第</span>
              <input
                type="number"
                min={1}
                value={rangeStart}
                onChange={(e) => setRangeStart(e.target.value)}
                className="h-7 w-16 rounded-md border border-border bg-background px-2 text-xs"
                aria-label="起始章号"
              />
              <span className="text-muted-foreground">至</span>
              <input
                type="number"
                min={1}
                value={rangeEnd}
                onChange={(e) => setRangeEnd(e.target.value)}
                className="h-7 w-16 rounded-md border border-border bg-background px-2 text-xs"
                aria-label="结束章号"
              />
              <span className="text-muted-foreground">章</span>
              <Button
                size="sm"
                variant="outline"
                disabled={busyAction !== null}
                onClick={() => void handleStartRange()}
              >
                {busyAction === "range" ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Play className="h-3.5 w-3.5" />
                )}
                分析该区间
              </Button>
            </div>
          </CardContent>
        </Card>
      )}

      {/* Active Job Control */}
      {latestJob && latestJobMeta && (
        <Card className="border-primary/40">
          <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-3">
            <div>
              <CardTitle className="flex items-center gap-2 text-sm">
                <BrainCircuit className="h-4 w-4 text-primary" />
                最新持久化任务：{formatTaskType(latestJob.taskType)}
                <Badge variant={latestJobMeta.variant}>{latestJobMeta.label}</Badge>
              </CardTitle>
              <CardDescription>
                {latestJob.currentStep ?? "—"}
                {latestJob.lastError ? ` · ${latestJob.lastError}` : ""} · 进度{" "}
                {Math.round(latestJob.progress * 100)}%
              </CardDescription>
            </div>
            <div className="flex items-center gap-1.5">
              {latestJob.status === "unknown_outcome" && (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setActivePage("tasks")}
                >
                  前往任务中心确认
                </Button>
              )}
              {latestJob.status === "running" && (
                <Button
                  size="sm"
                  variant="outline"
                  disabled={busyAction !== null}
                  onClick={() =>
                    void handleJobAction(() => ipc.jobPause(activeProject.id, latestJob.id))
                  }
                >
                  <Pause className="h-3.5 w-3.5" />
                  {latestJob.currentStep?.includes("等待当前章节结束后暂停")
                    ? "立即强制暂停"
                    : "暂停"}
                </Button>
              )}
              {(latestJob.status === "paused" || latestJob.status === "pending") && (
                <Button
                  size="sm"
                  disabled={busyAction !== null}
                  onClick={() =>
                    void handleJobAction(() => ipc.jobResume(activeProject.id, latestJob.id))
                  }
                >
                  <Play className="h-3.5 w-3.5" />
                  继续
                </Button>
              )}
              {(latestJob.status === "failed" || latestJob.status === "cancelled") && (
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={busyAction !== null}
                  onClick={() =>
                    void handleJobAction(() => ipc.jobRetry(activeProject.id, latestJob.id))
                  }
                >
                  <RotateCcw className="h-3.5 w-3.5" />
                  {latestJob.status === "cancelled" ? "继续剩余章节" : "重试失败章节"}
                </Button>
              )}
              {(latestJob.status === "running" ||
                latestJob.status === "paused" ||
                latestJob.status === "pending") && (
                <Button
                  size="sm"
                  variant="destructive"
                  disabled={busyAction !== null}
                  onClick={() =>
                    void handleJobAction(() => ipc.jobCancel(activeProject.id, latestJob.id))
                  }
                >
                  <Square className="h-3.5 w-3.5" />
                  取消
                </Button>
              )}
            </div>
          </CardHeader>
          <CardContent>
            <div className="h-2 w-full overflow-hidden rounded-full bg-secondary">
              <div
                className={`h-full transition-all duration-300 ${
                  latestJob.status === "failed"
                    ? "bg-destructive"
                    : latestJob.status === "completed"
                      ? "bg-emerald-500"
                      : "bg-primary"
                }`}
                style={{ width: `${Math.round(latestJob.progress * 100)}%` }}
              />
            </div>
          </CardContent>
        </Card>
      )}

      {/* Book Overview */}
      {bookAnalysis && (
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-sm">
              全书综合分析报告（v{bookAnalysis.analysisVersion}）
              <Badge variant="outline">{bookAnalysis.modelId ?? "AI"}</Badge>
            </CardTitle>
            <CardDescription>更新于 {formatIsoTime(bookAnalysis.updatedAt)}</CardDescription>
          </CardHeader>
          <CardContent className="grid gap-3 md:grid-cols-2 text-xs">
            <div className="space-y-1">
              <div className="font-semibold text-foreground">全书简介</div>
              <p className="text-muted-foreground whitespace-pre-wrap">{bookAnalysis.synopsis}</p>
            </div>
            <div className="space-y-1">
              <div className="font-semibold text-foreground">核心主题</div>
              <p className="text-muted-foreground">{bookAnalysis.coreTheme}</p>
            </div>
            <div className="space-y-1">
              <div className="font-semibold text-foreground">主线剧情</div>
              <p className="text-muted-foreground whitespace-pre-wrap">
                {bookAnalysis.mainStoryline}
              </p>
            </div>
            <div className="space-y-1">
              <div className="font-semibold text-foreground">高潮与结局分析</div>
              <p className="text-muted-foreground">
                {bookAnalysis.climaxAnalysis} {bookAnalysis.endingAnalysis}
              </p>
            </div>
          </CardContent>
        </Card>
      )}

      {/* Chapter Analysis List + Detail */}
      <div className="grid gap-4 lg:grid-cols-12">
        <Card className="lg:col-span-6">
          <CardHeader className="space-y-2.5">
            <CardTitle className="text-sm">逐章分析状态（支持单章重跑）</CardTitle>
            {chapters.length > 0 && (
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative flex-1 min-w-[160px]">
                  <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-muted-foreground" />
                  <input
                    type="text"
                    value={chapterQuery}
                    onChange={(e) => setChapterQuery(e.target.value)}
                    placeholder="按章号或标题搜索..."
                    className="h-7 w-full rounded-md border border-border bg-background pl-8 pr-2 text-xs"
                  />
                </div>
                <div className="flex items-center gap-1">
                  {(
                    [
                      ["all", "全部"],
                      ["pending", "待分析"],
                      ["completed", "已完成"],
                      ["failed", "失败"],
                    ] as const
                  ).map(([key, label]) => (
                    <Button
                      key={key}
                      size="sm"
                      variant={chapterFilter === key ? "default" : "outline"}
                      className="h-7 px-2 text-[11px]"
                      onClick={() => setChapterFilter(key)}
                    >
                      {label}
                    </Button>
                  ))}
                </div>
              </div>
            )}
          </CardHeader>
          <CardContent>
            {chapters.length === 0 ? (
              <p className="py-8 text-center text-xs text-muted-foreground">
                暂无已导入章节，请先导入小说。
              </p>
            ) : filteredChapters.length === 0 ? (
              <p className="py-8 text-center text-xs text-muted-foreground">
                当前筛选条件下没有匹配的章节。
              </p>
            ) : (
              <div className="max-h-[420px] overflow-y-auto divide-y divide-border text-xs">
                {filteredChapters.map((ch) => {
                  const stMeta = getChapterStatusMeta(ch.analysisStatus);
                  const isSelected = selectedChapterDetail?.chapterId === ch.id;
                  return (
                    <div
                      key={ch.id}
                      className={`flex items-center justify-between gap-2 py-2.5 px-1.5 rounded ${
                        isSelected ? "bg-accent/40" : ""
                      }`}
                    >
                      <button
                        type="button"
                        onClick={() => void handleInspectChapter(ch.id)}
                        className="min-w-0 flex-1 text-left hover:text-primary"
                      >
                        <div className="truncate font-medium">
                          {ch.chapterNumber}. {ch.title}
                        </div>
                        <div className="text-[11px] text-muted-foreground">{ch.wordCount} 字</div>
                      </button>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <Badge variant={stMeta.variant}>{stMeta.label}</Badge>
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={busyAction !== null}
                          onClick={() => void handleRerunChapter(ch.id)}
                          title="单章重新分析（不覆盖已确认圣经）"
                        >
                          <RefreshCw className="h-3 w-3" />
                        </Button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </CardContent>
        </Card>

        <Card className="lg:col-span-6">
          <CardHeader>
            <CardTitle className="text-sm">章节分析详情</CardTitle>
            <CardDescription>点击左侧任意已分析章节查看摘要与结构化提取结果</CardDescription>
          </CardHeader>
          <CardContent className="text-xs">
            {!selectedChapterDetail ? (
              <div className="py-12 text-center text-muted-foreground">
                尚未选择已分析的章节。
              </div>
            ) : (
              <div className="max-h-[420px] overflow-y-auto space-y-3 pr-1">
                <div className="flex items-center justify-between">
                  <span className="font-semibold">
                    第 {selectedChapterDetail.chapterNumber} 章：{selectedChapterDetail.chapterTitle}
                  </span>
                  <Badge variant="outline">v{selectedChapterDetail.analysisVersion}</Badge>
                </div>
                <div className="rounded bg-background/60 p-3 leading-relaxed whitespace-pre-wrap">
                  {selectedChapterDetail.summary || "（无摘要）"}
                </div>

                {detailEvents.length > 0 && (
                  <div className="space-y-1.5">
                    <div className="font-semibold text-foreground">
                      核心事件（{detailEvents.length}）
                    </div>
                    <div className="space-y-1">
                      {detailEvents.map((ev, i) => (
                        <div key={i} className="rounded border border-border/60 bg-background/40 px-2.5 py-1.5">
                          <div className="font-medium">
                            {readStr(ev, "title") || `事件 ${i + 1}`}
                            {readStr(ev, "story_time") && (
                              <span className="ml-2 text-[11px] font-normal text-muted-foreground">
                                [{readStr(ev, "story_time")}]
                              </span>
                            )}
                          </div>
                          {readStr(ev, "description") && (
                            <p className="mt-0.5 text-muted-foreground">
                              {readStr(ev, "description")}
                            </p>
                          )}
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {detailCharacters.length > 0 && (
                  <div className="space-y-1.5">
                    <div className="font-semibold text-foreground">
                      出场人物（{detailCharacters.length}）
                    </div>
                    <div className="flex flex-wrap gap-1.5">
                      {detailCharacters.map((ch, i) => {
                        const name = readStr(ch, "name") || `人物 ${i + 1}`;
                        const identity = readStr(ch, "identity");
                        const status = readStr(ch, "current_status");
                        return (
                          <div
                            key={i}
                            className="rounded border border-border/60 bg-background/40 px-2 py-1 text-[11px]"
                          >
                            <span className="font-medium text-foreground">{name}</span>
                            {identity && (
                              <span className="ml-1 text-muted-foreground">· {identity}</span>
                            )}
                            {status && (
                              <span className="ml-1 text-emerald-300/90">({status})</span>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  </div>
                )}

                {detailForeshadowing.length > 0 && (
                  <div className="space-y-1.5">
                    <div className="font-semibold text-foreground">
                      伏笔线索（{detailForeshadowing.length}）
                    </div>
                    <div className="space-y-1">
                      {detailForeshadowing.map((fs, i) => (
                        <div key={i} className="rounded border border-amber-500/30 bg-amber-500/5 px-2.5 py-1.5">
                          <span className="font-medium">{readStr(fs, "title") || `伏笔 ${i + 1}`}</span>
                          {readStr(fs, "description") && (
                            <p className="mt-0.5 text-muted-foreground">
                              {readStr(fs, "description")}
                            </p>
                          )}
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {(detailLocations.length > 0 || detailProps.length > 0 || detailWorldInfo.length > 0) && (
                  <div className="grid gap-2 sm:grid-cols-2">
                    {detailLocations.length > 0 && (
                      <div className="rounded border border-border/60 bg-background/40 p-2">
                        <div className="font-medium mb-1">场景地点（{detailLocations.length}）</div>
                        <div className="text-[11px] text-muted-foreground">
                          {detailLocations.map((l) => readStr(l, "name")).filter(Boolean).join("、")}
                        </div>
                      </div>
                    )}
                    {detailProps.length > 0 && (
                      <div className="rounded border border-border/60 bg-background/40 p-2">
                        <div className="font-medium mb-1">关键道具（{detailProps.length}）</div>
                        <div className="text-[11px] text-muted-foreground">
                          {detailProps.map((p) => readStr(p, "name")).filter(Boolean).join("、")}
                        </div>
                      </div>
                    )}
                    {detailWorldInfo.length > 0 && (
                      <div className="rounded border border-border/60 bg-background/40 p-2 sm:col-span-2">
                        <div className="font-medium mb-1">世界观规则（{detailWorldInfo.length}）</div>
                        <div className="space-y-0.5 text-[11px] text-muted-foreground">
                          {detailWorldInfo.map((w, i) => (
                            <div key={i}>
                              <span className="text-foreground">{readStr(w, "title")}</span>
                              {readStr(w, "description") ? `：${readStr(w, "description")}` : ""}
                            </div>
                          ))}
                        </div>
                      </div>
                    )}
                  </div>
                )}

                <div className="text-[11px] text-muted-foreground font-mono pt-1">
                  模型：{selectedChapterDetail.modelId ?? "—"} · 更新于{" "}
                  {formatIsoTime(selectedChapterDetail.updatedAt)}
                </div>
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      {/* Raw Model Output Inspector */}
      {showRawRuns && (
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">最近模型原始输出审计（ai_runs）</CardTitle>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            {rawRuns.length === 0 ? (
              <p className="text-muted-foreground">暂无模型调用记录。</p>
            ) : (
              rawRuns.map((r) => (
                <div key={r.runId} className="rounded border border-border p-3 space-y-1.5">
                  <div className="flex items-center justify-between font-mono text-[11px] text-muted-foreground">
                    <span>
                      {r.taskType} · {r.modelId} · {r.durationMs}ms · tokens {r.inputTokens}/
                      {r.outputTokens}
                    </span>
                    <span>{formatIsoTime(r.createdAt)}</span>
                  </div>
                  <pre className="max-h-40 overflow-auto rounded bg-background p-2 font-mono text-[11px] whitespace-pre-wrap">
                    {r.rawOutput || "（无原始文本）"}
                  </pre>
                </div>
              ))
            )}
          </CardContent>
        </Card>
      )}
    </div>
  );
}
