import { useEffect, useState } from "react";
import { Activity, ChevronDown, ChevronRight, Pause, Play, RefreshCw, RotateCcw, Square } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ipc, IpcError } from "@/lib/ipc/client";
import type { JobStepDto } from "@/lib/ipc/types";
import { formatIsoTime } from "@/lib/utils";
import { useAppStore } from "@/stores/useAppStore";

export function TaskCenterPage() {
  const activeProject = useAppStore((s) => s.activeProject);
  const jobs = useAppStore((s) => s.jobs);
  const refreshJobs = useAppStore((s) => s.refreshJobs);

  const [expandedJobId, setExpandedJobId] = useState<string | null>(null);
  const [stepsMap, setStepsMap] = useState<Record<string, JobStepDto[]>>({});
  const [actionBusy, setActionBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    if (!activeProject) return;
    let disposed = false;
    const listeners: (() => void)[] = [];
    function saveListener(unlisten: () => void) {
      if (disposed) unlisten();
      else listeners.push(unlisten);
    }
    void ipc.onAnalysisExecutionError(activeProject.id, setActionError).then(saveListener).catch(() => {});
    void ipc
      .onJobStatusChanged((changedJobId) => {
        if (disposed) return;
        void refreshJobs();
        if (expandedJobId === changedJobId) {
          void ipc
            .jobStepsList(activeProject.id, changedJobId)
            .then((steps) => {
              if (!disposed) {
                setStepsMap((prev) => ({ ...prev, [changedJobId]: steps }));
              }
            })
            .catch(() => {});
        }
      })
      .then(saveListener)
      .catch(() => {});
    return () => {
      disposed = true;
      listeners.forEach((unlisten) => unlisten());
    };
  }, [activeProject, expandedJobId, refreshJobs]);

  async function runJobAction(fn: () => Promise<unknown>) {
    setActionError(null);
    setActionBusy(true);
    try {
      await fn();
      await refreshJobs();
    } catch (err) {
      setActionError(err instanceof IpcError ? `[${err.code}] ${err.message}` : String(err));
    } finally {
      setActionBusy(false);
    }
  }

  async function toggleSteps(jobId: string) {
    if (!activeProject) return;
    if (expandedJobId === jobId) {
      setExpandedJobId(null);
      return;
    }
    const steps = await ipc.jobStepsList(activeProject.id, jobId).catch(() => []);
    setStepsMap((prev) => ({ ...prev, [jobId]: steps }));
    setExpandedJobId(jobId);
  }

  return (
    <div className="space-y-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-semibold tracking-tight">AI 任务中心</h1>
          <p className="mt-1 text-xs text-muted-foreground">
            基于 SQLx 持久化的项目任务队列（支持断点续跑、暂停、取消、失败子步重试与异常重启恢复）
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => void refreshJobs()} disabled={!activeProject}>
          <RefreshCw className="h-3.5 w-3.5" />
          刷新任务
        </Button>
      </div>

      <Card>
        {actionError && (
          <div className="mx-6 mt-4 rounded-md border border-destructive/40 bg-destructive/15 px-3 py-2 text-xs text-red-200">
            {actionError}
          </div>
        )}
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-sm">
            <Activity className="h-4 w-4 text-primary" />
            {activeProject ? `当前项目任务：${activeProject.name}` : "未选择项目"}
          </CardTitle>
          <CardDescription>
            数据直接读取自当前项目的 project.db（jobs / job_steps 表）
          </CardDescription>
        </CardHeader>
        <CardContent>
          {!activeProject ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              请先打开一个项目以查看其持久化任务记录。
            </div>
          ) : jobs.length === 0 ? (
            <div className="rounded-md border border-dashed border-border py-10 text-center text-xs text-muted-foreground">
              当前项目暂无后台任务记录。
            </div>
          ) : (
            <div className="space-y-3">
              {jobs.map((job) => {
                const expanded = expandedJobId === job.id;
                const steps = stepsMap[job.id] ?? [];
                return (
                  <div key={job.id} className="rounded-md border border-border p-3.5 text-xs space-y-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <button
                        type="button"
                        onClick={() => void toggleSteps(job.id)}
                        className="flex items-center gap-2 text-left font-medium"
                      >
                        {expanded ? (
                          <ChevronDown className="h-3.5 w-3.5" />
                        ) : (
                          <ChevronRight className="h-3.5 w-3.5" />
                        )}
                        <span>{job.taskType}</span>
                        <Badge variant="outline">{job.status}</Badge>
                        <span className="font-mono text-[11px] text-muted-foreground">
                          {job.id.slice(0, 8)}
                        </span>
                      </button>

                      <div className="flex items-center gap-1.5">
                        {job.status === "running" && (
                          <Button
                            size="sm"
                            variant="outline"
                            disabled={actionBusy}
                            onClick={() => void runJobAction(() => ipc.jobPause(activeProject.id, job.id))}
                          >
                            <Pause className="h-3 w-3" />
                            暂停
                          </Button>
                        )}
                        {(job.status === "paused" || job.status === "pending") && (
                          <Button
                            size="sm"
                            disabled={actionBusy}
                            onClick={() => void runJobAction(() => ipc.jobResume(activeProject.id, job.id))}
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
                            onClick={() => void runJobAction(() => ipc.jobRetry(activeProject.id, job.id))}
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
                            onClick={() => void runJobAction(() => ipc.jobCancel(activeProject.id, job.id))}
                          >
                            <Square className="h-3 w-3" />
                            取消
                          </Button>
                        )}
                      </div>
                    </div>

                    <div className="text-muted-foreground">
                      进度 {Math.round(job.progress * 100)}% · {job.currentStep ?? "—"} · 更新于{" "}
                      {formatIsoTime(job.updatedAt)}
                    </div>
                    {job.lastError && <div className="text-red-300">{job.lastError}</div>}

                    {expanded && (
                      <div className="mt-2 space-y-2">
                        <div className="flex flex-wrap gap-3 text-[11px] text-muted-foreground">
                          <span>总步骤：{steps.length}</span>
                          <span className="text-emerald-300">
                            成功：{steps.filter((s) => s.status === "completed").length}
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
                        <div className="max-h-56 overflow-y-auto divide-y divide-border rounded border border-border bg-background/50">
                          {steps.map((st) => (
                            <div key={st.id} className="flex flex-wrap items-center justify-between gap-2 px-3 py-1.5 text-[11px]">
                              <span className="truncate">
                                #{st.stepNo} · {st.targetRef ?? st.stepType}（尝试 {st.attempt} 次）
                              </span>
                              <div className="flex items-center gap-2 shrink-0">
                                <Badge
                                  variant={
                                    st.status === "unknown_outcome"
                                      ? "warning"
                                      : st.status === "failed"
                                        ? "destructive"
                                        : st.status === "completed"
                                          ? "success"
                                          : "outline"
                                  }
                                >
                                  {st.status}
                                </Badge>
                                {st.status === "unknown_outcome" && (
                                  <>
                                    <Button
                                      size="sm"
                                      variant="secondary"
                                      onClick={() =>
                                        void ipc
                                          .jobResolveUnknownStep(activeProject.id, job.id, st.id, "retry")
                                          .then(async () => {
                                            await refreshJobs();
                                            const updated = await ipc.jobStepsList(activeProject.id, job.id);
                                            setStepsMap((prev) => ({ ...prev, [job.id]: updated }));
                                          })
                                      }
                                    >
                                      确认重跑
                                    </Button>
                                    <Button
                                      size="sm"
                                      variant="outline"
                                      onClick={() =>
                                        void ipc
                                          .jobResolveUnknownStep(activeProject.id, job.id, st.id, "skip")
                                          .then(async () => {
                                            await refreshJobs();
                                            const updated = await ipc.jobStepsList(activeProject.id, job.id);
                                            setStepsMap((prev) => ({ ...prev, [job.id]: updated }));
                                          })
                                      }
                                    >
                                      跳过此步
                                    </Button>
                                  </>
                                )}
                                {st.lastError && (
                                  <span className="max-w-[220px] truncate text-red-300" title={st.lastError}>
                                    {st.lastError}
                                  </span>
                                )}
                              </div>
                            </div>
                          ))}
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
