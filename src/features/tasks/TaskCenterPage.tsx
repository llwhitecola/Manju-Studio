import { useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Loader2,
  Pause,
  Play,
  RefreshCw,
  RotateCcw,
  Square,
  Trash2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { JobStepDto } from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";
import {
  formatStepTarget,
  formatTaskType,
  getJobStatusMeta,
} from "@/features/tasks/jobPresentation";

type JobFilter = "all" | "active" | "attention" | "completed";

export function TaskCenterPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const jobs = useAppStore((s) => s.jobs);
  const refreshJobs = useAppStore((s) => s.refreshJobs);

  const [filter, setFilter] = useState<JobFilter>("all");
  const [expandedJobId, setExpandedJobId] = useState<string | null>(null);
  const [stepsMap, setStepsMap] = useState<Record<string, JobStepDto[]>>({});
  const [onlyProblemSteps, setOnlyProblemSteps] = useState(false);
  const [actionBusy, setActionBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [actionNotice, setActionNotice] = useState<string | null>(null);
  const expandedJobIdRef = useRef<string | null>(null);
  expandedJobIdRef.current = expandedJobId;

  useEffect(() => {
    setExpandedJobId(null);
    setStepsMap({});
    setActionError(null);
    setActionNotice(null);
  }, [activeProject?.id]);

  useEffect(() => {
    if (!activeProject) return;
    const projectId = activeProject.id;
    let disposed = false;
    let debounceTimer: number | null = null;
    const listeners: (() => void)[] = [];

    function saveListener(unlisten: () => void) {
      if (disposed) unlisten();
      else listeners.push(unlisten);
    }

    async function syncExpanded(jobId: string) {
      try {
        const steps = await ipc.jobStepsList(projectId, jobId);
        if (!disposed) {
          setStepsMap((prev) => ({ ...prev, [jobId]: steps }));
        }
      } catch {
        // Ignore transient read errors while job updates
      }
    }

    void ipc.onAnalysisExecutionError(projectId, setActionError).then(saveListener).catch(() => {});
    void ipc
      .onJobStatusChanged((changedJobId) => {
        if (disposed) return;
        if (debounceTimer !== null) window.clearTimeout(debounceTimer);
        debounceTimer = window.setTimeout(() => {
          debounceTimer = null;
          if (disposed) return;
          void refreshJobs();
          const currentExpanded = expandedJobIdRef.current;
          if (currentExpanded && (currentExpanded === changedJobId || !changedJobId)) {
            void syncExpanded(currentExpanded);
          }
        }, 180);
      })
      .then(saveListener)
      .catch(() => {});

    return () => {
      disposed = true;
      if (debounceTimer !== null) window.clearTimeout(debounceTimer);
      listeners.forEach((unlisten) => unlisten());
    };
  }, [activeProject, refreshJobs]);

  const hasActiveJob = useMemo(
    () => jobs.some((j) => j.status === "running" || j.status === "pending"),
    [jobs]
  );

  // Low-frequency fallback sync only while a job is running/pending
  useEffect(() => {
    if (!activeProject || !hasActiveJob) return;
    const projectId = activeProject.id;
    const timer = window.setInterval(() => {
      void refreshJobs();
      const currentExpanded = expandedJobIdRef.current;
      if (currentExpanded) {
        void ipc
          .jobStepsList(projectId, currentExpanded)
          .then((steps) => setStepsMap((prev) => ({ ...prev, [currentExpanded]: steps })))
          .catch(() => {});
      }
    }, 10000);
    return () => window.clearInterval(timer);
  }, [activeProject, hasActiveJob, refreshJobs]);

  const counts = useMemo(() => {
    let active = 0;
    let attention = 0;
    let completed = 0;
    for (const j of jobs) {
      if (j.status === "running" || j.status === "pending" || j.status === "paused") {
        active += 1;
      }
      if (j.status === "failed" || j.status === "unknown_outcome" || j.status === "cancelled") {
        attention += 1;
      }
      if (j.status === "completed") {
        completed += 1;
      }
    }
    return { all: jobs.length, active, attention, completed };
  }, [jobs]);

  const filteredJobs = useMemo(() => {
    if (filter === "all") return jobs;
    if (filter === "active") {
      return jobs.filter(
        (j) => j.status === "running" || j.status === "pending" || j.status === "paused"
      );
    }
    if (filter === "attention") {
      return jobs.filter(
        (j) => j.status === "failed" || j.status === "unknown_outcome" || j.status === "cancelled"
      );
    }
    return jobs.filter((j) => j.status === "completed");
  }, [jobs, filter]);

  const unknownJobs = useMemo(
    () => jobs.filter((j) => j.status === "unknown_outcome"),
    [jobs]
  );

  const deletableCount = useMemo(
    () =>
      jobs.filter(
        (j) => j.status === "completed" || j.status === "failed" || j.status === "cancelled"
      ).length,
    [jobs]
  );

  async function runJobAction(
    fn: () => Promise<unknown>,
    refreshJobStepsId?: string,
    successMsg?: string
  ) {
    setActionError(null);
    setActionNotice(null);
    setActionBusy(true);
    try {
      await fn();
      await refreshJobs();
      const targetStepsId = refreshJobStepsId ?? expandedJobIdRef.current;
      if (activeProject && targetStepsId) {
        const updated = await ipc.jobStepsList(activeProject.id, targetStepsId).catch(() => null);
        if (updated) {
          setStepsMap((prev) => ({ ...prev, [targetStepsId]: updated }));
        }
      }
      if (successMsg) setActionNotice(successMsg);
    } catch (err) {
      setActionError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setActionBusy(false);
    }
  }

  async function toggleSteps(jobId: string, forceProblemsOnly?: boolean) {
    if (!activeProject) return;
    if (expandedJobId === jobId && forceProblemsOnly === undefined) {
      setExpandedJobId(null);
      return;
    }
    const steps = await ipc.jobStepsList(activeProject.id, jobId).catch(() => []);
    const hasProblem = steps.some(
      (s) => s.status === "failed" || s.status === "unknown_outcome"
    );
    setOnlyProblemSteps(forceProblemsOnly ?? hasProblem);
    setStepsMap((prev) => ({ ...prev, [jobId]: steps }));
    setExpandedJobId(jobId);
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 任务中心</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于 SQLx 持久化的项目任务队列（支持实时进度推送、断点续跑、分块间隙暂停/取消与异常恢复）
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {activeProject && deletableCount > 0 && (
            <Button
              variant="outline"
              size="sm"
              disabled={actionBusy}
              onClick={() =>
                void runJobAction(
                  async () => {
                    const removed = await ipc.jobDeleteFinished(activeProject.id, null);
                    setExpandedJobId(null);
                    setActionNotice(`已清理 ${removed} 条已结束的历史任务`);
                  },
                  undefined
                )
              }
            >
              <Trash2 className="h-3.5 w-3.5" />
              清理已结束任务 ({deletableCount})
            </Button>
          )}
          <Button
            variant="outline"
            size="sm"
            onClick={() =>
              void runJobAction(async () => {
                await refreshJobs();
              })
            }
            disabled={!activeProject || actionBusy}
          >
            <RefreshCw className="h-3.5 w-3.5" />
            刷新任务
          </Button>
        </div>
      </div>

      {activeProject && unknownJobs.length > 0 && (
        <div className="rounded-md border border-amber-500/40 bg-amber-500/10 p-3.5 text-xs space-y-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2 font-medium text-amber-200">
              <AlertTriangle className="h-4 w-4 shrink-0" />
              <span>
                有 {unknownJobs.length} 个历史任务存在「结果未知」步骤，正在阻塞对应章节发起新分析：
                {unknownJobs.map((j) => `#${j.id.slice(0, 8)}`).join("、")}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <Button
                size="sm"
                variant="outline"
                disabled={actionBusy}
                onClick={() => {
                  setFilter("attention");
                  void toggleSteps(unknownJobs[0].id, true);
                }}
              >
                定位阻塞步骤
              </Button>
              <Button
                size="sm"
                variant="secondary"
                disabled={actionBusy}
                onClick={() =>
                  void runJobAction(
                    async () => {
                      const count = await ipc.jobResolveAllUnknownSteps(
                        activeProject.id,
                        null,
                        "skip"
                      );
                      setActionNotice(`已一键跳过 ${count} 个未知步骤并解除阻塞，现在可以发起新分析`);
                    },
                    undefined
                  )
                }
              >
                一键跳过全部未知步骤（解除阻塞）
              </Button>
            </div>
          </div>
        </div>
      )}

      {actionNotice && (
        <div className="rounded-md border border-emerald-500/40 bg-emerald-500/15 px-4 py-2 text-xs text-emerald-200">
          {actionNotice}
        </div>
      )}

      <Card>
        {actionError && (
          <div className="mx-6 mt-4 rounded-md border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-red-200">
            {actionError}
          </div>
        )}
        <CardHeader className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-sm">
                <Activity className="h-4 w-4 text-primary" />
                {activeProject ? `当前项目任务：${activeProject.name}` : "未选择项目"}
              </CardTitle>
              <CardDescription>
                数据直接读取自当前项目的 project.db（jobs / job_steps 表）
              </CardDescription>
            </div>
            {activeProject && jobs.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5">
                {(
                  [
                    ["all", `全部 (${counts.all})`],
                    ["active", `进行中 (${counts.active})`],
                    ["attention", `异常/待处理 (${counts.attention})`],
                    ["completed", `已完成 (${counts.completed})`],
                  ] as const
                ).map(([key, label]) => (
                  <Button
                    key={key}
                    size="sm"
                    variant={filter === key ? "default" : "outline"}
                    className="h-7 px-2.5 text-[11px]"
                    onClick={() => setFilter(key)}
                  >
                    {label}
                  </Button>
                ))}
              </div>
            )}
          </div>
        </CardHeader>
        <CardContent>
          {!activeProject ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              请先打开一个项目以查看其持久化任务记录。
            </div>
          ) : filteredJobs.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              {jobs.length === 0 ? "当前项目暂无后台任务记录。" : "当前筛选条件下暂无任务。"}
            </div>
          ) : (
            <div className="space-y-3">
              {filteredJobs.map((job) => {
                const expanded = expandedJobId === job.id;
                const steps = stepsMap[job.id] ?? [];
                const statusMeta = getJobStatusMeta(job.status);
                const pct = Math.min(100, Math.max(0, Math.round(job.progress * 100)));
                const problemStepCount = steps.filter(
                  (s) => s.status === "failed" || s.status === "unknown_outcome"
                ).length;
                const visibleSteps = onlyProblemSteps
                  ? steps.filter((s) => s.status === "failed" || s.status === "unknown_outcome")
                  : steps;

                return (
                  <div
                    key={job.id}
                    className="rounded-md border border-border p-3.5 text-xs space-y-2.5"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <button
                        type="button"
                        onClick={() => void toggleSteps(job.id)}
                        className="flex items-center gap-2 text-left font-medium hover:text-primary"
                      >
                        {expanded ? (
                          <ChevronDown className="h-3.5 w-3.5" />
                        ) : (
                          <ChevronRight className="h-3.5 w-3.5" />
                        )}
                        {job.status === "running" && (
                          <Loader2 className="h-3.5 w-3.5 animate-spin text-primary" />
                        )}
                        <span>{formatTaskType(job.taskType)}</span>
                        <Badge variant={statusMeta.variant}>{statusMeta.label}</Badge>
                        <span className="font-mono text-[11px] text-muted-foreground">
                          #{job.id.slice(0, 8)}
                        </span>
                      </button>

                      <div className="flex items-center gap-1.5">
                        {job.status === "running" && (
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={actionBusy}
                            onClick={() =>
                              void runJobAction(() => ipc.jobPause(activeProject.id, job.id), job.id)
                            }
                          >
                            <Pause className="h-3 w-3" />
                            {job.currentStep?.includes("等待当前章节结束后暂停")
                              ? "立即强制暂停"
                              : "暂停"}
                          </Button>
                        )}
                        {(job.status === "paused" || job.status === "pending") && (
                          <Button
                            size="sm"
                            disabled={actionBusy}
                            onClick={() =>
                              void runJobAction(() => ipc.jobResume(activeProject.id, job.id), job.id)
                            }
                          >
                            <Play className="h-3 w-3" />
                            继续
                          </Button>
                        )}
                        {(job.status === "failed" || job.status === "cancelled") && (
                          <Button
                            size="sm"
                            variant="secondary"
                            disabled={actionBusy}
                            onClick={() =>
                              void runJobAction(() => ipc.jobRetry(activeProject.id, job.id), job.id)
                            }
                          >
                            <RotateCcw className="h-3 w-3" />
                            {job.status === "cancelled" ? "继续剩余章节" : "重试失败步"}
                          </Button>
                        )}
                        {(job.status === "running" ||
                          job.status === "paused" ||
                          job.status === "pending") && (
                          <Button
                            size="sm"
                            variant="destructive"
                            disabled={actionBusy}
                            onClick={() =>
                              void runJobAction(() => ipc.jobCancel(activeProject.id, job.id), job.id)
                            }
                          >
                            <Square className="h-3 w-3" />
                            取消
                          </Button>
                        )}
                        {(job.status === "completed" ||
                          job.status === "failed" ||
                          job.status === "cancelled") && (
                          <Button
                            size="sm"
                            variant="ghost"
                            disabled={actionBusy}
                            title="删除此历史任务记录"
                            onClick={() =>
                              void runJobAction(
                                async () => {
                                  await ipc.jobDeleteFinished(activeProject.id, job.id);
                                  if (expandedJobIdRef.current === job.id) {
                                    setExpandedJobId(null);
                                  }
                                },
                                undefined,
                                `已删除历史任务 #${job.id.slice(0, 8)}`
                              )
                            }
                          >
                            <Trash2 className="h-3.5 w-3.5 text-muted-foreground hover:text-red-400" />
                          </Button>
                        )}
                      </div>
                    </div>

                    <div className="space-y-1">
                      <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
                        <span className="truncate">{job.currentStep ?? "—"}</span>
                        <span className="shrink-0 font-mono">
                          {pct}% · 更新于 {formatIsoTime(job.updatedAt)}
                        </span>
                      </div>
                      <div className="h-1.5 w-full overflow-hidden rounded-full bg-secondary">
                        <div
                          className={`h-full transition-all duration-300 ${
                            job.status === "failed"
                              ? "bg-destructive"
                              : job.status === "completed"
                                ? "bg-emerald-500"
                                : job.status === "unknown_outcome" || job.status === "paused"
                                  ? "bg-amber-500"
                                  : "bg-primary"
                          }`}
                          style={{ width: `${pct}%` }}
                        />
                      </div>
                    </div>

                    {job.lastError && (
                      <div className="rounded border border-destructive/30 bg-destructive/10 px-2.5 py-1.5 text-[11px] text-red-200">
                        {job.lastError}
                      </div>
                    )}

                    {expanded && (
                      <div className="mt-2 space-y-2 border-t border-border/60 pt-2.5">
                        <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
                          <div className="flex flex-wrap gap-3">
                            <span>总步骤：{steps.length}</span>
                            <span className="text-emerald-300">
                              成功：{steps.filter((s) => s.status === "completed").length}
                            </span>
                            <span className="text-sky-300">
                              执行中：{steps.filter((s) => s.status === "running").length}
                            </span>
                            <span className="text-red-300">
                              失败：{steps.filter((s) => s.status === "failed").length}
                            </span>
                            <span className="text-amber-300">
                              结果未知：{steps.filter((s) => s.status === "unknown_outcome").length}
                            </span>
                            <span>
                              剩余待执行：{steps.filter((s) => s.status === "pending").length}
                            </span>
                          </div>
                          {problemStepCount > 0 && (
                            <Button
                              size="sm"
                              variant={onlyProblemSteps ? "secondary" : "outline"}
                              className="h-6 px-2 text-[11px]"
                              onClick={() => setOnlyProblemSteps((v) => !v)}
                            >
                              {onlyProblemSteps ? "显示全部步骤" : `仅看异常步 (${problemStepCount})`}
                            </Button>
                          )}
                        </div>
                        <div className="max-h-64 overflow-y-auto divide-y divide-border rounded border border-border bg-background/50">
                          {visibleSteps.map((st) => {
                            const stMeta = getJobStatusMeta(st.status);
                            return (
                              <div
                                key={st.id}
                                className="flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 text-[11px]"
                              >
                                <span className="truncate">
                                  #{st.stepNo} · {formatStepTarget(st.targetRef, st.stepType)}
                                  {st.attempt > 0 ? `（已尝试 ${st.attempt} 次）` : ""}
                                </span>
                                <div className="flex items-center gap-2 shrink-0">
                                  <Badge variant={stMeta.variant}>{stMeta.label}</Badge>
                                  {st.status === "unknown_outcome" && (
                                    <>
                                      <Button
                                        size="sm"
                                        variant="secondary"
                                        disabled={actionBusy}
                                        onClick={() =>
                                          void runJobAction(
                                            () =>
                                              ipc.jobResolveUnknownStep(
                                                activeProject.id,
                                                job.id,
                                                st.id,
                                                "retry"
                                              ),
                                            job.id
                                          )
                                        }
                                      >
                                        确认重跑
                                      </Button>
                                      <Button
                                        size="sm"
                                        variant="outline"
                                        disabled={actionBusy}
                                        onClick={() =>
                                          void runJobAction(
                                            () =>
                                              ipc.jobResolveUnknownStep(
                                                activeProject.id,
                                                job.id,
                                                st.id,
                                                "skip"
                                              ),
                                            job.id
                                          )
                                        }
                                      >
                                        跳过此步
                                      </Button>
                                    </>
                                  )}
                                  {st.lastError && (
                                    <span
                                      className="max-w-[260px] truncate text-red-300"
                                      title={st.lastError}
                                    >
                                      {st.lastError}
                                    </span>
                                  )}
                                </div>
                              </div>
                            );
                          })}
                        </div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
